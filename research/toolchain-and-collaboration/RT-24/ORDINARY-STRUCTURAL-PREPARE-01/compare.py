"""Recompute exact Git, mapping and catalog observations from both native receipts."""

import argparse
from gzip import decompress
import json
from pathlib import Path


HISTORIES = {"independent_duplicate", "split", "merge", "scoped_move"}
POLICIES = {"stable_entity", "explicit_lineage", "scoped_slot"}
CANDIDATE_CUTS = {"partial_export", "prepared", "published", "finalized"}


def summarize(raw):
    """Match each cut, exact selected package and replay to its original measured state."""
    assert set(raw["structural"]) == set(raw["historical_candidate"]) == HISTORIES
    candidates = raw["historical_candidate"]
    assert all(set(case["policies"]) == POLICIES for case in candidates.values())
    assert all(set(row["checkpoint_names"]) == CANDIDATE_CUTS
               for case in candidates.values() for row in case["policies"].values())
    assert raw["namespace"] == {"code": "ValidationFailed", "message": "export must belong to the package namespace"}
    source_refusals = raw["refusals"]
    structural = {}
    members_checked = 0
    for label, row in sorted(raw["structural"].items()):
        first, last = row["old_import"], row["warm_target"]
        before, target = first["generation"]["commit"], last["generation"]["commit"]
        a, b = first["mapping"]["snapshot"], last["mapping"]["snapshot"]
        assert (before, a) != (target, b)
        start = {"ref": before, "snapshots": sorted((a, b))}
        assert row["before_prepare"] == row["git_prepare"]["during"] == row["after_eof"] == row["restart"] == start
        assert row["git_prepare"]["acknowledgement"] == "prepare: ok" and row["git_prepare"]["no_commit_input"]
        assert row["git_prepare"]["exit"] == 0 and row["daemon_exit"] == -9
        assert row["first_public_recovery"] == first and row["final_public_recovery"] == row["repeat"] == last
        assert row["after_cas"] == start | {"ref": target}
        retry = row["same_old_retry"]
        assert retry["exit"] != 0 and target in retry["stderr"] and before in retry["stderr"]
        reflog_before, reflog_after = row["reflog"]
        assert reflog_after == [target, *reflog_before]
        old_map, new_map = first["mapping"], last["mapping"]
        assert old_map["callers"] == new_map["callers"] and old_map != new_map
        assert all(out["status"] == "unchecked" for out in (first, last))
        for refusal in source_refusals.get(label, []):
            original = old_map["callers"][refusal["original_caller"]]
            assert original["required_contract_hash"] == refusal["required_contract"]
            assert refusal["code"] == "VerificationFailed" and refusal["kinds"] == ["provider-guarantee"]
            assert refusal["proposed_callee"] in {row["implementation"] for row in new_map["selected"].values()}
        structural[label] = {"prepare_acknowledged_without_commit": True, "warm_target_present_at_cut": True,
                             "recovered_old_from_selected_git_head": True, "exact_post_restart_branch_updates": 1,
                             "recovered_target_twice": True, "retained_callers": len(old_map["callers"]),
                             "before": sorted(old_map["selected"]), "after": sorted(new_map["selected"]),
                             "incompatible_retargets_refused": len(source_refusals.get(label, []))}
        members_checked += sum(row[key]["members"] for key in
                               ("old_import", "warm_target", "first_public_recovery", "final_public_recovery", "repeat"))
    siblings = raw["divergent"]
    assert [row["orientation"] for row in siblings] == [["left", "right"], ["right", "left"]]
    native_conflict = raw["git_conflict"]
    assert [row["exit"] for row in native_conflict["attempts"]] == [1, 1, 0]
    for row in native_conflict["attempts"][:2]:
        assert row["mapping_stages"] == {
            number: native_conflict["mapping_blobs"][name] for number, name in
            zip(("1", "2", "3"), ("ancestor", row["ours"], row["theirs"]), strict=True)}
    divergent = {}
    for current, opposite in zip(siblings, reversed(siblings), strict=True):
        selected, competing = current["orientation"]
        base, first, denied = (current[key] for key in ("base", "selected", "second_import"))
        assert denied["attempted"] == opposite["selected"]["generation"]
        assert denied["attempted_snapshot"] == opposite["selected"]["mapping"]["snapshot"]
        assert denied["import"]["code"] == "Conflict" and denied["lookup"] == "MissingReference"
        assert current["second_import_after_restart"] == denied and current["exact_public_recovery"] == first
        assert current["reflog"][0] == current["reflog"][1] and current["daemon_exit"] == -9
        head = first["generation"]["commit"]
        before = {"ref": head, "snapshots": sorted((base["mapping"]["snapshot"], first["mapping"]["snapshot"]))}
        assert current["before_prepare"] == current["restart"] == before
        assert denied["attempted_snapshot"] not in before["snapshots"]
        stale = current["stale_prepare"]
        assert stale["stdout"].splitlines() == ["start: ok"] and stale["exit"] != 0
        assert head in stale["stderr"] and base["generation"]["commit"] in stale["stderr"]
        assert raw["divergent_refusals"][selected]["failure_kinds"] == ["provider-guarantee"]
        divergent[f"{selected}_then_{competing}"] = {"stale_git_prepare_refused": True, "reopened_selected": True,
                                                     "no_git_publication": True, "second_import": denied["import"]["code"],
                                                     "second_lookup": denied["lookup"],
                                                     "second_import_refused_after_restart": True}
        members_checked += sum(current[key]["members"] for key in
                               ("base", "selected", "second_import", "exact_public_recovery", "second_import_after_restart"))
    return {"structural": structural, "divergent": divergent, "prepared_git_transactions_ended_without_commit": 4,
            "stale_git_prepares_refused": len(divergent), "daemon_restarts": len(structural) + len(divergent),
            "tracked_payload_blob_checks": members_checked, "candidate_cuts_retained_in_structural_histories":
            sum(len(row["checkpoint_names"]) for case in candidates.values() for row in case["policies"].values())}


def main():
    """Check stable conclusions while preserving different physical run-specific addresses."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("replays", nargs="+", type=Path)
    args = parser.parse_args()
    results = []
    for path in args.replays:
        archive = path.read_bytes()
        results.append(summarize(json.loads(decompress(archive) if path.suffix == ".gz" else archive)))
    assert all(other == results[0] for other in results[1:]), results
    print(json.dumps(results[0], indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
