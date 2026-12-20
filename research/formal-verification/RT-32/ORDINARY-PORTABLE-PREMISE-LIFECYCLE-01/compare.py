"""Independently check observed ordinary cut points and archived policy rows."""

import argparse
from collections import Counter
import json
from pathlib import Path

ROLES = ("local", "provider", "leaf")
REVOKED = {"revoked-before-preview", "revoked-between-preview-and-commit"}
STALE = {"stale-parent": "stale-parent", "rebound-between-preview-and-commit": "stale-request"}


def closure(evidence):
    """Locate the first unresolved exact dependency role."""
    unavailable = [f"{evidence[role]}-{role}" for role in ROLES if evidence[role] != "checked"]
    return unavailable[0] if unavailable else "closed"


def visibility(policy, roles, authorized):
    """Derive a display disposition separately from receipt publication."""
    current = closure(roles)
    if current == "closed" and authorized:
        return "closed-evidence"
    if policy == "closed-only" or roles["local"] != "checked":
        return "hidden"
    if not authorized:
        return "inactive-draft"
    return "disputed-draft" if current.startswith("conflict-") else "conditional-draft"


def policy_model(raw):
    """Recompute both display comparisons, exact publication and retained history."""
    counts = {policy: Counter() for policy in ("closed-only", "conditional-draft")}
    for case, records in raw["candidate_policy_rows"].items():
        assert len(records) == 2
        retained = []
        for record in records:
            key, initial, final = record["policy"], record["roles"], record["current_roles"]
            status = closure(initial)
            result = "revoked" if case in REVOKED else STALE.get(case, "published" if status == "closed" else status)
            assert record["local"] == initial["local"] and record["composition"] == status
            assert record["current_composition"] == closure(final)
            assert record["publication"] == result
            active = result == "published" and case != "closed-then-revoked"
            assert bool(record["history"]) == (result == "published")
            assert record["currently_applicable_history"] == active
            before = visibility(key, initial, case != "revoked-before-preview")
            after = visibility(key, final, case not in REVOKED | {"closed-then-revoked"})
            assert record["preview_display"] == before and record["final_display"] == after
            assert record["nonpublishing_preview_recommendation"] == (
                status == "closed" and case not in ("revoked-before-preview", "stale-parent"))
            counts[key].update([result, "active" if active else "inactive", "cases"])
            retained.append(record["history"])
        assert retained[0] == retained[1]
    assert all(row["cases"] == 16 and row["published"] == 4 and row["active"] == 3 for row in counts.values())
    return {policy: dict(sorted(row.items())) for policy, row in counts.items()}


def ordinary(raw):
    """Verify observed current identity and ordinary refusal phase from the exact runs."""
    input_data = raw["ordinary"]
    results = {}
    assert input_data["public_schema_fields"]["verify_workspace"] == input_data["public_schema_fields"]["commit_workspace"]
    assert input_data["public_schema_fields"]["verify_workspace"] == ["expected_revision", "run_process_cases", "workspace_id"]
    assert input_data["public_schema_fields"]["import_package"] == ["path"]
    providers = input_data["provider_selections"]
    assert set(providers) == {"1", "2", "3", "conflicting_1"}
    provider_tokens = {}
    for role, selection in providers.items():
        assert len(selection["selections"]) == 14
        assert len({tuple(slot["target"]) for slot in selection["selections"]}) == 14
        main, = [item for item in selection["selections"] if item["binding_scope"] != ["", ""]]
        assert main["target"] == main["binding_scope"] == ["aarch64", "macos"]
        assert main["independent_value"] == 81
        assert main["delegated"] == (role in ("2", "conflicting_1"))
        assert all(slot["independent_value"] == 37 for slot in selection["selections"] if slot != main)
        provider_tokens[role] = main["implementation"]
    assert len({item["provider_snapshot"] for item in providers.values()}) == 4
    assert provider_tokens["1"] == provider_tokens["3"] != provider_tokens["2"] == provider_tokens["conflicting_1"]

    phases = input_data["phase"]
    bodies = {row["binding"]["body"] for row in phases.values()}
    callers = {row["binding"]["implementation"] for row in phases.values()}
    queries = {row["query_sha256"] for row in phases.values()}
    assert len(bodies) == len(callers) == len(queries) == 1
    assert raw["detached_local_query"] == {"verified": 2, "sha256": next(iter(queries))}
    identities = {}
    for version, row in phases.items():
        binding = row["binding"]
        assert binding["version"] == "2" and binding["dependency"] == version
        assert binding["revision"] == int(version)
        assert row["local"] == "VERIFIED" and row["roles"] == {"body": "verified", "refinement": "verified"}
        if version == "2":
            assert row["closure"] == row["publication"] == "UnsupportedProfile" and not row["admitted_context"]
        else:
            assert row["closure"] == "VERIFIED"
            assert row["publication"] == ("prior-version-published" if version == "1" else "published")
            indices = {item["kind"]: item for item in row["admitted_context"]}
            assert set(indices) == {"body_conformance", "public_refinement"}
            identities[version] = {item["contextHash"] for item in indices.values()}
        results[version] = {key: row[key] for key in ("local", "closure", "publication")}
    assert len(set.union(*identities.values())) == 4
    assert input_data["missing"]["stage"] == "apply_change_set"
    assert input_data["missing"]["code"] == "MissingDependency"
    conflict = input_data["conflicting"]
    assert conflict["stage"] == "import_package" and conflict["refusal"]["code"] == "Conflict"
    assert conflict["lookup"] == "MissingReference"
    assert conflict["separate_catalog_consumer"]["local_status"] == "VERIFIED"
    assert conflict["separate_catalog_consumer"]["terminal_status"] == "UnsupportedProfile"
    assert set(input_data["stale_revision"]) == {"verify_workspace", "commit_workspace"}
    assert {fault["code"] for fault in input_data["stale_revision"].values()} == {"StaleRevision"}
    assert input_data["old_published"]["unchanged"]
    histories = [input_data[key]["history"] for key in ("old_published", "new_published")]
    assert all(len(entry["files"]) == 47 for entry in histories)
    for entry in histories:
        assert Counter(row["role"] for row in entry["runs"]) == {"body_conformance": 2, "public_refinement": 2}
        assert all(row["status"] == "VERIFIED" for row in entry["runs"])
    return {"exact_provider_versions": len(providers), "target_selections": sum(len(row["selections"]) for row in providers.values()),
            "same_caller_binding_revisions": results, "pre_proof_refusals": ["MissingDependency", "Conflict",
                                                                            "StaleRevision", "StaleRevision"],
            "unsupported_terminal_publications": 2, "historical_files_preserved": 47, "historical_run_rows_preserved": 4}


def main():
    """Verify both exact runs while allowing genuinely changed snapshot times."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    first, second = (json.loads(path.read_text()) for path in (args.first, args.second))
    assert (first["python_seed"], second["python_seed"]) == ("37", "91")
    for name in ("baseline", "sources_sha256", "tools", "detached_local_query", "candidate_policy_rows"):
        assert first[name] == second[name]
    stable = ordinary(first)
    assert stable == ordinary(second)
    compiled = policy_model(first)
    assert compiled == policy_model(second)
    print(json.dumps({"ordinary_per_seed": stable, "candidate_policy_replay": compiled,
                      "ordinary_issuer_lifecycle_exercised": False, "criterion_c2_closed": False},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
