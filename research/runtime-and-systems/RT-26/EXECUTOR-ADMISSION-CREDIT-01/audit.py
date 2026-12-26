"""Conserve the five-byte reference independently of the ordinary executor outcomes."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ARCHIVE = HERE.parent / "EXECUTOR-SHARED-READ-BUDGET-01"
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())


def get(path):
    """Read an archived JSON observation."""
    return json.loads(path.read_bytes())


def old_reference():
    """Recompute retained and committed credit from declared events and byte lengths."""
    fixture = PROTOCOL["workload"]
    limit = fixture["shared_limit_reference_bytes"]
    want = fixture["a_request_bytes"]
    competing = fixture["b_request_bytes"]
    delivered = len(fixture["a_pipe_payload"].encode("ascii"))
    assert limit - want < competing <= limit - delivered
    events = (
        ("reserve_a", want, 0, 0), ("refuse_b", 0, 0, 0),
        ("acknowledge_cancel", 0, 0, 0), ("refuse_b_after_ack", 0, 0, 0),
        ("read_result", 0, 0, 1), ("refuse_wrong_result", 0, 0, 0),
        ("settle_a", -want, delivered, 0), ("refuse_duplicate", 0, 0, 0),
        ("reserve_b_after_settlement", competing, 0, 0),
    )
    held = spent = reads = 0
    rows = []
    for name, delta_held, delta_spent, delta_reads in events:
        held += delta_held
        spent += delta_spent
        reads += delta_reads
        available = limit - held - spent
        assert min(held, spent, available) >= 0
        rows.append([name, held, spent, available, reads])
    return rows


def provider(fresh):
    """Check the independent provider replay without transferring its authority to the executor."""
    expected = old_reference()
    earlier = [get(ARCHIVE / f"raw-{seed}.json") for seed in (37, 91)]
    for trial in (*earlier, fresh):
        assert trial["observations"] == expected
        assert trial["prepared_server_source"] == PROTOCOL["prepared_source"]
        assert trial["tool_sha256"] == earlier[0]["tool_sha256"]
        assert trial["verification_status"] == "ASSUMPTIONS_RECORDED" and trial["reimport"] == "unchecked"
        assert trial["budget_attachment_refusal"] == {
            "code": "ValidationFailed", "message": "task_run_movable_scope_i64: wrong thread argument count"}
        assert trial["provider_source_sha256"] == earlier[0]["provider_source_sha256"]
        assert trial["provider_archive_sha256"] == earlier[0]["provider_archive_sha256"]
    return {"archive_runs": 2, "fresh_provider_runs": 1, "reference_rows": expected,
            "held_at_ack_bytes": 3, "available_at_ack_bytes": 2, "settled_a_bytes": 2,
            "available_after_settlement_bytes": 3}


def expected_trace(mode):
    """Independently derive state transitions for the public executor control matrix."""
    closed = mode == "closed-after-ack"
    pre = mode == "open-before-ack"
    a_gate = a_reads = b_reads = 0
    output = []

    def observe(label, value):
        output.append([label, value, a_gate, a_reads, b_reads])

    observe("fixture_limit_reference", 5)
    observe("a_migrated_holding_reference", 3)
    a_gate = 1
    if not pre:
        observe("cancel_acknowledged", 1)
    if closed:
        observe("admission_closed", 1)
    observe("b_admitted", int(not closed))
    if not closed:
        observe("b_polled_on_source", 3)
        b_reads += 1
        observe("b_read", 3)
        observe("b_taken", 3)
    if pre:
        observe("cancel_acknowledged", 1)
    observe("release_a", 1)
    a_gate = 2
    observe("a_observed_cancel", 1)
    a_reads += 1
    observe("a_read", 2)
    observe("a_taken", 2)
    observe("a_duplicate_refused", 1)
    return output


def validate_native(record, fresh):
    """Check the maintained path identity and exact observed outcomes."""
    assert record["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert record["tools"] == fresh["tool_sha256"]
    assert record["tools"]["server"] == PROTOCOL["server_sha256"]
    for name, value in record["fixture_sha256"].items():
        assert sha256((HERE / name).read_bytes()).hexdigest() == value
    assert record["source_scope"]["builtin_parameters"] == ["scope", "task"]
    assert record["identity"]["byte_argument_refusal"] == {
        "code": "ValidationFailed", "message": "task_submit_movable_child_i64: wrong thread argument count"}
    assert record["identity"]["verify_status"] == "ASSUMPTIONS_RECORDED" and record["reimport_status"] == "unchecked"
    assert record["native"]["target"] == {"snapshot_id": record["snapshot"], "target": "linux-x86_64", "optimize": True}
    modes = ("open-before-ack", "open-after-ack", "closed-after-ack")
    cases = record["native"]["cases"]
    assert set(cases) == set(modes)
    for mode in modes:
        assert cases[mode]["exit"] == 0 and cases[mode]["rows"] == expected_trace(mode)
    return {mode: {"a_returned_bytes": 2, "a_duplicate_refused": True,
                   "b_admitted": mode != "closed-after-ack",
                   "b_read_calls": int(mode != "closed-after-ack"),
                   "b_returned_bytes": 0 if mode == "closed-after-ack" else 3}
            for mode in modes}


def refuse(record, fresh):
    """Reject an early refund, reading A early, and polling a refused sibling."""
    bad_archive = deepcopy(fresh)
    bad_archive["observations"][2][1:4] = [0, 0, 5]
    bad_order, bad_closed = deepcopy(record), deepcopy(record)
    bad_order["native"]["cases"]["open-after-ack"]["rows"][4][3] = 1
    bad_closed["native"]["cases"]["closed-after-ack"]["rows"][4][4] = 1
    changes = (("early-refund", lambda: provider(bad_archive)),
               ("a-read-before-release", lambda: validate_native(bad_order, fresh)),
               ("closed-child-read", lambda: validate_native(bad_closed, fresh)))
    refused = []
    for name, test in changes:
        try:
            test()
        except AssertionError:
            refused.append(name)
        else:
            raise AssertionError(f"accepted {name}")
    return refused


def comparison(record):
    """Compare raw rows and input provenance while retaining per-execution snapshot identities."""
    return {"tools": record["tools"], "source_scope": record["source_scope"],
            "cases": record["native"]["cases"], "fixture": record["fixture_sha256"],
            "archive_sha256": record["identity"]["archive_sha256"],
            "refusal": record["identity"]["byte_argument_refusal"],
            "templates": {name: row["template_sha256"] for name, row in record["identity"]["body_identities"].items()}}


def main():
    """Verify old and new inputs, both fresh native runs and the scope of each conclusion."""
    args = argparse.ArgumentParser(description=__doc__)
    for key in ("provider-replay", "native-37", "native-91"):
        args.add_argument(f"--{key}", type=Path, default=HERE / f"{key}.json")
    paths = args.parse_args()
    main_record, replay, archived = (get(path) for path in (paths.native_37, paths.native_91, paths.provider_replay))
    historical = provider(archived)
    result = validate_native(main_record, archived)
    assert result == validate_native(replay, archived)
    assert comparison(main_record) == comparison(replay)
    print(json.dumps({"provider": historical, "ordinary_executor": result, "native_artifacts_checked": 2,
                      "offline_refusals": refuse(main_record, archived)}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
