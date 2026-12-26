"""Independently recompute the observed bound-call edge and migration outcomes."""

import argparse
from hashlib import sha256
import json
from pathlib import Path


def obligation_hash(subject):
    """Recompute the exact call obligation from its exported declared fields."""
    fields = {
        "kind": subject["kind"], "callee_impl_hash": subject["calleeImplHash"],
        "caller_impl_hash": subject["callerImplHash"],
        "caller_required_contract_hash": subject["callerRequiredContractHash"],
        "verification_context_hash": subject["verificationContextHash"],
    }
    data = json.dumps(["llmlang-verification-obligation/v1", fields], sort_keys=True, separators=(",", ":")).encode()
    computed = sha256(data).hexdigest()
    assert computed == subject["obligationHash"]
    return computed


def check(raw):
    """Validate separate executable, scope, binding and proof-evidence effects."""
    a, b = raw["accepted"]
    assert a["verification_status"] == b["verification_status"] == "ASSUMPTIONS_RECORDED"
    before, after = (row["provider"] for row in (a, b))
    assert before["verification"] == "NO_OBLIGATIONS" and after["verification"] == "ASSUMPTIONS_RECORDED"
    for name in ("interface", "record", "required"):
        assert before[name] == after[name]
    assert before["callee"] != after["callee"]
    assert a["provider_snapshot"] != b["provider_snapshot"] and a["consumer_snapshot"] != b["consumer_snapshot"]
    hashes = []
    for row, version, value in zip((a, b), ("1", "2"), (7, 23), strict=True):
        call = row["selected_call"]
        provider = row["provider"]
        selected = call["selected_obligation"]
        assert call["exact_provider_version"] == version
        assert selected["kind"] == "call_compatibility"
        assert selected["callerImplHash"] == call["exact_caller"]
        assert selected["calleeImplHash"] == provider["callee"]
        assert selected["callerRequiredContractHash"] == provider["required"] == call["required"]
        assert {provider["callee"], provider["required"]} <= set(call["resolved_resource_outgoing"])
        assert call["call_run_statuses"] == []
        hashes.append(obligation_hash(selected))
        assert row["native"]["build_verification"] == "unchecked"
        assert row["native"]["exit_code"] == value
    assert hashes[0] != hashes[1]
    old, new = [item["selected_call"] for item in (a, b)]
    assert old["bound_body"] == new["bound_body"]
    assert old["exact_caller"] != new["exact_caller"]
    assert old["selected_obligation"]["verificationContextHash"] != new["selected_obligation"]["verificationContextHash"]
    refusal = raw["refused_dependency_repin"]
    assert refusal["code"] == "ValidationFailed"
    assert refusal["revision"] == 0
    assert refusal["workspace_revision_unchanged"] and refusal["prior_snapshot_still_exact"]
    assert refusal["closure_change_requested"] == ["1", "2"]
    assert "thread_block" in refusal["detailed_message"]
    assert refusal["effect_path"].endswith("join_worker -> builtin::thread_join_i64")
    # Fresh executables can differ even though the admitted callers, proofs,
    # closure identities, file sizes and native observations agree.
    rows = []
    for row in (a, b):
        native = row["native"]
        rows.append(row | {"native": {"bytes": native["artifact"]["bytes"],
                                      "build_verification": native["build_verification"],
                                      "exit_code": native["exit_code"]}})
    return {"accepted": rows, "refused_dependency_repin": refusal, "exact_call_subjects": 2,
            "bound_call_verification_runs": 0, "checked_native_cases": 2}


def main():
    """Compare both raw evidence runs and emit exact repeatable findings."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    a, b = [check(json.loads(path.read_text())) for path in (args.first, args.second)]
    assert a == b
    print(json.dumps(a, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
