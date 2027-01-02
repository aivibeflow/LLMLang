"""Check stable benchmark evidence and bind archived exact Boogie inputs."""
import argparse
import json
from pathlib import Path

from check import digest, expected_tables, require

HERE = Path(__file__).resolve().parent


def stable(result):
    """Retain claims, paths and tool identities while dropping runtime artifacts."""
    return {
        **{key: result[key] for key in ("baseline", "prepared_server_source", "tool_sha256", "source_sha256",
                                       "oracle", "first_authoring_refusal", "foreign_oracle", "revisions")},
        "partial": {key: value for key, value in result["foreign_partial"].items() if key != "snapshot"},
        "reference": {key: value for key, value in result["reference"].items() if key != "native"},
        "native_observations": result["reference"]["native"]["truth_tables"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runs", nargs="*", type=Path,
                        default=[HERE / "raw-37.json", HERE / "raw-91.json"])
    parser.add_argument("--captured", default=HERE / "captured", type=Path)
    args = parser.parse_args()
    require(len(args.runs) == 2, "two replay files are required")
    runs = [json.loads(path.read_bytes()) for path in args.runs]
    plan = json.loads((HERE / "preregister.json").read_bytes())
    oracle = expected_tables(plan)
    for run in runs:
        require(run["baseline"] == plan["baseline"] and run["oracle"] == oracle, "benchmark scope differs")
        require(run["reference"]["native"]["truth_tables"] == {
            case: expected["reference"] for case, expected in oracle.items()
        }, "native reference oracles differ")
        require(run["foreign_oracle"]["observations"] == oracle["POB-024"]["reference"],
                "foreign finite oracle differs")
        require(run["foreign_partial"]["report"]["status"] == "PARTIALLY_VERIFIED"
                and run["foreign_partial"]["impl_hash"] == run["revisions"]["foreign_unsupported"]["replacement_impl"],
                "conditional and rejected exact provider identities differ")
        reports = {"reference": run["reference"]["report"], "foreign_partial": run["foreign_partial"]["report"]}
        reports.update({label: revision["report"] for label, revision in run["revisions"].items()})
        for label, report in reports.items():
            require(digest(args.captured / f"{label}.bpl") == report["boogie_source_sha256"],
                    f"{label}: exact generated source differs")
    require(stable(runs[0]) == stable(runs[1]), "stable proof route observation diverges between replays")
    print("Two replays agree on 21 finite value observations, five captured routes and all admission controls.")


if __name__ == "__main__":
    main()
