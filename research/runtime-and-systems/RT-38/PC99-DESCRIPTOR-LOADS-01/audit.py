"""Independently decode pseudo-descriptors and every installed IDT gate."""

import argparse
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import struct

HERE = Path(__file__).resolve().parent
KINDS = ("gdt", "idt", "ldt")
OPCODES = {"gdt": "0f0117", "idt": "0f011f", "ldt": "0f00d7"}


def field(pattern, block):
    """Read a numeric field from raw monitor text."""
    found = re.search(pattern, block, re.MULTILINE)
    assert found, pattern
    return int(found[1].replace("_", ""), 16)


def checkpoints(lines):
    """Decode the two endpoints for each instruction and one ordinary user probe."""
    raw = "\n".join(lines)
    hits = list(re.finditer(
        r"(?m)^\(0\) \[(0x[0-9a-f]+)\] ([0-9a-f]+):([0-9a-f]+) .*?; ([0-9a-f]+)$", raw))
    assert len(hits) == 7
    for i, hit in enumerate(hits):
        block = raw[hit.end():hits[i + 1].start() if i + 1 < len(hits) else None]
        row = {"physical": int(hit[1], 16), "virtual": int(hit[3], 16), "ring": int(hit[2], 16) & 3,
               "bytes": hit[4], "rdi": field(r"^rdi: ([0-9a-f_]+)$", block)}
        assert row["virtual"] == field(r"^rip: ([0-9a-f_]+)$", block)
        for kind in ("gdt", "idt"):
            found = re.search(rf"(?m)^{kind}r:base=0x([0-9a-f]+), limit=0x([0-9a-f]+)$", block)
            assert found
            row[kind] = (int(found[1], 16), int(found[2], 16))
        ldt = re.search(r"(?m)^ldtr:0x([0-9a-f]+), dh=0x[0-9a-f]+, dl=0x[0-9a-f]+, valid=([01])$", block)
        assert ldt
        row["ldt"] = (int(ldt[1], 16), int(ldt[2]))
        row["r15"] = field(r"^r15: ([0-9a-f_]+)$", block)
        yield row


def gates(data, symbols, source):
    """Independently join 16-byte installed interrupt gates to source and linked addresses."""
    assert source["vectors"] == len(symbols) == 256 and len(data) == 16 * len(symbols)
    levels = Counter()
    for vector, target in enumerate(symbols):
        low, selector, ist, attributes, middle, high, reserved = struct.unpack_from("<HHBBHII", data, 16 * vector)
        address = low | (middle << 16) | (high << 32)
        dpl = (attributes >> 5) & 3
        expected = 3 if vector > source["last_irq"] or vector == source["break_vector"] else 0
        assert address == target and selector == source["selector"] and ist == 1
        assert attributes == (0x8e | expected << 5) and reserved == 0
        assert dpl == expected
        levels[dpl] += 1
    return {str(level): count for level, count in sorted(levels.items())}


def transition(states, linked, dumps, idt_address, source):
    """Require exact issue and completion, immediate register effects and matched IDT contents."""
    effects = {}
    for i, name in enumerate(KINDS):
        before, after = states[2 * i:2 * i + 2]
        start, stop = linked["sites"][name]
        assert stop["virtual"] == start["virtual"] + 3
        for observed, expected in ((before, start), (after, stop)):
            assert observed["ring"] == 0 and all(observed[k] == expected[k] for k in ("physical", "virtual", "bytes"))
        assert before["bytes"] == OPCODES[name]
        assert all(before[other] == after[other] for other in KINDS if other != name)
        if name == "ldt":
            assert before["rdi"] & 0xffff == source["null"] == 0
            assert before["ldt"] == (0, 1) and after["ldt"] == (0, 0)
        else:
            packed = bytes.fromhex(dumps[f"{name}-operand"])
            assert len(packed) == 10
            limit, base = struct.unpack("<HQ", packed)
            assert base >> 48 == 0xffff and before["rdi"] == after["rdi"]
            assert after[name] == (base, limit) and before[name] != after[name]
            expected_limit = 8 * source["gdt_entries"] - 1 if name == "gdt" else 16 * source["vectors"] - 1
            assert limit == expected_limit
        effects[name] = {"before": before[name], "after": after[name], "rdi_at_issue": hex(before["rdi"]),
                         "successor": hex(after["virtual"])}
    assert states[0]["rdi"] == states[2]["rdi"]
    assert idt_address == states[3]["idt"][0]
    data = bytes.fromhex(dumps["installed-idt"])
    classes = gates(data, linked["idt_symbols"], source)
    user = states[-1]
    assert (user["virtual"], user["ring"], user["bytes"], user["r15"]) == (0x40000a, 3, "f390", 0x4c4c4d4c50433939)
    assert all(user[key] == states[-2][key] for key in KINDS)
    return {"effects": effects, "idt_sha256": sha256(data).hexdigest(), "idt_bytes": len(data),
            "gate_count": len(linked["idt_symbols"]), "gate_dpl_counts": classes, "user_marker": hex(user["r15"])}


def refusals(states, linked, dumps, idt, rules):
    """Reject alternate evidence states without inducing a guest fault."""
    rejected = []
    gate_offsets = {"wrong-handler": 0, "wrong-ist": 4, "wrong-present": 5,
                    "wrong-dpl": 5, "wrong-type": 5, "wrong-reserved": 12}
    for name in ("wrong-operand", "wrong-register", "non-null-ldt", *gate_offsets):
        copy, memory = deepcopy(states), dumps.copy()
        if name == "wrong-operand":
            memory["gdt-operand"] = "00" + memory["gdt-operand"][2:]
        elif name == "wrong-register":
            base, limit = copy[3]["idt"]
            copy[3]["idt"] = (base, limit ^ 1)
        elif name == "non-null-ldt":
            copy[5]["ldt"] = (8, 1)
        else:
            data = bytearray.fromhex(memory["installed-idt"])
            bit = {"wrong-present": 0x80, "wrong-dpl": 0x20}.get(name, 1)
            data[16 * 157 + gate_offsets[name]] ^= bit
            memory["installed-idt"] = data.hex()
        try:
            transition(copy, linked, memory, idt, rules)
        except AssertionError:
            rejected.append(name)
        else:
            raise AssertionError(f"accepted {name}")
    return rejected


def audit(record):
    """Compare exact history, capture-derived effects and stale/altered evidence."""
    assert record["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    original = json.loads((HERE.parent / "SEL4-X64-BOCHS-BOOT-01/evidence.json").read_bytes())
    rules = record["source_rules"]
    assert rules == {"gdt_entries": 9, "selector": 8, "null": 0, "last_irq": 157, "break_vector": 3, "vectors": 256}
    assert set(record["profiles"]) == {"upstream-default", "fastpath-disabled"}
    results = {}
    for name, run in record["profiles"].items():
        assert run["media"] == original["results"][name]["media"]
        states = list(checkpoints(run["trace"]))
        values = transition(states, run["linked"], run["dumps"], run["captured_idt_base"], rules)
        values["refusals"] = refusals(states, run["linked"], run["dumps"], run["captured_idt_base"], rules)
        results[name] = values
    return results


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    cli.add_argument("--compare", type=Path)
    cli.add_argument("--images", type=Path)
    args = cli.parse_args()
    current = json.loads(args.raw.read_bytes())
    if args.images:
        elf = runpy.run_path(str(HERE.parent / "PC99-M1-TRANSITION-CENSUS-01/elf.py"))
        inspect_linked = runpy.run_path(str(HERE / "check.py"))["linked"]
        for name, (path, data, _) in elf["profiles"](args.images).items():
            assert current["profiles"][name]["linked"] == inspect_linked(path, data, elf)
    result = audit(current)
    if args.compare:
        other = json.loads(args.compare.read_bytes())
        assert result == audit(other) and current == other
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
