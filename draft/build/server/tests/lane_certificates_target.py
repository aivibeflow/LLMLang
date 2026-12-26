"""Check current, prior and damaged framing evidence via ordinary HTTP MCP."""
import argparse
import json
import os
from pathlib import Path

from framing_certificates_target import comparable, FRAMING, LANE, PACKAGES, run, validate
from package_certificates_target import queries_sent, traced_z3

MODES = {"publish": "lane-publish", "previous": "lane-previous", "consume": "consume", "damaged": "lane-damaged"}


def measure(root, mode, server, source, store):
    work = root / ("publish" if mode == "publish" else f"{mode}-{store}")
    work.mkdir(parents=True)
    wrapper, logs = traced_z3(work)
    os.environ["Z3"] = str(wrapper)
    run(server, work / "workspace", source, MODES[mode], store,
        stdlib_path=PACKAGES / "profiles/linux-framing/stdlib")
    manifest = json.loads(Path(__file__).with_name("fixtures").joinpath("ground_cases.json").read_bytes())["manifest"]
    (work / "queries.json").write_text(json.dumps(sorted(queries_sent(logs, manifest))) + "\n")


def compare(root):
    from verification_maintained_cache import check_reuse, FRAMING_PACKAGE_HITS

    residual = "feee615c7a544f31ff3a619368b311c7d8c5f897e670dc01c8887290c8b1d71b"
    changed, = (root / "changed").read_text().splitlines()
    result = {}
    identities = set()
    histories = set()
    others = set()
    for mode, label in MODES.items():
        paired = []
        later_refusals = {}
        for store in (["sqlite"] if mode == "publish" else ["file", "sqlite"]):
            work = root / ("publish" if mode == "publish" else f"{mode}-{store}")
            rows = json.loads((work / "workspace/observations.json").read_bytes())
            validate(rows, label)
            assert all(row["store"] == store for row in rows)
            starts = json.loads((work / "queries.json").read_bytes())
            assert len(starts) == sum(row["direct"] for row in rows)
            new_provider = rows[2]["certificates"] in (15, 19) and mode != "previous"
            expected = set() if new_provider else {residual}
            assert set(starts) == (expected if mode == "consume" else expected | {LANE})
            assert [row["direct"] for row in rows[:4]] == [0, 0, len(expected), 0]
            normalized = [dict(row, store=None) for row in rows]
            if mode == "previous":
                # The old reader can find the local row before or after
                # rejecting the unknown package selector. Compare all hits.
                later_refusals[store] = [r.pop("refused") for r in normalized[5:]]
                assert all(n in (0, 1) for n in later_refusals[store])
                assert all(r["cache"]["verification_runs"]["local_rows"] == 1 for r in rows[5:])
            paired.append((starts, normalized))
            if mode == "publish":
                assert rows[3]["runs"] == 1894
                issued = rows[4]["issued"]
                assert issued["run"] == changed
                assert issued["after"] > rows[3]["runs"]
                continue
            assert rows[3]["runs"] == issued["after"]
            histories.add((rows[3]["runs"], rows[3]["verified"], rows[3]["certificates"]))
            assert rows[4]["solved"] == ([] if mode == "consume" else [LANE])
            assert rows[4]["refused"] == int(mode != "consume")
            assert rows[4]["passed"] == 70 + int(mode == "consume") + 3 * int(new_provider)
            for row in rows[4:]:
                if mode == "consume":
                    check_reuse(dict(row, events={"solver/Z3": [row["direct"]]}), FRAMING_PACKAGE_HITS, cstring=new_provider)
                if row["phase"] == "commit":
                    continue
                identities.add(comparable(row))
                proofs = dict(row["proofs"])
                lane = proofs.pop(LANE, None)
                if mode == "consume":
                    assert (lane["selector"], lane["size"]) == (8, 118)
                    assert all(lane[k] == issued[k] for k in ("run", "issuer", "obligation"))
                    result["lane"] = dict(lane, query=LANE)
                else:
                    assert lane is None
                linked = dict(row["linked_proofs"])
                if new_provider:
                    assert linked.pop(residual)["selector"] == 9
                others.add(json.dumps([proofs, linked], sort_keys=True))
        assert paired[0] == paired[-1]
        result[mode] = dict(
            server=rows[0]["server"], stores=["sqlite"] if mode == "publish" else ["file", "sqlite"],
            versions={r["package"]: r["version"] for r in rows[:4]},
            archive=rows[3]["runs"], certificates=rows[3]["certificates"], wires=starts,
            phases=[dict(package=r["package"], phase=r["phase"], starts=r["direct"],
                         passed=r["passed"], refused=({s: v[i - 5] for s, v in later_refusals.items()}
                                                      if later_refusals and i >= 5 else r["refused"]),
                         history=r.get("cache", {}).get("verification_runs")) for i, r in enumerate(rows)])
    assert len(histories) == len(identities) == len(others) == 1
    assert result["publish"]["server"] == result["consume"]["server"] == result["damaged"]["server"]
    assert result["previous"]["server"] != result["consume"]["server"]
    projection, checks, status, _ = identities.pop()
    result.update(projection=projection, checks=checks, status=status)
    (root / "lane.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=[*MODES, "compare"])
    parser.add_argument("root", type=Path)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--source", type=Path, default=PACKAGES / FRAMING)
    parser.add_argument("--store", choices=["file", "sqlite"], default="sqlite")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    if args.mode == "compare":
        compare(args.root)
    else:
        measure(args.root.resolve(), args.mode, args.server.resolve(), args.source.resolve(), args.store)
