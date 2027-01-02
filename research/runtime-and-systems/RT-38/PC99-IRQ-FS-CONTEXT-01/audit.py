"""Independently interpret the observed FS save, restore, and safe user read."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
STOPS = ("user-write", "user-after-write", "timer", "kernel-read", "store", "store-retired",
         "restore", "restore-retired", "iret", "iret-retired", "marker")
EXPECTED = {
    "upstream-default": "6d2a49d08faf930059da6c94cb59cd298912bcb70dd5934933564bea21e51ce7",
    "fastpath-disabled": "c487b888316ae4893ec47b48a4c670feaf0bac6d73979bfd7f8fd1dd99b15934",
}
MARKER = 0x4653434F4E544558


def parse(run):
    """Recover raw registers and machine instructions at the actual stops."""
    trace = "\n".join(run["trace"])
    first, *blocks = trace.split("Next at t=<tick>\n")
    assert first.startswith("(0) Breakpoint 1, ") and len(blocks) == len(STOPS)
    values = []
    for block in blocks:
        state = {}
        for register in ("rax", "rdx", "rip", "r12", "r13", "r15", "cr4"):
            value, = re.findall(rf"(?im)^{register}\s*[:=]\s*(?:0x)?([0-9a-f_]+)\b", block)
            state[register] = int(value.replace("_", ""), 16)
        selector, = re.findall(r"(?m)^cs:0x([0-9a-f]+),", block)
        state["cs"] = int(selector, 16)
        (listed_addr, machine_bytes), = re.findall(
            r"(?m)^\(0\) \[0x[0-9a-f]+\] [0-9a-f]+:([0-9a-f]+) .*; ([0-9a-f]+)$", block)
        assert state["rip"] == int(listed_addr, 16)
        state["opcode"] = machine_bytes
        values.append(state)
    sites = run["linked"]
    user = run["user"]
    actual = [(int(n), int(at, 16)) for n, at in
              re.findall(r"(?m)^\(0\) Breakpoint (\d+), 0x([0-9a-f]+) in", trace)]
    assert actual == list(enumerate((user["fixture_write"], sites["timer"], sites["rdfsbase"],
                                     sites["wrfsbase"], sites["iret"], user["probe_marker"]), start=1))
    return dict(zip(STOPS, values, strict=True))


def decode_slots(run):
    """Verify each captured TCB slot was read as one complete machine word."""
    raw = {phase: bytes.fromhex(data) for phase, data in run["memory"].items()}
    assert set(raw) == {"old-slot", "saved-slot", "restore-slot"}
    assert all(len(data) == 8 for data in raw.values())
    return {phase: int.from_bytes(data, "little") for phase, data in raw.items()}


def sound(states, memory, linked, user, mode):
    """Check the actual saved value and return path from exact independent evidence."""
    states = tuple(states[key] for key in STOPS)
    (initial, after_write, timer, read_fs, store, after_store, restore,
     after_restore, iret, returned, marker) = states
    assert [entry["cs"] & 3 for entry in states] == [3, 3, 0, 0, 0, 0, 0, 0, 0, 3, 3]
    assert all(entry["cr4"] & (1 << 16) for entry in states)
    before_opcode = "f3490faed4" if mode == "write" else "0f1f440000"
    assert initial["opcode"] == before_opcode
    tls = user["tls_value"]
    assert tls % 8 == 0 and 0 < tls < 0x800000000000
    assert initial["r12"] == after_write["r12"] == marker["r12"] == tls
    assert after_write["rip"] == initial["rip"] + 5 == user["fixture_after_write"]
    assert timer["rip"] == linked["timer"]
    assert read_fs["rip"] == linked["rdfsbase"] and read_fs["opcode"] == "f3480faec2"
    assert store["rip"] == linked["store"] == read_fs["rip"] + 5
    write_op, load_op = (bytes.fromhex(linked[key]) for key in ("store_bytes", "load_bytes"))
    assert len(write_op) == len(load_op) == 7
    assert write_op[:3] == bytes.fromhex("488990") and load_op[:3] == bytes.fromhex("488b90")
    assert write_op[3:] == load_op[3:]
    displacement = int.from_bytes(write_op[3:], "little", signed=True)
    assert displacement == linked["slot_offset"] == 0x2F0
    assert store["opcode"] == write_op.hex() and after_store["rip"] == store["rip"] + 7
    tcb = read_fs["rax"]
    assert tcb >= 0xFFFF800000000000 and tcb == store["rax"] == after_store["rax"] == restore["rax"]
    wanted = tls if mode == "write" else 0
    assert store["rdx"] == after_store["rdx"] == memory["saved-slot"] == wanted
    assert memory["old-slot"] == 0 and memory["restore-slot"] == wanted
    assert restore["rdx"] == wanted and restore["rip"] == linked["wrfsbase"]
    assert restore["opcode"] == "f3480faed2" and after_restore["rip"] == restore["rip"] + 5
    assert iret["rip"] == linked["iret"] and iret["opcode"] == "48cf"
    assert user["fixture_read"] <= returned["rip"] < user["probe_marker"] + 4
    assert marker["rip"] == user["probe_marker"] and marker["r13"] == wanted
    reader = bytes.fromhex(user["reader_bytes"])
    assert reader[:11] == bytes.fromhex("f3490faec54531ff4d39e5")
    assert reader[11:12] == b"\x75" and 13 + reader[12] == len(reader)
    assert user["fixture_read"] + len(reader) == user["probe_marker"]
    assert reader[13:] == bytes.fromhex("644c8b3c2500000000")
    source = int.from_bytes(bytes.fromhex(user["marker_bytes"]), "little")
    assert source == MARKER
    assert marker["r15"] == (source if wanted else 0)
    return {"tcb": hex(tcb), "slot_displacement": hex(displacement), "old_tcb_fs": "0x0",
            "saved_tcb_fs": hex(wanted), "restored_user_fs": hex(marker["r13"]), "user_marker": hex(marker["r15"]),
            "user_rip_after_iret": hex(returned["rip"])}


def refused(states, slots, linked, user):
    """Reject four scoped attribution and correspondence mutations in copies."""
    results = []
    for label in ("wrong-slot", "wrong-save", "wrong-restore", "wrong-user-marker"):
        state, memory, facts = deepcopy(states), slots.copy(), linked.copy()
        if label == "wrong-slot":
            facts["slot_offset"] += 8
        elif label == "wrong-save":
            memory["saved-slot"] ^= 1
        elif label == "wrong-restore":
            state["restore"]["rdx"] ^= 1
        else:
            state["marker"]["r15"] ^= 1
        try:
            sound(state, memory, facts, user, "write")
        except AssertionError:
            results.append(label)
        else:
            raise AssertionError(f"accepted {label}")
    return results


def audit(record):
    """Check the same two exact images under both ordinary probe variants."""
    assert record["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert record["vector"] == 157
    assert set(record["runs"]) == {f"{name}/{mode}" for name in EXPECTED for mode in ("write", "no-op")}
    result = {}
    for key, run in record["runs"].items():
        image, mode = key.split("/")
        values = run["user"]
        assert run["media"]["kernel"] == EXPECTED[image]
        states, memory = parse(run), decode_slots(run)
        outcome = sound(states, memory, run["linked"], values, mode)
        if mode == "write":
            outcome["refusals"] = refused(states, memory, run["linked"], values)
        result[key] = outcome
    return result


def stable(record):
    """Compare the raw execution and payload identities without ISO packing timestamps."""
    projected = deepcopy(record)
    for run in projected["runs"].values():
        del run["media"]["iso"]
    return projected


def main():
    """Verify stored or replayed checks and compare substantive repeated observations."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("evidence", type=Path, nargs="?", default=HERE / "raw-observation.json")
    p.add_argument("--compare", type=Path)
    args = p.parse_args()
    record = json.loads(args.evidence.read_bytes())
    result = audit(record)
    if args.compare:
        assert stable(record) == stable(json.loads(args.compare.read_bytes()))
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
