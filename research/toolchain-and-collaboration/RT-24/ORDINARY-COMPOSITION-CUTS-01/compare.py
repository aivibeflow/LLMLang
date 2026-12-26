"""Recompute each persisted asymmetry and exact Git recovery identity."""

import argparse
import json
from pathlib import Path

ORDERS = ("git_first", "toolchain_first")
HISTORIES = ("body_edit", "same_value_recreation_in_slot")


def available_roles(restarted, new, old):
    """Translate exact snapshot hashes into roles while retaining identical-snapshot cases."""
    assert old in restarted
    return "predecessor_and_target" if new in restarted else "predecessor_only"


def recompute(data):
    """Derive state and recovery assertions independently from the raw receipts."""
    assert data["backend"] == "sqlite"
    assert set(data["histories"]) == set(data["archive"]) == set(HISTORIES)
    outcomes = {}
    inventories = data["producer_artifacts"]
    lookup_imports = []
    asymmetric = 0
    for label in HISTORIES:
        row = data["histories"][label]
        old, new = (row[key] for key in ("predecessor", "target"))
        assert old["commit"] != new["commit"]
        same = label == "same_value_recreation_in_slot"
        assert (old["tree"] == new["tree"]) == same
        assert (row["intervening"] is not None) == same
        if same:
            assert row["intervening"]["name"] == "missing_tracked_package"
            assert row["intervening"]["export"] is None
        old_artifact, new_artifact = (inventories[item["export"]]["artifact"] for item in (old, new))
        assert old_artifact["edge"] == new_artifact["edge"]
        assert (old_artifact["selected"] == new_artifact["selected"]) == same
        a, b = old_artifact["snapshot"], new_artifact["snapshot"]
        assert (a == b) == same
        observations = {}
        assert set(row["attempts"]) == set(ORDERS)
        for order, observation in row["attempts"].items():
            git_first = order == "git_first"
            assert observation["worker_exit"] == 74 and observation["worker_reply_bytes"] == 0
            assert observation["daemon_exit"] == -9
            assert observation["initial"] == {"head": old["commit"], "snapshots": [a]}
            restart = observation["restart"]
            assert restart == observation["cut"]
            assert restart == {"head": new["commit"] if git_first else old["commit"],
                               "snapshots": [a] if git_first else sorted({a, b})}
            assert observation["target_lookup_after_restart"] == (
                "MissingReference" if git_first and not same else "present"
            )
            if not same:
                asymmetric += (restart["head"] == new["commit"]) != (b in restart["snapshots"])
            assert observation["final_state"] == {"head": new["commit"], "snapshots": sorted({a, b})}
            assert observation["retry"] == observation["final"]
            for field, generation in (("before", old), ("recovered", new if git_first else old),
                                      ("final", new), ("retry", new)):
                check = observation[field]
                selected = inventories[generation["export"]]
                assert (check["commit"], check["tree"]) == (generation["commit"], generation["tree"])
                assert check["caller_edge"] == selected["artifact"]["edge"]
                assert check["selected"] == selected["artifact"]["selected"]
                assert check["snapshot"] == selected["artifact"]["snapshot"]
                assert check["import_status"] == "unchecked"
                assert check["verified_members"] == len(selected["files"]) == 47
                lookup_imports.append(check["verified_members"])
            schema = observation["tool_fields"]
            assert schema["commit_workspace"] == ["expected_revision", "run_process_cases", "workspace_id"]
            assert schema["import_package"] == ["path"]
            observations[order] = {"head": "target" if git_first else "predecessor",
                                   "catalog": available_roles(restart["snapshots"], b, a),
                                   "target_lookup": observation["target_lookup_after_restart"]}
        outcomes[label] = {"same_snapshot_and_tree": same, "cuts": observations}
    return {"histories": outcomes, "driver_cuts": sum(len(row["cuts"]) for row in outcomes.values()),
            "imports": len(lookup_imports), "tracked_member_checks": sum(lookup_imports),
            "asymmetric_restart_states": asymmetric}


def compare(first, second):
    """Confirm the reproduced effects separately from fresh author IDs."""
    assert (first["seed"], second["seed"]) == ("37", "91")
    for field in ("sources_sha256", "baseline", "server", "archive", "git", "python", "ordinary_retarget_refusal"):
        assert first[field] == second[field]
    summary = recompute(first)
    assert summary == recompute(second)
    for label in ("provider42", "provider43"):
        first_artifact, second_artifact = (data["producer_artifacts"][label]["artifact"] for data in (first, second))
        for field in ("edge", "selected", "selected_body", "version"):
            assert first_artifact[field] == second_artifact[field]
        assert first_artifact["snapshot"] != second_artifact["snapshot"]
    return summary


def main():
    """Recompute the result table from the two archived replays."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(json.loads(args.first.read_text()), json.loads(args.second.read_text())),
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
