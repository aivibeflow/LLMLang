"""Adjudicate invariant observations and exact per-replay publication drift."""

import argparse
import json
from pathlib import Path


def main():
    """Compare two fresh authoring receipts without discarding either exact receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipts", nargs=2, type=Path)
    options = parser.parse_args()
    one, two = (json.loads(path.read_text()) for path in options.receipts)
    common = ("registry_study_id", "criterion", "source_commit", "server_source_commit",
              "server_sha256", "python", "git", "archive", "native_combined_interruption_recovery_observations")
    assert all(one[key] == two[key] for key in common)
    left, right = one["ordinary_toolchain"], two["ordinary_toolchain"]
    assert {key: value for key, value in left.items() if key != "versions"} == {
        key: value for key, value in right.items() if key != "versions"
    }
    for receipt in (one, two):
        versions = receipt["ordinary_toolchain"]["versions"]
        assert receipt["fresh_catalog_snapshot_ids"] == [row["snapshot"] for row in versions]
        git = receipt["ordinary_git"]
        assert git["initial"]["tree"] != git["renamed"]["tree"]
        assert git["recreated"]["tree"] == git["renamed"]["tree"]
        assert git["recreated"]["commit"] != git["renamed"]["commit"]
        assert git["fresh_clone_reconstructed_final_bytes"]
        assert not git["old_blob_equals_changed_worktree"]
        assert not git["stale_alias_snapshot_equals_changed_package"]
        for label in ("source_alias", "renamed_alias"):
            assert git[label]["snapshot"] == versions[0]["snapshot"]
            assert git[label]["caller"] == versions[0]["edge"]
    assert one["ordinary_git"]["recreated"]["tree"] != two["ordinary_git"]["recreated"]["tree"]
    package_results = []
    for a, b in zip(left["versions"], right["versions"], strict=True):
        stable = ("version", "edge", "caller_body", "selected", "selected_body")
        assert all(a[key] == b[key] for key in stable)
        assert a["snapshot"] != b["snapshot"]
        assert a["export_files"].keys() == b["export_files"].keys()
        changed = sorted(key for key in a["export_files"] if a["export_files"][key] != b["export_files"][key])
        assert changed == ["package.json", "verification_runs.index.json", "verification_runs.json"]
        rows_a, rows_b = a["verification_runs"], b["verification_runs"]
        stable_run_fields = ("obligation", "remaining_record_sha256")
        assert [tuple(row[key] for key in stable_run_fields) for row in rows_a] == [
            tuple(row[key] for key in stable_run_fields) for row in rows_b
        ]
        assert {row["id"] for row in rows_a}.isdisjoint(row["id"] for row in rows_b)
        assert {row["checked_at"] for row in rows_a}.isdisjoint(row["checked_at"] for row in rows_b)
        package_results.append({
            "version": a["version"], "snapshot_stable_across_fresh_authoring": False,
            "exact_import_recovered_within_each_replay": True,
            "caller_edge_stable_across_fresh_authoring": True,
            "changed_export_files": changed, "run_row_count_per_replay": len(rows_a),
            "run_rows_equal_except_checked_at_and_run_id": True,
        })
    summary = {
        **{key: one[key] for key in ("registry_study_id", "criterion", "source_commit", "server_source_commit")},
        "archive_process_cuts_total": one["archive"]["archive_only_recovery_cut_count"],
        "archived_history_scheme_pairs_compared": sum(len(h) for h in one["archive"]["projections"].values()),
        "ordinary_cohort_history_count": len(one["archive"]["projections"]),
        "native_combined_interruption_recovery_observations": one["native_combined_interruption_recovery_observations"],
        "ordinary_package_versions": package_results,
        "incompatible_retarget": left["incompatible_retarget"],
        "fresh_git_clones": 2,
        "equal_tree_after_recreation_within_each_replay": True,
        "alias_tree_stable_across_fresh_authoring": False,
    }
    print(json.dumps(summary, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
