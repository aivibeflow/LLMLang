"""Exact owner and linked CString replay at the normal HTTP boundary."""
import argparse
import json
from pathlib import Path

from search_certificates_target import current_witness, run
from stdlib_certificates_target import ROOT

KEY = "feee615c7a544f31ff3a619368b311c7d8c5f897e670dc01c8887290c8b1d71b"


def linked(binary, work, store, source, mode):
    import os
    from framing_certificates_target import run as framing_run, PACKAGES, FRAMING
    from package_certificates_target import queries_sent, traced_z3

    work.mkdir(parents=True)
    wrapper, logs = traced_z3(work)
    os.environ["Z3"] = str(wrapper)
    label = "cstring-previous" if mode == "previous" else "consume"
    framing_run(binary, work / "workspace", PACKAGES / FRAMING, label, store, stdlib_path=source)
    manifest = json.loads(Path(__file__).with_name("fixtures").joinpath("ground_cases.json").read_bytes())["manifest"]
    (work / "queries.json").write_text(json.dumps(sorted(queries_sent(logs, manifest))) + "\n")


def import_control(binary, work, store, source, wrong):
    import os
    from base64 import b64decode
    from collections import Counter
    from framing_certificates_target import inspect
    from package_certificates_target import queries_sent, traced_z3
    from verification_maintained_cache import session

    work.mkdir(parents=True)
    wrapper, logs = traced_z3(work)
    os.environ["Z3"] = str(wrapper)
    journal = work / "journal"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    with session(binary, work / "state", store) as (client, _):
        for path in (ROOT / "builtin", ROOT / "syscalls", source):
            client.call("import_package", {"path": str(path)})
        runs = inspect(client, "stdlib")
        manifest = client.call("inspect_spg", {"package_name": "stdlib"})["manifest"]
        hits = Counter(event["step"] for event in map(json.loads, journal.read_text().splitlines())
                       if event["category"] == "solver")
        assert hits == Counter({"Z3": int(wrong)})
        wires = sorted(queries_sent(logs, manifest))
        assert wires == ([KEY] if wrong else [])
        run = current_witness([r for r in runs.values() if "certificate" in r
                and b64decode(r["certificate"]["payload"], validate=True)[64] == 9], 9)
        payload = b64decode(run["certificate"]["payload"], validate=True)
        assert payload[:64].decode() == ("b" + KEY[1:] if wrong else KEY)
        result = dict(store=store, wires=wires, run=run["runId"], obligation=run["obligationHash"],
                      proof=payload[64:].hex())
        (work / "data.json").write_text(json.dumps(result) + "\n")


def compare(root):
    from framing_certificates_target import validate
    from package_certificates_target import queries_sent
    from verification_maintained_cache import FRAMING_PACKAGE_HITS, check_reuse

    def read(mode, store, path="data.json"):
        return json.loads((root / f"{mode}-{store}" / path).read_bytes())

    result = dict(publications={}, controls={}, owner={}, framing={})
    stores = ("file", "sqlite")
    unrelated = "ac60a171102d1fa8bbaa58ce1b72af0772d47b8de055fd9bb76ddd7e7cc6fd11"
    issued = {}
    for store in stores:
        r = read("publish", store)
        assert r["store"] == store and r["mode"] == "publish"
        assert (r["rows"], r["after"], r["obligations"]) == (253, 290, 58)
        assert len(r["issued"]) == 2
        run, = [k for k, v in r["issued"].items() if v["query"] == KEY]
        w = r["issued"][run]
        assert r["added"] == [w["obligation"]] and (w["selector"], w["size"]) == (9, 77)
        assert r["import_wires"] == [KEY] and r["wires"] == [unrelated, KEY]
        assert [p["starts"] for p in r["phases"]] == [0, 0, 1, 3]
        issued[store] = run
        result["publications"][store] = r
    assert read("publish", "file")["issued"][issued["file"]] == w
    assert {issued["sqlite"]} == set((root / "changed").read_text().splitlines())
    assert (root / "changed").read_bytes() == (root / "wrong-id").read_bytes()
    proofs = set()
    for mode, store in [("cross", "sqlite"), ("wrong", "file"), ("wrong", "sqlite")]:
        control = read(mode, store)
        assert control["run"] == issued["file" if mode == "cross" else "sqlite"]
        assert control["obligation"] == w["obligation"]
        assert control["wires"] == ([] if mode == "cross" else [KEY])
        proofs.add(control["proof"])
        result["controls"][mode + "-" + store] = control
    assert len(proofs) == 1
    owner_semantics = set()
    for mode in ("owner", "damaged"):
        pair = []
        for store in stores:
            record = read(mode, store)
            assert record.pop("store") == store and record["server"] == r["server"]
            assert record["version"] == r["version"] and record["rows"] == 290
            witness = record["witness"]
            assert witness["run"] == issued["sqlite"] and witness["obligation"] == w["obligation"]
            intact = mode == "owner"
            assert (record["archive"] == r["publication"]) == intact
            assert (witness["digest"] == w["digest"]) == intact
            assert record["import_wires"] == ([] if intact else [KEY])
            assert record["wires"] == [unrelated] + record["import_wires"]
            assert [p["starts"] for p in record["phases"]] == [0, 0, int(not intact), 3, 0, 0, 0]
            assert not any(p["batches"] for p in record["phases"])
            for phase in record["phases"][3:]:
                local = not intact and phase["phase"] != "cold"
                history = phase["history"]
                assert history["package_rows"] == 9 + int(intact)
                assert history["local_rows"] == int(local)
                assert history["certificates_rechecked"] == phase["certificates"]["replayed"] == 9 + int(intact or local)
                if phase["phase"] == "commit":
                    continue
                owner_semantics.add((phase["projection"], phase["checks"], phase["status"],
                                     json.dumps(phase["providers"]), json.dumps(phase["assumptions"])))
                target = phase["target"]
                assert not target["solver_check"] and target["status"] == "VERIFIED"
                hit = target["verification_run_reuse"]
                if not intact and not local:
                    assert hit is None
                    continue
                assert hit["certificate_rechecked"] and hit["solver_check_avoided"]
                assert hit["obligation_hash"] == w["obligation"]
                if local:
                    assert hit["source"] == "local" and hit.pop("run_id") != issued["sqlite"]
                else:
                    assert hit["source"] == "package" and hit["run_id"] == issued["sqlite"]
            pair.append(record)
        assert pair[0] == pair[1]
        result["owner"][mode] = pair[0]
    assert len(owner_semantics) == 1

    manifest = json.loads(Path(__file__).with_name("fixtures").joinpath("ground_cases.json").read_bytes())["manifest"]
    semantics = set()
    for mode in ("previous", "consume"):
        pair = []
        for store in stores:
            rows = read(mode, store, "workspace/observations.json")
            validate(rows, "cstring-previous" if mode == "previous" else "consume")
            wires = sorted(queries_sent(root / f"{mode}-{store}" / "solver-input", manifest))
            assert [r["passed"] for r in rows] == ([0, 0, 18, 17] + [71] * 4 if mode == "previous"
                                                  else [0, 0, 20, 19] + [74] * 4)
            assert not any(r["refused"] for r in rows)
            assert wires == ([KEY] if mode == "previous" else [])
            assert [row["direct"] for row in rows] == [0, 0, len(wires), 0, 0, 0, 0, 0]
            assert (rows[0]["server"] == r["server"]) == (mode == "consume")
            assert (rows[2]["version"], rows[2]["runs"]) == (r["version"], r["after"])
            if mode == "consume":
                for row in rows[4:]:
                    check_reuse(dict(row, events={"solver/Z3": [row["direct"]]}), FRAMING_PACKAGE_HITS)
            remaining = dict(rows[4]["linked_proofs"])
            queries = list(rows[4]["queries"])
            if mode == "consume":
                assert queries.count(KEY) == 1
                queries.remove(KEY)
                link = remaining.pop(KEY)
                target = result["owner"]["owner"]["phases"][3]["target"]
                assert link["run"] == issued["sqlite"] and link["obligation"] == w["obligation"]
                assert link["implementation"] == target["implementation_hash"] and link["rule"] == target["rule_hash"]
                assert link["issuer"] == result["owner"]["owner"]["witness"]["issuer"]
                result["linked"] = link
            else:
                assert KEY not in queries
            semantics.add((rows[3]["version"], rows[4]["projection"], rows[4]["status"],
                           tuple(queries), json.dumps(rows[4]["proofs"]), json.dumps(remaining)))
            pair.append([dict(row, store=None) for row in rows])
        assert pair[0] == pair[1]
        result["framing"][mode] = dict(
            version=rows[3]["version"], server=rows[0]["server"], wires=wires,
            checks=rows[4]["checks"], projection=rows[4]["projection"], status=rows[4]["status"],
            phases=[dict(phase=row["phase"], package=row["package"], starts=row["direct"],
                         passed=row["passed"], refused=row["refused"],
                         history=row.get("cache", {}).get("verification_runs")) for row in rows])
    assert len(semantics) == 1
    (root / "cstring.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["publish", "owner", "damaged", "consume", "previous", "wrong", "cross", "compare"])
    parser.add_argument("root", type=Path)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--source", type=Path, default=ROOT / "stdlib")
    parser.add_argument("--store", choices=["file", "sqlite"], default="sqlite")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    directory = args.root.resolve()
    if args.mode == "compare":
        compare(directory)
    else:
        work = directory / f"{args.mode}-{args.store}"
        binary = args.server.resolve()
        source = args.source.resolve()
        if args.mode in ("cross", "wrong"):
            import_control(binary, work, args.store, source, args.mode == "wrong")
        elif args.mode in ("consume", "previous"):
            linked(binary, work, args.store, source, args.mode)
        else:
            run(binary, work, args.store, source, args.mode, key=KEY, selector=9, size=77)
