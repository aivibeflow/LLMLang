"""Verify the stable projection of two archived or freshly generated replays."""
import argparse
import json
from pathlib import Path

from check import expected_trace, require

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
    for run in runs:
        require(run["baseline"] == plan["baseline"], "scope baseline differs")
        require(run["observations"] == expected_trace(plan["inputs"]), "resource trace differs")
        require(run["publication"] == run["reimport_snapshot"] == run["build"]["snapshot_id"],
                "native build and package snapshots differ")
    for key in ("observations", "budget_attachment_refusal", "verification_status", "reimport",
                "provider_source_sha256", "maintained_sources_sha256", "tool_sha256", "primitive_boundaries"):
        require(runs[0][key] == runs[1][key], f"replay divergence: {key}")
    print("Two replays agree on nine independently derived accounting rows and the typed boundary refusal.")


if __name__ == "__main__":
    main()
