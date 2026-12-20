"""Recompute ordinary Git and caller results and the four archived candidate rows."""

import argparse
import json
from pathlib import Path

POLICIES = ("stable_entity", "explicit_lineage", "scoped_slot")
STATES = ("prepared", "git_published", "result_recorded")
CHECKPOINTS = {
    "partial_export": (False, False, False),
    "prepared": (True, False, False),
    "published": (True, True, False),
    "finalized": (True, True, True),
}
SELECTIONS = {
    "independent_duplicate": ({"public_a": 42}, {"public_a": 42, "public_b": 42}),
    "split": ({"public_a": 42}, {"public_legacy": 43, "public_modern": 44}),
    "merge": ({"public_legacy": 43, "public_modern": 44}, {"public_joined": 45}),
    "scoped_move": ({"public_a": 42}, {"other_a": 42}),
}
CALLER_ROUTES = {
    "independent_duplicate": ("unchanged_pin", "unchanged_pin", "unchanged_pin"),
    "split": ("unresolved", "multiple_successors", "unresolved"),
    "merge": ("unresolved", "compatibility_required", "unresolved"),
    "scoped_move": ("authority_required", "authority_required", "unresolved"),
}


def archive_outcomes(data):
    """Derive every checkpoint and identity relation from the retained candidate results."""
    outcomes = {}
    for history, row in data["archive"].items():
        policies = {}
        for policy, expected in zip(POLICIES, CALLER_ROUTES[history], strict=True):
            candidate = row["policies"][policy]
            mapping = candidate["mapping"]
            assert mapping["before"] == row["history"]["before"]
            assert mapping["candidate"] == row["history"]["after"]
            assert len(mapping["callers"]) == (2 if history == "merge" else 1)
            assert all(caller["retarget_proposal"] == expected and caller["old_pin"] == caller["preserved_pin"]
                       for caller in mapping["callers"])
            exits = candidate["exits"]
            assert set(exits) == set(CHECKPOINTS)
            for label, flags in CHECKPOINTS.items():
                cell = exits[label]
                assert cell["checkpoint"] == dict(zip(STATES, flags, strict=True))
                assert cell["process_exit"] == 37 and cell["repeat_identical"]
                assert cell["recovered"]["status"] == "committed"
                assert cell["recovered"]["mapping_revision"] == mapping["mapping_revision"]
                assert cell["recovered"]["snapshot"] == row["history"]["after"]["snapshot"]
                assert cell["recovered"] == exits["finalized"]["recovered"]
            policies[policy] = {"route": expected, "reproduced_cuts": len(exits)}
        outcomes[history] = policies
    assert set(outcomes) == set(SELECTIONS)
    return outcomes


def ordinary_outcomes(data):
    """Check the exact pins against the known ordinary interface transitions."""
    assert data["producer_removed"]
    assert set(data["histories"]) == set(SELECTIONS)
    assert data["foreign_namespace_refusal"] == {
        "code": "ValidationFailed", "message": "export must belong to the package namespace"}
    assert set(data["commit_workspace_fields"]) == {"workspace_id", "expected_revision", "run_process_cases"}
    observations = {}
    for history, expected in SELECTIONS.items():
        before, after = data["histories"][history]
        assert before["recovered"]["callers"] == after["recovered"]["callers"]
        assert before["generation"]["commit"] != after["generation"]["commit"]
        assert before["mapping"] != after["recovered"] and after["mapping"] != before["recovered"]
        roles = {}
        for label, row, selections in zip(("before", "after"), (before, after), expected, strict=True):
            assert row["verified"] == "VERIFIED" and row["import_status"] == "unchecked"
            assert row["mapping"] == row["recovered"] and len(row["files"]) == 47
            selected = row["recovered"]["selected"]
            assert {name: selected[name]["canonicalBody"] for name in selected} == {
                name: f"{{ return {number}; }}" for name, number in selections.items()}
            roles[label] = {"logical_bindings": selected, "retained_callers": row["recovered"]["callers"],
                            "tracked_payload_blob_count": len(row["files"])}
        if history == "independent_duplicate":
            a, b = (roles["after"]["logical_bindings"][name] for name in ("public_a", "public_b"))
            assert a["implementation"] == b["implementation"] and a["interface"] != b["interface"]
        if history == "scoped_move":
            a = roles["before"]["logical_bindings"]["public_a"]
            b = roles["after"]["logical_bindings"]["other_a"]
            assert a["implementation"] == b["implementation"] and a["interface"] != b["interface"]
        observations[history] = roles
    refusals = data["verification_refusals"]
    assert set(refusals) == {"split", "merge"}
    for history, results in refusals.items():
        target = observations[history]["after"]
        proposed = {item["implementation"] for item in target["logical_bindings"].values()}
        assert len(results) == 2
        for row in results:
            original = target["retained_callers"][row["original_caller"]]
            assert original["required_contract_hash"] == row["required_contract"]
            assert row["proposed_callee"] in proposed and row["proposed_callee"] != original["callee"]
            assert row["code"] == "VerificationFailed" and row["kinds"] == ["provider-guarantee"]
    return observations


def compare(first, second):
    """Separate within-run exact joins from stable cross-author observations."""
    for field in ("baseline", "sources_sha256", "server", "git", "python", "archive", "verification_refusals"):
        assert first[field] == second[field]
    archive = archive_outcomes(first)
    observed = ordinary_outcomes(first)
    assert observed == ordinary_outcomes(second)
    assert (first["python_seed"], second["python_seed"]) == ("37", "91")
    differences = {}
    for history in SELECTIONS:
        differences[history] = []
        for a, b in zip(first["histories"][history], second["histories"][history], strict=True):
            assert a["mapping"]["snapshot"] != b["mapping"]["snapshot"]
            assert a["files"].keys() == b["files"].keys()
            differences[history].append(sorted(name for name in a["files"] if a["files"][name] != b["files"][name]))
    return {"ordinary": observed, "candidate": archive, "changed_files_across_authors": differences,
            "ordinary_cold_imports_per_seed": sum(len(roles) for roles in observed.values()),
            "tracked_blob_checks_per_seed": sum(row["tracked_payload_blob_count"]
                                                for roles in observed.values() for row in roles.values()),
            "contract_refusals_per_seed": sum(len(rows) for rows in first["verification_refusals"].values()),
            "native_ordinary_coordinated_cuts": 0,
            "tracked_role_crossed_join_refusals_per_seed": 2 * len(observed),
            "candidate_cuts_in_same_histories": sum(row["reproduced_cuts"] for policies in archive.values()
                                                   for row in policies.values())}


def main():
    """Check both exact receipts and write the deterministic summary."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(json.loads(args.first.read_text()), json.loads(args.second.read_text())),
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
