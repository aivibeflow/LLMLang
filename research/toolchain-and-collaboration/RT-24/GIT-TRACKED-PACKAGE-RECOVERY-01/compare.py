"""Independently recompute retained Git and Toolchain observations from two raw receipts."""

import argparse
import json
from pathlib import Path


def project(row):
    """Compare only semantic roles and outcome fields before adding exact archive variation."""
    observation = row.get("observed", {})
    runs = observation.get("verification_runs", [])
    return {"name": row["name"], "import": row.get("import_status", row.get("import_code")),
            "lookup_after_failure": row.get("snapshot_lookup"),
            "tracked_files": len(row["tracked_payload"]),
            "tracked_file_bytes": sum(file["bytes"] for file in row["tracked_payload"].values()),
            "selected_provider": observation.get("selected"), "provider_body": observation.get("selected_body"),
            "exact_edge": observation.get("edge"), "caller_body": observation.get("caller_body"),
            "verification_rows": sorted((run["obligation"], run["remaining_record_sha256"]) for run in runs)}


def compare(first, second):
    """Retain matching effect and identity relations without equating separate authored snapshots."""
    projections = {}
    for left, right in zip(first["generations"], second["generations"], strict=True):
        projected = project(left)
        assert projected == project(right)
        assert left["tracked_payload"].keys() == right["tracked_payload"].keys()
        variation = sorted(name for name, file in left["tracked_payload"].items()
                           if file != right["tracked_payload"][name])
        accepted = projected["import"] == "unchecked"
        if accepted:
            assert left["observed"]["snapshot"] != right["observed"]["snapshot"]
            assert left["commit"] != right["commit"]
            assert variation == ["package.json", "verification_runs.dump",
                                 "verification_runs.index.json", "verification_runs.json"]
        else:
            assert projected["import"] == "IoError" and projected["lookup_after_failure"] == "MissingReference"
            assert not variation
        projections[left["name"]] = projected | {"files_with_different_cross_run_bytes": variation}
    assert len(projections) == 5
    for raw in (first, second):
        original, renamed, edited, missing, recreated = raw["generations"]
        assert original["observed"] == renamed["observed"]
        assert original["tracked_payload"] == renamed["tracked_payload"]
        assert edited["tree"] == recreated["tree"] and edited["commit"] != recreated["commit"]
        assert edited["observed"] == recreated["observed"]
        assert edited["alias"] == recreated["alias"] == missing["alias"]
        assert renamed["observed"]["edge"] == edited["observed"]["edge"]
        assert renamed["observed"]["selected"] != edited["observed"]["selected"]
        assert raw["producer_catalog_absent_after_export"]
        assert raw["ordinary_incompatible_retarget"]["code"] == "VerificationFailed"
        assert sum(len(row["tracked_payload"]) for row in raw["generations"]) == 188
        assert raw["compared_archived_cuts"] == 36
        assert raw["compared_archived_histories"] == {"body_edit": 3, "presentation_rename": 3,
                                                     "same_value_recreation_in_slot": 3}
    assert first["inputs_sha256"] == second["inputs_sha256"]
    return {"generations": projections, "exact_imports_per_replay": 4,
            "missing_import_refusals_per_replay": 1, "checked_git_blob_reads_per_replay": 188,
            "archived_cut_records_cross_checked": 36, "ordinary_coordinated_process_cuts": 0,
            "allocated_scratch_bytes_at_final_sample": [raw["final_allocated_scratch_bytes"] for raw in (first, second)]}


def main():
    """Read both exact run ledgers and write a comparison."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    result = compare(json.loads(args.first.read_text()), json.loads(args.second.read_text()))
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
