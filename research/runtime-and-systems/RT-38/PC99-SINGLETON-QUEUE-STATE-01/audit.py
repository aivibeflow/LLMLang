"""Independently derive queue occupancy and ready words from exact archived memory."""

from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ORDER = ("before-dequeue", "before-append", "before-schedule", "switch-to-thread", "after-schedule")


def number(data):
    """Read one little-endian unsigned kernel word."""
    return int.from_bytes(data, "little")


def audit_checkpoint(observed, expected, root_tcb, phase, addresses):
    """Rebuild one domain of 256 queues and independently encode its ready bitmap."""
    entries = observed["memory"]
    assert {name: row["address"] for name, row in entries.items()} == addresses
    raw = {name: bytes.fromhex(row["hex"]) for name, row in entries.items()}
    bank = raw["queues"]
    assert len(bank) == 4096
    members = {}
    for index in range(256):
        queue = bank[16 * index:16 * (index + 1)]
        if any(queue):
            members[index] = [number(queue[:8]), number(queue[8:])]
    proper = {255: [root_tcb, root_tcb]} if phase in (2, 3) else {}
    assert members == proper
    words_by_priority = [sum(1 << (priority % 64) for priority in members if priority // 64 == group)
                         for group in range(4)]
    expected_l1 = sum(1 << group for group, hits in enumerate(words_by_priority) if hits)
    expected_l2 = b"".join(word.to_bytes(8, "little") for word in reversed(words_by_priority))
    assert raw["bitmap_l1"] == expected_l1.to_bytes(8, "little")
    assert raw["bitmap_l2"] == expected_l2
    assert number(raw["current"]) == root_tcb and number(raw["idle"]) not in (0, root_tcb)
    assert number(raw["priority"]) == 255 and not any(raw["domain"]) and not any(raw["domain_now"])
    assert raw["state_tag"][0] % 16 == 1
    assert raw["queued_word"][0] % 2 == bool(proper)
    assert raw["action"][0] == int(phase in (2, 3)) and not any(raw["action"][1:])
    assert expected["occupied"] == {str(key): value for key, value in members.items()}
    if proper:
        assert not any(raw["scheduler_next"] + raw["scheduler_previous"])
    return {"queues_checked": 256, "head_count": len(members), "l1": expected_l1,
            "l2": [number(expected_l2[index:index + 8]) for index in range(0, 32, 8)],
            "queued": int(bool(proper)), "scheduler_action": raw["action"][0]}


def main():
    """Join the independently reconstructed bank to its bound linked symbols."""
    summary = json.loads((HERE / "evidence.json").read_text())
    assert sha256((HERE / "check.py").read_bytes()).hexdigest() == summary["checker_sha256"]
    assert sha256((HERE / "protocol.json").read_bytes()).hexdigest() == summary["protocol_sha256"]
    raw = json.loads((HERE / "raw-observation.json").read_text())
    results = {}
    for profile, record in summary["profiles"].items():
        addr = record["linked"]["symbols"]
        root = record["tcbrdi"]
        offsets = record["linked"]["field_offsets"]
        names = {"current": "ksCurThread", "idle": "ksIdleThread", "domain_now": "ksCurDomain",
                 "action": "ksSchedulerAction", "bitmap_l1": "ksReadyQueuesL1Bitmap",
                 "bitmap_l2": "ksReadyQueuesL2Bitmap", "queues": "ksReadyQueues"}
        locations = {item: addr[key][0] for item, key in names.items()}
        locations.update({item: root + value for item, value in offsets.items()})
        assert len(record["offline_refusals"]) == 4
        results[profile] = {label: audit_checkpoint(raw[profile][label], record["decoded"][label],
                                                    root, phase, locations)
                            for phase, label in enumerate(ORDER)}
    assert len(results) == 2 and len({json.dumps(row, sort_keys=True) for row in results.values()}) == 1
    print(json.dumps(results, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
