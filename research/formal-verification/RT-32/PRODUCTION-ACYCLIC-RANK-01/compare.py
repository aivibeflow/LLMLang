"""Compare two exact production SPG and Lean replays."""
import argparse
from copy import deepcopy
import json
from pathlib import Path

from check import BASELINE, need

HERE = Path(__file__).resolve().parent


def stable(run):
    projection = deepcopy(run)
    for name in ("hash_seed", "snapshot", "sampled_scratch_bytes"):
        projection.pop(name)
    observed = projection["cases"]["reference"]["native"]
    for name in ("snapshot", "artifact_sha256"):
        observed.pop(name)
    return projection


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="*", type=Path,
                        default=[HERE / "raw-37.json", HERE / "raw-91.json"])
    args = parser.parse_args()
    need(len(args.runs) == 2, "two replay files are required")
    runs = [json.loads(path.read_bytes()) for path in args.runs]
    need({run["hash_seed"] for run in runs} == {"37", "91"}, "two fixed replay seeds are required")
    for run in runs:
        reference = run["cases"]["reference"]
        changed = run["cases"]["changed_provider"]
        need(run["baseline"] == BASELINE, "research source pin changed")
        need(reference["accepted"] and reference["status"] == "VERIFIED" and
             reference["native"]["snapshot"] == run["snapshot"] and run["reimport_status"] == "unchecked",
             "exact publication/build/reimport authority differs")
        need(not changed["accepted"] and changed["status"] == "REJECTED", "changed provider admitted")
        proof = run["proof"]
        need(proof["model_observations"] == reference["native"]["values"] == [[0, 2], [1, 3], [2, 4]],
             "kernel model and native observations differ")
        need(len(proof["axiom_audit"]) == 11 and set(proof["negative_kernel_runs"]) == {"wrong_provider", "equal_rank"},
             "an exact positive or negative generated judgment is missing")
        graph = proof["reference_graph"]
        edges = graph["occurrences"]
        need([edge["index"] for edge in edges] == [0, 1] and len({edge["required"] for edge in edges}) == 2,
             "the two exact selected occurrences were collapsed")
        need(all(graph["ranks"][edge["callee"]] < graph["ranks"][edge["caller"]] for edge in edges),
             "the exact selected rank fails to descend")
    need(stable(runs[0]) == stable(runs[1]), "source, model or proof projection differs between replays")
    print("Two ordinary published SPGs match both selected edges, 11 checked theorems and three native outputs.")


if __name__ == "__main__":
    main()
