"""Decode raw Bochs descriptor bytes and match an independent architectural stack rule."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
from struct import pack, unpack, unpack_from

HERE = Path(__file__).resolve().parent
KERNELS = {
    "upstream-default": "6d2a49d08faf930059da6c94cb59cd298912bcb70dd5934933564bea21e51ce7",
    "fastpath-disabled": "c487b888316ae4893ec47b48a4c670feaf0bac6d73979bfd7f8fd1dd99b15934",
}
FIELDS = ("pre-ltr", "post-ltr", "user", "step-control", "timer")


def registers(section):
    """Read monitor registers independently of the command producer."""
    table = {}
    for name in ("rdi", "rip", "r15", "rsp", "eflags", "cs", "ss", "cr3"):
        value, = re.findall(rf"(?im)^{name}\s*[:=]\s*(?:0x)?([0-9a-f_]+)\b", section)
        table[name] = int(value.replace("_", ""), 16)
    for name in ("gdtr", "idtr"):
        (base, limit), = re.findall(rf"(?m)^{name}:base=0x([0-9a-f]+), limit=0x([0-9a-f]+)$", section)
        table[name] = (int(base, 16), int(limit, 16))
    cache, = re.findall(r"(?m)^tr:0x([0-9a-f]+), dh=0x([0-9a-f]+), dl=0x([0-9a-f]+), valid=([01])$", section)
    table["tr"] = tuple(int(value, 16) for value in cache)
    return table


def memory(section):
    """Map each captured little-endian dword to its explicitly printed address."""
    records = {}
    for address, line in re.findall(
        r"(?m)^(0x[0-9a-f]+) <bogus\+\s+\d+>:\s*((?:0x[0-9a-f]{8}[ \t]*)+)$", section
    ):
        for i, cell in enumerate(line.split()):
            at = int(address, 16) + 4 * i
            assert at not in records
            records[at] = int(cell, 16)
    return records


def parse(run):
    """Recover actual execution checkpoints, registers and unconflated memory reads."""
    trace = "\n".join(run["trace"])
    preface, *sections = trace.split("Next at t=<tick>\n")
    assert len(sections) == len(FIELDS)
    assert preface.startswith("(0) Breakpoint 1, ")
    breakpoints = [(int(number), int(at, 16)) for number, at in
                   re.findall(r"(?m)^\(0\) Breakpoint (\d+), 0x([0-9a-f]+) in", trace)]
    linked = run["linked"]
    assert breakpoints == [(1, linked["ltr"]), (2, 0x40000A), (3, linked["timer_stub"] + 2)]
    return {label: {"registers": registers(section), "memory": memory(section)}
            for label, section in zip(FIELDS, sections, strict=True)}


def region(sample, address, size):
    """Require a contiguous architectural byte window at the requested address."""
    assert size % 4 == 0
    return b"".join(pack("<I", sample["memory"][i]) for i in range(address, address + size, 4))


def descriptor(data):
    """Decode the x86-64 16-byte system descriptor as specified by the ISA format."""
    lo, hi = unpack("<QQ", data)
    access = (lo >> 40) & 0xFF
    base = ((lo >> 16) & 0xFFFFFF) | (((lo >> 56) & 0xFF) << 24) | ((hi & 0xFFFFFFFF) << 32)
    limit = (lo & 0xFFFF) | (((lo >> 48) & 15) << 16)
    assert hi >> 32 == 0
    return {"base": base, "limit": limit, "present": access >> 7, "dpl": (access >> 5) & 3,
            "descriptor_class": (access >> 4) & 1, "type": access & 15, "granularity": (lo >> 55) & 1}


def architectural_match(observed, loc, params):
    """Check LTR, cached TR and actual interrupt stack against the exact inputs."""
    before, after, user, control, interrupt = [observed[label] for label in FIELDS]
    regs = [record["registers"] for record in (before, after, user, control, interrupt)]
    b, a, u, c, irq = regs
    selector = params["tss_selector"]
    assert loc["ltr_bytes"] == "0f00df" and loc["after_ltr"] == loc["ltr"] + 3
    assert (b["rip"], a["rip"], u["rip"], c["rip"], irq["rip"]) == (
        loc["ltr"], loc["after_ltr"], 0x40000A, 0x40000A, loc["timer_stub"] + 2)
    assert [sample["cs"] & 3 for sample in regs] == [0, 0, 3, 3, 0]
    assert all(sample["gdtr"] == (loc["gdt"], 8 * params["gdt_entries"] - 1) for sample in regs)
    assert all(sample["idtr"] == (loc["idt"], 4095) for sample in regs)
    assert b["rdi"] & 0xFFFF == selector and selector & 7 == 0
    assert loc["gdt_tss"] == loc["gdt"] + selector and selector + 15 <= b["gdtr"][1]
    assert b["tr"][0] != selector
    original, loaded = (region(sample, loc["gdt_tss"], 16) for sample in (before, after))
    assert int.from_bytes(original, "little") ^ int.from_bytes(loaded, "little") == 1 << 41
    avail, busy = descriptor(original), descriptor(loaded)
    assert (avail["type"], busy["type"]) == (9, 11)
    assert (busy["base"], busy["present"], busy["dpl"], busy["descriptor_class"]) == (loc["tss"], 1, 0, 0)
    low, high = unpack_from("<II", loaded)
    assert all(sample["tr"] == (selector, high, low, 1) for sample in (a, u, c, irq))

    tss, tss_after = (region(sample, busy["base"], 104) for sample in (before, after))
    assert tss == tss_after
    stack_top = unpack_from("<Q", tss_after, 36)[0]
    expected_top = loc["irq_stack"] + 8 * params["irq_stack_top_words"]
    assert expected_top == stack_top
    # IST1 and I/O map offset are the two nonzero fields in the stock TSS header.
    expected_header = bytearray(104)
    expected_header[36:44] = pack("<Q", expected_top)
    expected_header[102:104] = pack("<H", len(expected_header))
    assert tss == expected_header

    assert loc["timer_gate"] == loc["idt"] + 16 * params["vector"]
    lo, gate_cs, ist, access, mid, hi, reserved = unpack("<HHBBHII", region(user, loc["timer_gate"], 16))
    assert (ist, access, reserved) == (1, 0x8E, 0)
    assert (hi << 32) | (mid << 16) | lo == loc["timer_stub"]
    assert irq["cs"] == gate_cs and irq["cr3"] == c["cr3"]
    assert c["r15"] == u["r15"] == 0x4C4C4D4C50433939
    assert u["eflags"] == c["eflags"] and c["eflags"] & 0x200
    assert irq["eflags"] == c["eflags"] & ~0x200
    # Long-mode stack alignment precedes five hardware pushes, then the linked stub pushes zero.
    position = (stack_top & ~15) - 6 * 8
    assert irq["rsp"] == position and loc["irq_stack"] <= position
    assert position + 48 <= loc["irq_stack"] + loc["irq_stack_bytes"]
    dummy, ip, cs, flags, sp, ss = unpack("<6Q", region(interrupt, irq["rsp"], 48))
    assert dummy == 0 and ip in (0x40000A, 0x40000C)
    assert (cs, flags, sp, ss) == (c["cs"], c["eflags"], c["rsp"], c["ss"])
    return {"selector": hex(selector), "available_type": avail["type"], "busy_type": busy["type"],
            "tss_address": hex(busy["base"]), "ist1_top": hex(stack_top),
            "irq_stack_address": hex(loc["irq_stack"]), "observed_rsp": hex(irq["rsp"]),
            "frame_bytes": 48, "saved_user_ip": hex(ip), "saved_user_cs": hex(cs),
            "encoded_tss_limit": hex(busy["limit"]), "tss_granularity": busy["granularity"]}


def refuse(observed, loc, params):
    """Reject stale hardware claims with four offline mutations of concrete evidence."""
    def edits(trial):
        trial["post-ltr"]["memory"][loc["gdt_tss"] + 4] ^= 1 << 9

    def stack_pointer(trial):
        for label in ("pre-ltr", "post-ltr"):
            trial[label]["memory"][loc["tss"] + 36] += 8

    def gate(trial):
        trial["user"]["memory"][loc["timer_gate"] + 4] ^= 3

    def frame_position(trial):
        trial["timer"]["registers"]["rsp"] += 8

    refused = []
    for name, mutate in (("tss-remains-available", edits), ("wrong-ist1-pointer", stack_pointer),
                         ("wrong-gate-ist", gate), ("wrong-frame-position", frame_position)):
        trial = deepcopy(observed)
        mutate(trial)
        try:
            architectural_match(trial, loc, params)
        except AssertionError:
            refused.append(name)
        else:
            raise AssertionError(f"accepted {name}")
    return refused


def audit(receipt):
    """Recompute the bounded claim and all controls for both preregistered images."""
    assert receipt["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert receipt["control_steps"] == 32
    assert receipt["runs"].keys() == KERNELS.keys()
    params = receipt["expectation"]
    assert params == {"gdt_entries": 9, "irq_stack_top_words": 6, "tss_selector": 24, "vector": 157}
    results = {}
    for name, run in receipt["runs"].items():
        assert run["media"]["kernel_sha256"] == KERNELS[name]
        loc = run["linked"]
        samples = parse(run)
        results[name] = architectural_match(samples, loc, params) | {"refusals": refuse(samples, loc, params)}
    return results


def main():
    """Check a stored or replayed raw trace and optionally compare its exact bytes."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    p.add_argument("--compare", type=Path)
    args = p.parse_args()
    contents = args.raw.read_bytes()
    results = audit(json.loads(contents))
    if args.compare:
        assert contents == args.compare.read_bytes()
    print(json.dumps(results, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
