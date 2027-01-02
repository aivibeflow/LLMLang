"""Recompute and compare the stable projection of two ordinary native replays."""
import argparse
import json
from pathlib import Path

from check import expectation, require

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="*", type=Path,
                        default=[HERE / "raw-37.json", HERE / "raw-91.json"])
    paths = parser.parse_args().runs
    require(len(paths) == 2, "two replay files are required")
    runs = [json.loads(path.read_bytes()) for path in paths]
    plan = json.loads((HERE / "preregister.json").read_bytes())
    require({run["python_hash_seed"] for run in runs} == {"37", "91"}, "unexpected replay seeds")
    cases = {"initial": set(range(8)), "revised": {0, 1, 2, 5, 6, 7}}
    for run in runs:
        require(run["baseline"] == plan["baseline"], "scope baseline differs")
        for (label, observed_cases), fuel in zip(cases.items(), plan["expected_budget"]):
            record = run[label]
            require(set(record["observations"]) == {str(case) for case in observed_cases}, "missing native case")
            require(record["observations"] == {
                str(case): expectation(case, fuel, plan["requested_steps"]) for case in observed_cases
            }, f"trace differs on {label}")
            require(record["snapshot"] == record["reimport_snapshot"] == record["build"]["snapshot_id"],
                    "native build and package snapshots differ")
            require(record["verify_workspace"] == "ASSUMPTIONS_RECORDED" and record["reimport"] == "unchecked",
                    "verification scope changed")
        require(run["initial"]["snapshot"] != run["revised"]["snapshot"], "snapshot reuse after budget revision")
        require(run["stored_bodies"]["budget"]["implementation"] != run["revised_budget"]["implementation"],
                "fuel revision kept the old implementation identity")
    for key in ("probes", "maintained_sources_sha256", "observer_source_sha256", "tool_sha256"):
        require(runs[0][key] == runs[1][key], f"replay divergence: {key}")
    print("Two replays match 14 native path predictions and agree on four refusal probes.")


if __name__ == "__main__":
    main()
