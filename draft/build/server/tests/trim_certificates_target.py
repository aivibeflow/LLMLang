"""Measure the exact trim/copy publication and linked fallback via ordinary HTTP MCP."""
import argparse
import json
from pathlib import Path

from framing_certificates_target import LANE, TRIM as KEY
from search_certificates_target import run as stdlib_run
from stdlib_certificates_target import ROOT


def owner(binary, root, store, source, mode):
    stdlib_run(binary, root, store, source, mode, key=KEY, selector=7, size=195)


def linked(binary, root, store, source, mode):
    import os
    from framing_certificates_target import run, PACKAGES, FRAMING
    from package_certificates_target import queries_sent, traced_z3

    root.mkdir(parents=True)
    wrapper, logs = traced_z3(root)
    os.environ["Z3"] = str(wrapper)
    label = "trim-previous" if mode == "previous" else "consume"
    run(binary, root / "workspace", PACKAGES / FRAMING, label, store, stdlib_path=source)
    manifest = json.loads(Path(__file__).with_name("fixtures").joinpath("ground_cases.json").read_bytes())["manifest"]
    (root / "queries.json").write_text(json.dumps(sorted(queries_sent(logs, manifest))) + "\n")


def compare(root):
    from framing_certificates_target import validate
    from verification_maintained_cache import check_reuse, FRAMING_PACKAGE_HITS

    producer = json.loads((root / "publish/data.json").read_bytes())
    changed, = (root / "changed").read_text().splitlines()
    witness = producer["issued"][changed]
    assert (witness["query"], witness["selector"], witness["size"]) == (KEY, 7, 195)
    assert producer["rows"] == 216 and producer["after"] == 253
    assert len(producer["issued"]) == 2
    evidence = dict(stores=["file", "sqlite"], publication=producer, framing={}, owner={})
    semantics = set()
    for mode in ("previous", "consume"):
        pair = []
        for store in evidence["stores"]:
            directory = root / f"{mode}-{store}"
            rows = json.loads((directory / "workspace/observations.json").read_bytes())
            validate(rows, "trim-previous" if mode == "previous" else "consume")
            queries = json.loads((directory / "queries.json").read_bytes())
            assert sum(r["direct"] for r in rows) == len(queries)
            assert (rows[0]["server"] == producer["server"]) == (mode == "consume")
            assert rows[2]["version"] == producer["version"] and rows[2]["runs"] == producer["after"]
            assert [r["direct"] for r in rows] == [0, 0, 2 if mode == "previous" else 1, 0, int(mode == "previous"), 0, 0, 0]
            assert rows[4]["solved"] == ([LANE] if mode == "previous" else [])
            assert rows[4]["status"] == "PARTIALLY_VERIFIED"
            assert [r["passed"] for r in rows[2:4]] == ([16, 16] if mode == "previous" else [18, 17])
            assert [r["refused"] for r in rows[2:4]] == ([2, 1] if mode == "previous" else [0, 0])
            if mode == "consume":
                for row in rows[4:]:
                    check_reuse(dict(row, events={"solver/Z3": [row["direct"]]}), FRAMING_PACKAGE_HITS, cstring=False)
            semantics.add((rows[3]["version"], rows[4]["projection"], rows[4]["checks"],
                           tuple(rows[4]["queries"])))
            normalized = [dict(row, store=None) for row in rows]
            if mode == "previous":
                for row in normalized[5:]:
                    assert row.pop("refused") in (1, 2)
            pair.append((queries, normalized))
        assert pair[0] == pair[1]
        evidence["framing"][mode] = dict(
            binary=rows[0]["server"], version=rows[3]["version"], status=rows[4]["status"],
            projection=rows[4]["projection"], checks=rows[4]["checks"], wires=queries,
            cold_solved=rows[4]["solved"],
            phases=[dict(package=r["package"], phase=r["phase"], starts=r["direct"],
                         passed=r["passed"], refused=r["refused"],
                         history=r.get("cache", {}).get("verification_runs")) for r in rows])
    assert len(semantics) == 1
    assert set(evidence["framing"]["previous"]["wires"]) == set(evidence["framing"]["consume"]["wires"]) | {KEY, LANE}
    assert KEY not in evidence["framing"]["consume"]["wires"]
    remaining = "feee615c7a544f31ff3a619368b311c7d8c5f897e670dc01c8887290c8b1d71b"
    assert set(evidence["framing"]["consume"]["wires"]) == {remaining}

    semantics.clear()
    for mode in ("consume", "damaged"):
        pair = []
        for store in evidence["stores"]:
            result = json.loads((root / f"owner-{mode}-{store}/data.json").read_bytes())
            assert result.pop("store") == store and result["mode"] == mode
            assert result["server"] == producer["server"] and result["version"] == producer["version"]
            assert (result["archive"] == producer["publication"]) == (mode == "consume")
            assert result["rows"] == 253 and result["witness"]["run"] == changed
            assert result["witness"]["obligation"] == witness["obligation"]
            assert (result["witness"]["digest"] == witness["digest"]) == (mode == "consume")
            assert [r["starts"] for r in result["phases"]] == [0, 0, 1 if mode == "consume" else 2, 3, 0, 0, 0]
            assert not any(r["batches"] for r in result["phases"])
            for row in result["phases"][3:]:
                h = row["history"]
                local = int(mode == "damaged" and row["phase"] != "cold")
                assert h["local_rows"] == local and h["package_rows"] == (9 if mode == "consume" else 8)
                assert h["certificates_rechecked"] == h["package_rows"] + local
                if row["phase"] == "commit":
                    continue
                t = row["target"]
                assert row["status"] == "PARTIALLY_VERIFIED" and t["status"] == "VERIFIED"
                assert t["predicate"].startswith("writes_trimmed_record_suffix(") and not t["solver_check"]
                semantics.add((row["projection"], row["checks"], t["implementation_hash"], t["rule_hash"]))
                hit = t["verification_run_reuse"]
                if mode == "damaged" and not local:
                    assert hit is None
                    continue
                assert hit["obligation_hash"] == witness["obligation"] and hit["certificate_rechecked"]
                assert hit["solver_check_avoided"]
                if local:
                    assert hit["source"] == "local" and hit.pop("run_id") != changed
                else:
                    assert hit["source"] == "package" and hit["run_id"] == changed
            pair.append(result)
        assert pair[0] == pair[1]
        evidence["owner"][mode] = pair[0]
    assert len(semantics) == 1
    assert evidence["owner"]["consume"]["import_wires"] == [remaining]
    assert evidence["owner"]["consume"]["witness"]["issuer"] == evidence["owner"]["damaged"]["witness"]["issuer"]
    for key in ("wires", "import_wires"):
        assert set(evidence["owner"]["damaged"][key]) == set(evidence["owner"]["consume"][key]) | {KEY}
    (root / "trim.json").write_text(json.dumps(evidence, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["publish", "previous", "consume", "owner", "damaged", "compare"])
    parser.add_argument("root", type=Path)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--source", type=Path, default=ROOT / "stdlib")
    parser.add_argument("--store", choices=["file", "sqlite"], default="sqlite")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    root = args.root.resolve()
    if args.mode == "compare":
        compare(root)
    elif args.mode == "publish":
        owner(args.server.resolve(), root / "publish", args.store, args.source.resolve(), args.mode)
    elif args.mode in ("owner", "damaged"):
        label = "consume" if args.mode == "owner" else "damaged"
        owner(args.server.resolve(), root / f"owner-{label}-{args.store}", args.store, args.source.resolve(), label)
    else:
        linked(args.server.resolve(), root / f"{args.mode}-{args.store}", args.store, args.source.resolve(), args.mode)
