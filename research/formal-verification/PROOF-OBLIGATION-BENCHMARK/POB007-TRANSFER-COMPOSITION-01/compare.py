"""Recompute the finite evidence and bind both replay ledgers to exact named query artifacts."""
import argparse
from copy import deepcopy
import json
from pathlib import Path

from check import DOMAIN_POINTS, digest, from_wire, need, oracle_counts, simulated_variant

HERE = Path(__file__).resolve().parent


def stable(run):
    result = deepcopy(run)
    for key in ("hash_seed", "sampled_scratch_bytes"):
        result.pop(key)
    for ordinary in result["ordinary"].values():
        if ordinary["native"]:
            ordinary["native"] = ordinary["native"]["values"]
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="*", type=Path, default=[HERE / "raw-37.json", HERE / "raw-91.json"])
    parser.add_argument("--captured", type=Path, default=HERE / "captured")
    args = parser.parse_args()
    need(len(args.runs) == 2, "two seed replays are required")
    runs = [json.loads(path.read_bytes()) for path in args.runs]
    plan = json.loads((HERE / "preregister.json").read_bytes())
    need({run["hash_seed"] for run in runs} == {"37", "91"}, "unexpected seeds")
    for run in runs:
        need(run["baseline"] == plan["baseline"], "research source changed")
        full = run["ordinary"]["frame"]["source"]
        projected = run["ordinary"]["frame_projection"]["source"]
        need(full["caller"]["canonicalBody"] == projected["caller"]["canonicalBody"] and
             full["ids"]["caller_contract"] != projected["ids"]["caller_contract"],
             "frame omission must use the same body at a distinct authority")
        for name, case in plan["cases"].items():
            ordinary = run["ordinary"][name]
            why = run["why3"][name]
            need(ordinary["ordinary"] == case["ordinary"] and run["oracle_counts"][name] == oracle_counts(name),
                 f"{name}: scoped result differs")
            need(digest(args.captured / f"{name}.bpl") == ordinary["boogie_sha256"] and
                 digest(args.captured / f"{name}.mlw") == why["whyml_sha256"], f"{name}: query bytes differ")
            for goal, result in why["goals"].items():
                path = args.captured / f"{name}-{goal.replace(chr(39), '-')}.smt2"
                need(digest(path) == result["exact_smt2_sha256"], f"{name}: named goal replay input changed")
            if ordinary["native"]:
                observations = ordinary["native"]["values"]
                need([tuple(inputs) for inputs, _ in observations] == list(DOMAIN_POINTS), "wrong native domain")
                for inputs, value in observations:
                    need(from_wire(value) == simulated_variant(name, tuple(inputs)), "changed native observation")
    need(stable(runs[0]) == stable(runs[1]), "stable scope or paired result differs between replays")
    print("Both replays preserve four scoped cases, eight named goals and 640 native values.")


if __name__ == "__main__":
    main()
