"""Independently rebuild the two-thread list oracle from archived PC99 bytes."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
from struct import iter_unpack, unpack, unpack_from

HERE = Path(__file__).resolve().parent
SITES = ("before-dequeue", "before-append", "before-schedule", "switch-to-thread", "after-schedule")
MARKER = 0x4348494C44593139
KERNELS = {
    "fastpath-disabled": "c487b888316ae4893ec47b48a4c670feaf0bac6d73979bfd7f8fd1dd99b15934",
    "upstream-default": "6d2a49d08faf930059da6c94cb59cd298912bcb70dd5934933564bea21e51ce7",
    "capacity128": "24d7ca55a3c4aa04326ba58716d2774cebb9ed2c1e7daf53c31212f1b03d673f",
}


def word(data):
    """Decode one little-endian seL4 word."""
    return int.from_bytes(bytes.fromhex(data), "little")


def registers(run):
    """Recover each actual observed stop rather than trusting declared labels."""
    groups = []
    for line in run["lines"]:
        stop = re.fullmatch(r"\(0\) Breakpoint (\d+), (0x[0-9a-f]+) in .+", line)
        if stop:
            groups.append({"id": int(stop[1]), "pc": int(stop[2], 16)})
        else:
            reg = re.match(r"^(rdi|rip|r15|cs):\s*(?:0x)?([0-9a-f_]+)", line)
            assert reg and groups and reg[1] not in groups[-1], line
            groups[-1][reg[1]] = int(reg[2].replace("_", ""), 16)
    assert len(groups) == len(run["labels"])
    bound = run["user_symbols"] | run["sites"]
    actual = {}
    for label, group in zip(run["labels"], groups, strict=True):
        assert bound[label] == group["pc"] == group["rip"]
        assert group["cs"] & 3 == (0 if label in SITES else 3)
        actual[label] = group
    return actual


def bootinfo(run, capacity):
    """Classify exact guest BootInfo descriptors without using probe counts as an oracle."""
    raw = run["raw"]
    page = bytes.fromhex(raw["bootinfo"])
    empty, untyped, start, stride, bits_at, dev_at, tcb, configured = unpack(
        "<8Q", bytes.fromhex(run["bootinfo_layout"]))
    assert (empty, untyped, start, stride, bits_at, dev_at, tcb) == (40, 152, 168, 16, 8, 9, 11)
    assert configured == capacity
    assert len(page) == 4096 and start + stride * capacity <= len(page)
    first, end = unpack_from("<2Q", page, untyped)
    free, free_end = unpack_from("<2Q", page, empty)
    assert 0 < first <= end <= free < free_end and end - first <= capacity
    ordinary, eligible = [], []
    for i, slot in enumerate(range(first, end)):
        bits, device = page[start + stride * i + bits_at], page[start + stride * i + dev_at]
        assert bits < 64 and device in (0, 1)
        if device == 0:
            ordinary.append(slot)
            if bits >= tcb:
                eligible.append(slot)
    assert len(ordinary) == word(raw["ram_untypeds"])
    assert len(eligible) == word(raw["tcb_sized_ram_untypeds"])
    assert word(raw["probe_assertion_line"]) == 0
    outcomes = list(unpack("<5Q", bytes.fromhex(raw["probe_status"])))
    stage, child_cap = (word(raw[name]) for name in ("probe_stage", "child_cap"))
    if eligible:
        assert stage == 5 and outcomes == [0] * 5 and child_cap == free
    else:
        assert (stage, child_cap) == (0, 0)
    return {"descriptor_count": end - first, "ordinary_ram": len(ordinary), "fits_tcb": len(eligible),
            "calls_completed": stage, "first_eligible_slot": eligible[0] if eligible else None,
            "child_cap": child_cap}


def queue_bank(run, phase):
    """Decode the entire selected domain using the independent bitmap bank layout."""
    raw = run["raw"]
    assert run["addresses"]["ksReadyQueues"][1] == 16 * 4096
    assert run["addresses"]["ksReadyQueuesL1Bitmap"][1] == 16 * 8
    assert run["addresses"]["ksReadyQueuesL2Bitmap"][1] == 16 * 32
    table = bytes.fromhex(raw[f"{phase}-ksReadyQueues"])
    assert len(table) == 4096
    occupied = {i: (head, tail) for i, (head, tail) in enumerate(iter_unpack("<QQ", table)) if head or tail}
    l2 = unpack("<4Q", bytes.fromhex(raw[f"{phase}-ksReadyQueuesL2Bitmap"]))
    active = {i for i in range(256) if l2[3 - i // 64] & (1 << (i % 64))}
    expected_l1 = sum(1 << i for i, bits in enumerate(reversed(l2)) if bits)
    assert set(occupied) == active and all(head and tail for head, tail in occupied.values())
    assert word(raw[f"{phase}-ksReadyQueuesL1Bitmap"]) == expected_l1
    assert word(raw[f"{phase}-ksCurDomain"]) == 0
    return occupied, word(raw[f"{phase}-ksCurThread"]), word(raw[f"{phase}-ksSchedulerAction"])


def tcb_record(run, phase):
    """Decode the linked TCB fields from a separately captured RDI-addressed window."""
    raw = bytes.fromhex(run["raw"][f"{phase}-tcb"])
    assert len(raw) == 0x88
    state, queued, domain, priority, next_tcb, prev_tcb = (
        unpack_from("<Q", raw, offset)[0] for offset in (0, 8, 0x48, 0x58, 0x78, 0x80))
    return state & 15, queued & 1, domain, priority, next_tcb, prev_tcb


def scheduling(run):
    """Match actual order against list operations on two distinct identities."""
    expected_labels = ["_start", "root_yield", *SITES, "child_entry", "child_yield", "root_return"]
    assert run["labels"] == expected_labels
    regs = registers(run)
    assert [value["id"] for value in regs.values()] == list(range(1, 11))
    root = regs["before-dequeue"]["rdi"]
    child = regs["switch-to-thread"]["rdi"]
    assert root and child and root != child
    assert regs["child_yield"]["r15"] == MARKER
    actual = [queue_bank(run, site) for site in SITES]
    expected = [([child], root, 0), ([child], root, 0), ([child, root], root, 1),
                ([child, root], root, 1), ([root], child, 0)]
    for (banks, current, action), (ordered, expect_current, expect_action) in zip(actual, expected, strict=True):
        assert banks == {255: (ordered[0], ordered[-1])}
        assert current == expect_current and action == expect_action
    assert tcb_record(run, "before-dequeue") == (1, 0, 0, 255, 0, 0)
    assert tcb_record(run, "switch-to-thread") == (2, 1, 0, 255, root, 0)
    return {"root_tcb": hex(root), "child_tcb": hex(child), "checked_headers": len(SITES) * 256}


def negative_controls(run):
    """Reject a reversed list, incorrect running thread and a stale priority bit."""
    trial = deepcopy(run)
    raw = trial["raw"]
    key = "before-schedule-ksReadyQueues"
    site = 255 * 16 * 2
    queues = raw[key]
    currents = "after-schedule-ksCurThread"
    bitmap = "switch-to-thread-ksReadyQueuesL2Bitmap"
    for field, changed in ((key, queues[:site] + queues[site + 16:site + 32] + queues[site:site + 16]),
                           (currents, raw["before-schedule-ksCurThread"]), (bitmap, "00" * 32)):
        previous = raw[field]
        raw[field] = changed
        try:
            scheduling(trial)
        except AssertionError:
            pass
        else:
            raise AssertionError(f"accepted inconsistent {field}")
        finally:
            raw[field] = previous
    return 3


def stable(record):
    """Exclude only the serialized ISO's packaging timestamp from replay comparison."""
    result = deepcopy(record)
    for run in result["runs"].values():
        del run["sha256"]["iso"]
    return result


def audit(record):
    """Verify the two original refusals, the independent control, and repeatability."""
    runs = record["runs"]
    assert set(runs) == {"upstream-default", "fastpath-disabled", "capacity128-yield",
                         "capacity128-no-op", "capacity128-repeat"}
    assert record["source_files"] == 1010
    low, high = (record["configs"][key] for key in ("50", "128"))
    assert low["FASTPATH"] is high["FASTPATH"] is False and len(low) == len(high) == 180
    assert low["MAX_NUM_BOOTINFO_UNTYPED_CAPS"] == "50"
    assert high == low | {"MAX_NUM_BOOTINFO_UNTYPED_CAPS": "128"}
    reports = {}
    for name, run in runs.items():
        original = name in ("upstream-default", "fastpath-disabled")
        assert run["sha256"]["kernel"] == KERNELS[name if original else "capacity128"]
        reports[name] = info = bootinfo(run, 50 if original else 128)
        regs = registers(run)
        if original:
            assert list(regs) == ["_start", "setup_failed"]
            assert (info["descriptor_count"], info["ordinary_ram"], info["fits_tcb"]) == (50, 0, 0)
        else:
            assert (info["descriptor_count"], info["ordinary_ram"], info["fits_tcb"]) == (98, 32, 32)
    positive, repeat, noop = (runs[key] for key in ("capacity128-yield", "capacity128-repeat", "capacity128-no-op"))
    assert positive["sha256"]["kernel"] == repeat["sha256"]["kernel"] == noop["sha256"]["kernel"]
    assert positive["sha256"]["image"] != noop["sha256"]["image"]
    assert positive["sha256"]["module"] != noop["sha256"]["module"]
    regs = registers(noop)
    assert [(name, value["id"]) for name, value in regs.items()] == [
        ("_start", 1), ("root_yield", 2), ("root_return", 8)]
    assert noop["sites"] == positive["sites"]
    assert noop["raw"]["bootinfo"] == positive["raw"]["bootinfo"]
    assert not any(key.startswith(SITES) for key in noop["raw"])
    assert stable({"runs": {"same": positive}}) == stable({"runs": {"same": repeat}})
    fifo = scheduling(positive)
    return {"bootinfo": reports, "fifo": fifo, "rejected_mutations": negative_controls(positive)}


def main():
    """Audit the archived or replayed evidence and optionally compare exact stable fields."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path, nargs="?", default=HERE / "raw-observation.json")
    parser.add_argument("--compare", type=Path)
    args = parser.parse_args()
    contents = args.path.read_bytes()
    record = json.loads(contents)
    summary = audit(record)
    if args.compare:
        assert stable(record) == stable(json.loads(args.compare.read_bytes()))
    print(json.dumps(summary | {"raw_sha256": sha256(contents).hexdigest()}, indent=2))


if __name__ == "__main__":
    main()
