"""Check exact paired scalar runs and derive POB-039 scopes from native outputs."""
import argparse
from copy import deepcopy
import json
from pathlib import Path

from check import BASELINE, EXPECTED, digest, need, populations

HERE = Path(__file__).resolve().parent


def stable(result):
    copy = deepcopy(result)
    for transient in ("hash_seed", "sampled_scratch_bytes"):
        copy.pop(transient)
    native = copy["ordinary"]["truthful_tables"]["native"]
    copy["ordinary"]["truthful_tables"]["native"] = native["values"]
    return copy


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="*", type=Path, default=[HERE / "raw-37.json", HERE / "raw-91.json"])
    parser.add_argument("--captured", type=Path, default=HERE / "captured")
    args = parser.parse_args()
    need(len(args.runs) == 2, "two source-pinned seed replays are required")
    runs = [json.loads(path.read_bytes()) for path in args.runs]
    plan = json.loads((HERE / "preregister.json").read_bytes())
    need({run["hash_seed"] for run in runs} == {"37", "91"}, "unexpected replay seeds")
    for run in runs:
        need(run["baseline"] == BASELINE and run["lean_sha256"] == digest(HERE / "Distribution.lean"),
             "recorded source and model identities do not agree")
        procedures = run["ordinary"]
        positive = procedures["truthful_tables"]
        need(positive["status"] == "VERIFIED" and positive["native"]["values"] == EXPECTED,
             "ordinary scalar proof or native observation differs")
        need(run["populations"] == populations(plan["cases"], positive["native"]["values"]),
             "independent joint-law and O2 observations changed")
        for label, record in procedures.items():
            need(digest(args.captured / f"{label}.bpl") == record["boogie_sha256"], "exact proof wire changed")
            if label != "truthful_tables":
                need(record["commit"] == "VerificationFailed" and record["native"] is None,
                     "refused strong claim obtained a package")
    need(stable(runs[0]) == stable(runs[1]), "two ordinary replays disagree on stable evidence")
    print("Both replays match three Boogie inputs, 20 native pointwise values and four joint-law outcomes.")


if __name__ == "__main__":
    main()
