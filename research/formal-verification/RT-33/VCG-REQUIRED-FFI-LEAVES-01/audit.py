"""Independently derive the fixed application outcomes and check emitted evidence."""

from collections import Counter
import json
from pathlib import Path
import sys

CASES = ("borrowed_c_str", "owned_c_string", "c_callbacks")
FIRST = "first_byte(bytes, needle)"
COPY = "appends_bytes_within_capacity(output, input)"
WRAPPER = "owns_c_string(input)"
EXTERNAL_ROLES = {"body_conformance", "public_refinement"}


def oracle():
    inputs = ((), (255, 120), (255, 0, 120, 0), (0,), (255, 120, 0))
    accepted = [bytes(values).split(b"\x00")[-1] == b"" and values.count(0) == 1 for values in inputs]
    assert accepted == [False, False, False, True, True]
    contents = [255] * 1036
    assert 0 not in contents
    transferred = contents + [0]
    contents[33] = 0
    assert contents.index(0) == 33 and transferred.index(0) == 1036

    state = 0
    arguments = []
    for digit in (1, 2):
        state = 10 * state + digit
        arguments.append(state)
    block = bytearray(b"xABQy")
    start = 1
    size = 3
    returned_address = start + size - 1
    block[returned_address] = ord("!")
    block[start] = ord("Z")
    after_call = block.decode()
    block[returned_address] = ord("?")
    return {
        "borrowed": [{"bytes": list(values), "valid": valid} for values, valid in zip(inputs, accepted, strict=True)],
        "owned": {"first_nul_on_error": contents.index(0), "first_nul_on_success": transferred.index(0),
                  "transfer_request_bytes": len(transferred), "controlled_refusal_request_bytes": 17390 + 1},
        "callbacks": {"ordered_arguments": arguments, "ordered_result": arguments[0] - arguments[1],
                      "null_ordered_result": -77, "state_after_both_evaluations": state,
                      "relay": 20 * 2 + 3 + 1, "sysv_pick": 19 - 4,
                      "relative_returned_address": returned_address - start,
                      "bytes_after_call": after_call, "bytes_after_writing_through_return": block.decode()},
    }


def owned_evidence(obs):
    proof, = [row for row in obs["proof_calls"] if row["method"] == "verify_workspace"]
    assert proof["status"] == "PARTIALLY_VERIFIED"
    assert ["builtin__trap", "ASSUMED", 1] in proof["primitive_boundaries"]
    sequence = proof["sequence_checks"]
    providers = {}
    for predicate in (FIRST, COPY):
        rows = [row for row in sequence if row["predicate"] == predicate]
        assert {row["kind"] for row in rows} == EXTERNAL_ROLES | {"call_refinement"}
        assert all(row["status"] == "VERIFIED" for row in rows)
        provided, = [row for row in rows if row["kind"] == "body_conformance"]
        providers[provided["implementation_hash"]] = predicate
    verified = [row for row in sequence if row["predicate"] == WRAPPER]
    assert {row["kind"] for row in verified} == EXTERNAL_ROLES
    assert all(row["status"] == "VERIFIED" for row in verified)
    assert verified[0]["c_string_providers"] == verified[1]["c_string_providers"]
    pair = verified[0]["c_string_providers"]
    assert {entry["implementation_hash"] for entry in pair} == providers.keys()
    assert len(pair) == 2 and all(len(entry["rule_hash"]) == 64 for entry in pair)
    refused, = [entry for entry in obs["proof_calls"] if entry["status"] == "UNSUPPORTED"]
    withdrawal = [row for row in refused["sequence_checks"] if row["predicate"] == WRAPPER]
    assert refused["error"] == "VerificationFailed" and not refused["published"]
    assert {row["kind"] for row in withdrawal} == EXTERNAL_ROLES
    assert all(row["reason"] == "a required C-string provider lacks an exact body proof" for row in withdrawal)
    for level in ("False", "True"):
        native = [run for run in obs["native_runs"] if run["fixture"] == f"check_owned_c_string_{level}"]
        assert [(run["mode"], run["exit"], run["expected_diagnostic"]) for run in native] == [
            (None, 0, False), ("bad-index", 101, True), ("bad-terminator", 101, True),
            ("package-oom", -6, True), ("legacy-oom", -6, True)
        ]
    hist = Counter(entry["status"] for entry in obs["proof_calls"] if entry["error"] == "VerificationFailed")
    assert hist == {"UNKNOWN": 8, "UNSUPPORTED": 1}
    return {"provider_rules": {providers[row["implementation_hash"]]: row for row in pair},
            "wrapper_roles_verified": len(verified), "withheld_wrapper_roles_refused": len(withdrawal),
            "refusal_statuses": hist, "guard_or_allocator_runtime_refusals": 8}


def examine(receipt):
    case = receipt["case"]
    obs = receipt["observed"]
    assert obs["scenario"]["state"] == "passed", (case, obs["scenario"])
    if receipt["arm"] == "restricted":
        assert not any(receipt["managed_exec_attempts"].values())
    native = obs["native_runs"]
    built = obs["build_calls"]
    info = {"publishes": sum(item["published"] for item in obs["proof_calls"]),
            "preview_statuses": [item["status"] for item in obs["proof_calls"] if item["method"] == "verify_workspace"],
            "authoring_refusals": sum(bool(row["error"]) for row in obs["authoring"]),
            "build_refusals": sum(bool(row["error"]) for row in built),
            "artifact_statuses": [row["verification_status"] for row in built if row["artifact"]],
            "native_exits": [entry["exit"] for entry in native],
            "traced_managed_exec_attempts": receipt["managed_exec_attempts"]}
    if case == "borrowed_c_str":
        assert len(native) == 1 and native[0]["exit"] == 0 and native[0]["build_call"] == 0
        assert [row["diagnostics"] for row in built if row["error"]] == [["E0505"], ["E0502"]]
    elif case == "owned_c_string":
        assert [row["optimize"] for row in built] == [False, True]
        info |= owned_evidence(obs)
    else:
        assert info["authoring_refusals"] == 7
        rejected, = [row for row in built if row["error"]]
        assert rejected["error"] == "BuildFailed" and rejected["diagnostics"] == ["E0308"]
        assert not rejected["artifact"]
        assert [row["optimize"] for row in built if row["artifact"]] == [False, True]
        assert [(run["fixture"], run["exit"]) for run in native] == [
            ("callback_consumer_O0", 0), ("callback_sysv_O0", 0),
            ("callback_consumer_O3", 0), ("callback_sysv_O3", 0)
        ]
        proof, = [row for row in obs["proof_calls"] if row["method"] == "verify_workspace"]
        boundaries = Counter(tuple(row) for row in proof["primitive_boundaries"])
        foreign = ("find_transform", "run_transform")
        unsafe_exports = ("pick", "relay", "ordered", "notify", "buffer_byte", "visit_buffer", "read_via")
        assert boundaries == {("c_import", "ASSUMED", 1): len(foreign),
                              ("unsafe_source", "ASSUMED", 0): len(unsafe_exports)}
        info["primitive_assumption_rows"] = dict(Counter(row[0] for row in proof["primitive_boundaries"]))
    return info


def main(directory):
    stable = {}
    for case in CASES:
        arms = {}
        for arm in ("restricted", "managed"):
            files = [directory / f"{case}-{arm}-{seed}.json" for seed in (37, 91)]
            a, b = [path.read_bytes() for path in files]
            assert a == b, (case, arm)
            raw = json.loads(a)
            arms[arm] = raw["observed"], examine(raw)
        assert arms["restricted"][0] == arms["managed"][0], case
        stable[case] = {arm: report for arm, (_, report) in arms.items()}
    print(json.dumps({"source_oracle": oracle(), "cases": stable, "run_count": 12}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
