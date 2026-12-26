"""Compare archived ordinary six-transition traces, scalar goals and linked refusals."""
import argparse
from copy import deepcopy
import json
from pathlib import Path

from check import BASELINE, digest, expected_trace, need, unpack

HERE = Path(__file__).resolve().parent
SCOPES = {"reference": "VERIFIED", "stutter": "VERIFIED", "stutter_strict_claim": "REJECTED",
          "linked_reference": "UNSUPPORTED", "linked_stutter": "UNSUPPORTED"}


def stable(run):
    result = deepcopy(run)
    for key in ("hash_seed", "sampled_scratch_bytes"):
        result.pop(key)
    for case in result["ordinary"].values():
        if case["native"] is not None:
            case["native"] = case["native"]["observations"]
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="*", type=Path, default=[HERE / "raw-37.json", HERE / "raw-91.json"])
    parser.add_argument("--captured", type=Path, default=HERE / "captured")
    args = parser.parse_args()
    need(len(args.runs) == 2, "two seed replays are required")
    runs = [json.loads(path.read_bytes()) for path in args.runs]
    need({run["hash_seed"] for run in runs} == {"37", "91"}, "unexpected hash seeds")
    for run in runs:
        need(run["baseline"] == BASELINE and run["ordinary"].keys() == SCOPES.keys(),
             "source baseline or case roster changed")
        for name, status in SCOPES.items():
            case = run["ordinary"][name]
            need(case["ordinary"] == status and digest(args.captured / f"{name}.bpl") == case["boogie_sha256"],
                 f"{name}: capture or verification scope changed")
            if status == "VERIFIED":
                rows = case["native"]["observations"]
                need([row["n"] for row in rows] == list(range(6)), "native domain incomplete")
                for row in rows:
                    need(unpack(row["packed"]) == row["trace"] == expected_trace(row["n"], name == "stutter"),
                         f"{name}: native trace changed")
            else:
                need(case["native"] is None and case["commit"] == "VerificationFailed",
                     f"{name}: unsupported or false scope gained publication")
        need(run["kernel_trace_tables"] == [[expected_trace(n, stalled) for n in range(6)]
                                             for stalled in (False, True)], "kernel and independent model differ")
    need(stable(runs[0]) == stable(runs[1]), "scoped observations differ between sessions")
    print("Both replays preserve five ordinary cases, five generated Boogie inputs and twelve exact native traces.")


if __name__ == "__main__":
    main()
