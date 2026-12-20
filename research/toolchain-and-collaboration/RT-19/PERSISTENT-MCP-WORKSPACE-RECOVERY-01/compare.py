"""Check exact within-run recovery and independently compare stable observations."""

import argparse
import json
from pathlib import Path


def require(condition, message):
    if not condition:
        raise AssertionError(message)


def summarize(raw):
    expected = {
        (backend, api)
        for backend in ("json", "sqlite")
        for api in ("bundled", "independent")
    }
    cases = raw["cases"]
    require(len(cases) == 4 and {(row["backend"], row["client"]) for row in cases} == expected,
            "Expected the full two-by-two coverage matrix")
    projections = []
    for row in cases:
        require(row["permissions"] == {"unauthenticated_http_before": 401, "unauthenticated_http_after": 401, "endpoint_mode": "0600"},
                "Normal permission boundary")
        require(row["stale_revision"] == "StaleRevision" and row["exact_apply_reply_reused"],
                "Exact retry and stale request")
        require(all(row[key] == "Conflict" for key in (
            "external_destination_conflict", "competing_version_conflict", "committed_retry_conflict",
        )), "Conflicting authoritative package requests")
        require(row["ordinary_external_file_preserved"]
                and row["git"]["external_bytes"] == "independent external edit\n"
                and row["git"]["status"] == "M notes.txt", "External ordinary change")
        early, late = row["early"], row["late"]
        require(early["checkpoint"] == "commit_workspace/write pending journal"
                and late["checkpoint"] == "commit_workspace/publish package", "Exact fault checkpoints")
        for fault in (early, late):
            require(fault["catalog_did_not_select_target"]
                    and fault["process_exit"] == -9 and fault["reply_lost"], "Interrupted request")
            require(len(fault["complete_staged_or_published_inventory"]) >= 8, "Persisted package inventory")
        require(not early["package_already_visible"] and late["package_already_visible"],
                "Different publication boundary observations")
        before = early["complete_staged_or_published_inventory"]
        after = late["complete_staged_or_published_inventory"]
        require(before.keys() == after.keys() and len(before) == 47, "Full matching file inventory")
        require({name for name in before if before[name] != after[name]} == {
            "package.json", "verification_runs.dump", "verification_runs.index.json",
            "verification_runs.json",
        }, "Fresh verification may change its time-bound record and package metadata")
        require(late["pending_snapshot"] == row["new_snapshot"] and row["recovered_package_exact_bytes"],
                "Exact already-published snapshot recovered")
        require(row["old_snapshot"] != row["new_snapshot"], "Two distinct historical snapshots")
        for key, number, edge_keys in (
            ("old", 42, ("old_proof_edges", "old_package_edges")),
            ("winner", 43, ("winner_proof_edges", "new_package_edges")),
            ("loser", 44, ("loser_proof_edges",)),
        ):
            pins = row[f"{key}_pins"]
            require(pins["author_body"] == f"{{ return {number}; }}", "Exact source body")
            require([pins["main"], pins["add"], pins["contract"]] in row[edge_keys[0]],
                    f"Exact checked call edge for {key}")
            if len(edge_keys) == 2:
                require([pins["main"], pins["add"], pins["contract"]] in row[edge_keys[1]],
                        f"Exact packaged call edge for {key}")
        projections.append({
            key: row[key] for key in ("old_pins", "winner_pins", "loser_pins",
                                      "old_proof_edges", "winner_proof_edges", "loser_proof_edges",
                                      "old_package_edges", "new_package_edges", "git", "permissions")
        })
    require(all(row == projections[0] for row in projections), "Stable source/graph/client agreement")
    return {
        "matrix": sorted(f"{row['backend']}-{row['client']}" for row in cases),
        "actual_daemon_exits": len(cases) * 2,
        "already_published_exact_recoveries": len(cases),
        "staged_early_attempts_discarded": len(cases),
        "shared_stable_observations": projections[0],
        "staged_successor_id_differs_from_late_retry": sum(
            row["early"]["pending_snapshot"] != row["late"]["pending_snapshot"] for row in cases
        ),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", nargs=2, type=Path)
    args = parser.parse_args()
    first, second = (summarize(json.loads(path.read_bytes())) for path in args.raw)
    extra = "staged_successor_id_differs_from_late_retry"
    differences = [first.pop(extra), second.pop(extra)]
    require(first == second, "Stable observations must match on both replays")
    print(json.dumps(first | {extra: differences}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
