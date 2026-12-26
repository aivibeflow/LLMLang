"""Match isolated HTTP readers, including direct Z3 input captured by the wrapper."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path

from framing_certificates_target import FRAGMENTS, FRAMING, HEADER, LANE, LINKED, TRIM, PACKAGES, run, validate
from package_certificates_target import FORMAT, queries_sent, traced_z3

HERE = Path(__file__).resolve().parent


def compare(root):
    manifest = json.loads((HERE / "fixtures/ground_cases.json").read_text())["manifest"]
    key = [FORMAT, manifest["language_version"], manifest["language_component_registry_digest"],
           (HERE / "fixtures/frame_header_le.smt2").read_text()]
    assert sha256(json.dumps(key, separators=(",", ":")).encode()).hexdigest() == HEADER
    changed, = (root / "changed").read_text().splitlines()
    semantics = set()
    result = {}
    for mode in ("previous", "consume", "word-damaged"):
        pairs = []
        for store in ("file", "sqlite"):
            rows = json.loads((root / f"{mode}-{store}/observations.json").read_text())
            validate(rows, mode)
            pairs.append([dict(r, store=None) for r in rows])
            cold = rows[4]
            for row in rows:
                if "projection" in row:
                    semantics.add((rows[3]["version"], row["projection"], row["checks"],
                                   row["status"], tuple(row["queries"])))
            solved, hits = set(cold["solved"]), set(cold["proofs"])
            assert len(solved | hits) == 52 and not solved & hits
            assert (HEADER in hits) == (mode == "consume")
            trace = queries_sent(root / f"trace-{mode}-{store}/solver-input", manifest)
            assert len(trace) == sum(r["direct"] for r in rows) and solved <= trace
            if mode == "consume":
                proof = cold["proofs"][HEADER]
                assert proof == dict(predicate="frame_header_le()", format=FRAGMENTS,
                                     selector=5, size=322, run=changed)
            result[f"{mode}-{store}"] = dict(
                server=cold["server"], version=rows[3]["version"], checks=cold["checks"],
                projection=cold["projection"], status=cold["status"], starts=sorted(trace),
                cold_solved=sorted(solved), rechecked=sorted(hits),
                phases=[dict(operation=r["phase"], package=r["package"], direct=r["direct"],
                             history=r.get("cache", {}).get("verification_runs")) for r in rows])
        assert pairs[0] == pairs[1]
    assert len(semantics) == 1
    for store in ("file", "sqlite"):
        ok = result[f"consume-{store}"]
        for mode in ("previous", "word-damaged"):
            other = result[f"{mode}-{store}"]
            # The earlier reader also solved selected provider queries across
            # the two imports. The damaged-word run uses today's provider replay.
            extra = LINKED | {TRIM, LANE} if mode == "previous" else set()
            assert set(other["starts"]) == set(ok["starts"]) | {HEADER} | extra
            assert set(other["rechecked"]) == set(ok["rechecked"]) - {HEADER} - (extra & {LANE})
    (root / "words.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("previous", "consume", "word-damaged", "compare"))
    parser.add_argument("work", type=Path)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--store", choices=("file", "sqlite"))
    parser.add_argument("--source", type=Path, default=PACKAGES / FRAMING)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    if args.mode == "compare":
        compare(args.work)
    else:
        name = f"{args.mode}-{args.store}"
        path = args.work.resolve() / ("trace-" + name)
        path.mkdir(parents=True)
        os.environ["Z3"] = str(traced_z3(path)[0])
        run(args.server.resolve(), args.work.resolve() / name, args.source.resolve(), args.mode, args.store)
