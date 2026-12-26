"""Reconstruct per-task outcomes and socket-scoped TCP counters without executing the subject."""
import argparse
import json
from pathlib import Path


def inspect_case(raw, mode):
    """Check the exact transport, callbacks, quota and source-visible outcomes."""
    transmitted = b"ABCDEFG" if mode & 1 else b"AB"
    cancelled = bool(mode & 2)
    prefix = transmitted[:3]
    remainder = transmitted[len(prefix):]
    packed = int.from_bytes(bytes([len(prefix)]) + prefix, "little")
    assert raw["mode"] == mode and raw["payload"] == len(transmitted)
    assert raw["ack"] == int(cancelled)
    assert raw["reads"] == 1 and raw["copied"] == raw["dequeued"] == len(prefix)
    assert raw["worker_word"] == packed
    assert raw["delivered"] == raw["task_terminal"] == (-1 if cancelled else packed)
    assert raw["competition"] == [[3, 0, 0, 0], [3, 0, 0, 0]]
    assert raw["prior_credit"] == [3, 0]
    charged = 0 if cancelled else len(prefix)
    reserved = 3 if cancelled else 0
    assert raw["settlement"] == [-10, -11, -13 if cancelled else charged, -13 if cancelled else -12]
    assert raw["final_credit"] == [reserved, charged, 5 - reserved - charged]
    assert raw["peek_bytes"] == list(transmitted[:2])
    assert raw["observer_bytes"] == list(remainder)
    assert raw["observer_drain_calls"] == int(bool(remainder))

    event_order = [0, 1, 2, 3, 4, 5, 12, 3, 6, 7] + ([] if cancelled else [8]) + [9, 10, 11]
    assert [code for code, _ in raw["events"]] == event_order
    local = dict(raw["events"])[0]
    delegate = dict(raw["events"])[2]
    assert local > 0 and delegate > 0 and local != delegate
    for code, tid in raw["events"]:
        assert tid == (delegate if code in (2, 7) else local)
    sender, receiver, alias = raw["cookies"]
    assert sender > 0 and receiver > 0 and sender != receiver and receiver == alias
    assert 0 <= raw["cpu_ns"][0] < raw["cpu_ns"][1]

    expected = [(0, 0, 0), (2, 0, 0), (4, 0, 0),
                (12, len(transmitted), len(transmitted)), (13, len(transmitted), len(transmitted)),
                (7, len(transmitted), len(remainder)), (11, len(transmitted), len(remainder)),
                (14, len(transmitted), 0)]
    for observed, (stage, tcp_count, queue) in zip(raw["tcp"], expected, strict=True):
        worker = delegate if stage in (2, 7) else local
        assert observed == [stage, worker, queue, queue, tcp_count, tcp_count, tcp_count, 0]
    return {"mode": mode, "cancellation_acknowledged": cancelled, "scoped_tcp_payload_bytes": len(transmitted),
            "tcp_queue_after_worker": len(remainder), "peer_peek_copied_bytes": 2,
            "delegate_copied_and_dequeued_bytes": len(prefix), "delegate_logical_delivered_bytes": charged,
            "observer_drain_bytes": len(remainder), "provider_held_after_terminal": reserved,
            "provider_charged_after_terminal": charged, "provider_available_after_terminal": 5 - reserved - charged,
            "delegate_logical_cap_excess_observed": max(0, charged - 3), "sender_retransmitted_bytes": 0}


def reject_falsifiers(raw, mode):
    """Check that the independent assertions reject material dimension substitutions."""
    from copy import deepcopy
    for dimension in ("alias", "early_transport", "wrong_worker", "peek_dequeues", "wrong_terminal", "early_refund"):
        changed = deepcopy(raw)
        if dimension == "alias":
            changed["cookies"][-1] = changed["cookies"][0]
        elif dimension == "early_transport":
            changed["tcp"][2][4] += 1
        elif dimension == "wrong_worker":
            changed["tcp"][5][1] = changed["events"][0][1]
        elif dimension == "peek_dequeues":
            changed["tcp"][4][2] -= 1
        elif dimension == "wrong_terminal":
            changed["task_terminal"] = 0
        else:
            changed["competition"][1][0] = 0
        try:
            inspect_case(changed, mode)
        except AssertionError:
            continue
        raise AssertionError(dimension)


def compare(replays):
    profiles = []
    brackets = []
    for run in replays:
        assert run["build"]["verify_status"] == "ASSUMPTIONS_RECORDED"
        assert run["build"]["build_status"] == "unchecked"
        assert run["build"]["snapshot"] == run["build"]["reimport_snapshot"] == run["build"]["built_snapshot"]
        rows = []
        for mode, case in sorted(run["cases"].items()):
            raw = case["observed"]
            assert case["process_exit"] == 0
            result = inspect_case(raw, int(mode))
            assert result == case["independent"]
            reject_falsifiers(raw, int(mode))
            rows.append(result)
            brackets.append(raw["cpu_ns"][1] - raw["cpu_ns"][0])
        profiles.append(rows)
    assert all(row == profiles[0] for row in profiles)
    assert all(run["baseline"] == replays[0]["baseline"] and run["files"] == replays[0]["files"]
               for run in replays)
    return {"baseline": replays[0]["baseline"], "profiles": profiles[0],
            "runs": len(replays), "processes": sum(map(len, profiles)),
            "delegate_cpu_brackets": {"n": len(brackets), "min_ns": min(brackets), "max_ns": max(brackets)},
            "negative_assertion_checks": 6 * sum(map(len, profiles)),
            "provider_authority": "fixture_only", "tcp_scope": "one_private_loopback_connection"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipts", type=Path, nargs="+")
    args = parser.parse_args()
    replay = [json.loads(path.read_bytes()) for path in args.receipts]
    print(json.dumps(compare(replay), indent=2, sort_keys=True))
