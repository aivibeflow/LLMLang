"""Independently recompute exact caller-migration obligation and evidence deltas."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

FIELDS = {
    "kind": "kind",
    "callerImplHash": "caller_impl_hash",
    "calleeImplHash": "callee_impl_hash",
    "callerRequiredContractHash": "caller_required_contract_hash",
    "structImplHash": "struct_impl_hash",
    "verificationContextHash": "verification_context_hash",
}


def digest(value):
    """Hash this exact canonical JSON subset independently of the Toolchain."""
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def obligation(row):
    """Reconstruct the exact exported subject hash from its authorized fields."""
    projected = {name: row[key] for key, name in FIELDS.items() if key in row}
    calculated = digest(["llmlang-verification-obligation/v1", projected])
    assert calculated == row["obligationHash"]
    return calculated


def normalize(raw):
    """Retain scoped observations separately from fresh artifact byte identities."""
    providers = raw["providers"]
    prior_provider, new_provider = providers["1"], providers["2"]
    assert prior_provider["type_hash"] == new_provider["type_hash"]
    assert prior_provider["signature"] == new_provider["signature"]
    for key in ("advance", "leaf", "rules"):
        assert prior_provider["author_ids"][key] != new_provider["author_ids"][key]
    assert prior_provider["author_ids"]["plain"] == new_provider["author_ids"]["plain"]
    cases = {}
    scopes = []
    for row in raw["cases"]:
        counts = Counter(entry["check_boundary"] for entry in row["state_checks"])
        assert counts == {"observation": 3, "operation_exit": 3, "write": 4}
        provider = providers[row["provider"]]
        lower, upper = reversed(provider["write_values"])
        state = row["native"] if "native" in row else None
        if row["status"] == "VERIFIED":
            assert state["outputs"] == [[0, 0, 7], [lower, upper, 7]]
            assert row["publication_status"] == "published"
            subjects = {obligation(entry) for entry in row["published_obligations"]}
            assert len(subjects) == len(row["published_obligations"]) == 10
            scopes.append(subjects)
            exact_call = row["ordinary_call_subject"]
            call = exact_call["subject"]
            assert exact_call["run_statuses"] == []
            assert call["verificationContextHash"] == digest(
                ["llmlang-verification-context/v1", exact_call["context_fields"]])
            assert exact_call["context_fields"]["dependencies"] == {"state_migrate_provider": row["provider"]}
            assert call["calleeImplHash"] == provider["author_ids"]["advance"]
            assert call["callerImplHash"] == row["ids"]["update"]
            assert call["callerRequiredContractHash"] == provider["author_ids"]["plain"]
            obligation(call)
            boundary = {"ordinary_call_subject": exact_call, "state_obligations": len(subjects),
                        "native": {"outputs": state["outputs"], "linked_probe": state["linked_probe"],
                                   "archive_bytes": state["archive"]["bytes"]}}
        else:
            fail = row["failure"]["evidence"]
            assert row["status"] == "REJECTED" and row["publication_status"] == "VerificationFailed"
            assert row["published_obligations"] == [] and row["ordinary_call_subject"] is None
            assert fail["component_path"] == [] and fail["callee_step"] == 2
            assert fail["before"] == {"left.base.lower": 0, "left.base.upper": upper}
            assert fail["after"] == {"left.base.lower": lower, "left.base.upper": upper}
            boundary = {"failure": row["failure"], "state_obligations": 0}
        cases[row["name"]] = {"status": row["status"], "ids": row["ids"], "caller_body": row["caller_body"],
                              "provider": row["provider"], "report_counts": dict(counts), **boundary}
    assert len(scopes) == 2 and scopes[0].isdisjoint(scopes[1])
    return {"cases": cases, "published_new_state_obligations": 10, "reused_prior_obligation_ids": 0,
            "provider_versions": {key: {name: value for name, value in row.items() if name != "snapshot"}
                                  for key, row in providers.items()}}


def main():
    """Compare the two raw replays and emit the independently checked scoped facts."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    a, b = [normalize(json.loads(path.read_text())) for path in (args.first, args.second)]
    assert a == b
    print(json.dumps(a, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
