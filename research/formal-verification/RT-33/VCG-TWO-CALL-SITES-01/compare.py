"""Compare proof roles, actual native values and frozen Boogie inputs."""
import argparse
from copy import deepcopy
import json
from pathlib import Path

from check import digest, identity, need, oracle

HERE = Path(__file__).resolve().parent


def projection(run):
    stable = {name: value for name, value in run.items() if name not in {"hash_seed", "sampled_scratch_bytes"}}
    stable = deepcopy(stable)
    reference = stable["cases"]["reference"]["legacy"]
    reference["native"] = reference["native"]["values"]
    return stable


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="*", type=Path,
                        default=[HERE / "raw-37.json", HERE / "raw-91.json"])
    parser.add_argument("--captured", type=Path, default=HERE / "captured")
    args = parser.parse_args()
    need(len(args.runs) == 2, "two replay files are required")
    runs = [json.loads(path.read_bytes()) for path in args.runs]
    scopes = json.loads((HERE / "preregister.json").read_bytes())
    need({run["hash_seed"] for run in runs} == {"37", "91"}, "unexpected replay seeds")
    for run in runs:
        need(run["baseline"] == scopes["baseline"] and run["cases"].keys() == scopes["cases"].keys(),
             "missing preregistered cases or source pin")
        need(run["model_sha256"] == digest(HERE / "Modular.lean"), "Lean model changed")
        for label, result in run["cases"].items():
            need(result["obligations"] == oracle(label), f"{label}: exact Lean-roster projection changed")
            need(result["evidence"] == {"subject": identity(result["vir"]), "obligations": oracle(label)},
                 f"{label}: stale detached authority")
            need(digest(args.captured / f"{label}.bpl") == result["legacy"]["wire_sha256"],
                 f"{label}: saved backend wire differs")
            need(result["legacy"]["accepted"] == (label == "reference"), f"{label}: unexpected publication")
        need(run["cases"]["reference"]["legacy"]["native"]["values"] == [[0, 2], [1, 3], [2, 4]],
             "native values differ")
        need(len(run["controls"]) == 5, "missing negative candidate controls")
    need(projection(runs[0]) == projection(runs[1]), "stable evidence differs")
    print("Two replays agree on five exact cases, 55 bounded role rows, five backend inputs and three native values.")


if __name__ == "__main__":
    main()
