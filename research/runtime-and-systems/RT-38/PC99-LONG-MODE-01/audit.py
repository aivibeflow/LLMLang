"""Independently decode the recorded bootstrap mode and 2-MiB mappings."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import struct

HERE = Path(__file__).resolve().parent
KERNELS = {
    "upstream-default": "6d2a49d08faf930059da6c94cb59cd298912bcb70dd5934933564bea21e51ce7",
    "fastpath-disabled": "c487b888316ae4893ec47b48a4c670feaf0bac6d73979bfd7f8fd1dd99b15934",
}
LABELS = ("pre-wrmsr", "post-wrmsr", "pre-pg", "post-pg", "pre-far", "post-far", "high", "retired")
PAGE_FRAME = 0x000F_FFFF_FFFF_F000


def parse_trace(run):
    """Decode the raw monitor output without consulting the builder's synthetic state."""
    trace = "\n".join(run["trace"])
    first, *parts = trace.split("Next at t=<tick>\n")
    assert first.startswith("(0) Breakpoint 1, ")
    assert len(parts) == len(LABELS)
    loc = run["linked"]
    stops = [(int(i), int(pc, 16)) for i, pc in
             re.findall(r"(?m)^\(0\) Breakpoint (\d+), 0x([0-9a-f]+) in", trace)]
    assert stops == list(enumerate((loc["wrmsr"], loc["set_pg"], loc["far"], loc["high"]), 1))
    parsed, readback = {}, {}
    for label, part in zip(LABELS, parts, strict=True):
        regs = {}
        for name in ("rax", "rcx", "rdx", "rip", "cr0", "cr3", "cr4", "efer"):
            value, = re.findall(rf"(?im)^{name}[:=]\s*(?:0x)?([0-9a-f_]+)\b", part)
            regs[name] = int(value.replace("_", ""), 16)
        (cs, desc), = re.findall(r"(?m)^cs:0x([0-9a-f]+), dh=0x([0-9a-f]+),.*valid=1$", part)
        regs["cs"] = int(cs, 16)
        regs["descriptor"] = int(desc, 16)
        (phys, segment, pc, encoded), = re.findall(
            r"(?m)^\(0\) \[0x([0-9a-f]+)\] ([0-9a-f]+):([0-9a-f]+) .*; ([0-9a-f]+)$", part)
        assert regs["rip"] == int(pc, 16) and regs["cs"] == int(segment, 16)
        regs["physical_pc"] = int(phys, 16)
        regs["instruction"] = bytes.fromhex(encoded)
        parsed[label] = regs
        for base, words in re.findall(
            r"(?m)^(0x[0-9a-f]+) <bogus\+\s+0>:\s*((?:0x[0-9a-f]{8}[ \t]*)+)$", part
        ):
            address = int(base, 16)
            assert label == "high" and address not in readback
            readback[address] = b"".join(struct.pack("<I", int(word, 16)) for word in words.split())
    assert set(readback) == {*loc["read_words"], loc["physical"]}
    assert len(readback[loc["physical"]]) == 16
    return parsed, readback


def page_walk(readback, root, address):
    """Calculate a canonical four-level, two-MiB-leaf mapping from raw physical words."""
    assert address >> 48 in (0, 0xFFFF)
    assert ((address >> 47) & 1) == bool(address >> 48)
    table = root & PAGE_FRAME
    for shift in (39, 30):
        lane = table + 8 * ((address >> shift) & 511)
        data = struct.unpack("<Q", readback[lane])[0]
        assert data & 1 and not data & ((1 << 7) | (1 << 63))
        table = data & PAGE_FRAME
    lane = table + 8 * ((address >> 21) & 511)
    leaf = struct.unpack("<Q", readback[lane])[0]
    assert leaf & 1 and leaf & (1 << 7)
    assert not leaf & (0x1FE000 | (1 << 63))
    page_bytes = 1 << 21
    return (leaf & PAGE_FRAME & ~(page_bytes - 1)) | (address & (page_bytes - 1))


def architectural_match(states, readback, link):
    """Check two distinct mode transitions, two aliases and exact first retirement."""
    a, b, c, d, e, f, g, h = (states[label] for label in LABELS)
    assert all(reg["cr3"] == link["pml4"] and reg["cr0"] & 1 for reg in states.values())
    assert all(reg["cr4"] & 0x20 and not reg["cr4"] & (1 << 12) for reg in states.values())
    assert all(not reg["efer"] & 0x800 for reg in states.values())
    assert [bool(reg["cr0"] & 0x80000000) for reg in states.values()] == [False] * 3 + [True] * 5
    assert [bool(reg["efer"] & 0x100) for reg in states.values()] == [False] + [True] * 7
    assert [bool(reg["efer"] & 0x400) for reg in states.values()] == [False] * 3 + [True] * 5
    assert [bool(reg["descriptor"] & (1 << 21)) for reg in states.values()] == [False] * 5 + [True] * 3
    assert [reg["cs"] for reg in states.values()] == [0x10] * 5 + [0x08] * 3
    assert all(reg["descriptor"] & (1 << 15) and not reg["descriptor"] & (3 << 13) for reg in states.values())
    assert a["instruction"] == b"\x0f\x30" and a["rcx"] == 0xC0000080
    msr_data = (a["rdx"] << 32) | a["rax"]
    assert b["efer"] == msr_data == (a["efer"] | 0x100)
    assert (a["rip"], b["rip"]) == (link["wrmsr"], link["wrmsr"] + 2)
    assert c["instruction"] == b"\x0f\x22\xc0" and d["cr0"] == c["rax"] == (c["cr0"] | 0x80000000)
    assert (c["rip"], d["rip"]) == (link["set_pg"], link["set_pg"] + 3)
    assert e["instruction"] == bytes.fromhex(link["far_bytes"])
    assert (e["rip"], f["rip"]) == (link["far"], link["identity"])
    assert struct.unpack_from("<IH", e["instruction"], 1) == (f["rip"], f["cs"])
    assert f["instruction"] == bytes.fromhex(link["identity_bytes"])[:10]
    assert int.from_bytes(f["instruction"][2:], "little") == g["rip"] == g["rax"] == link["high"]
    assert g["cr4"] & (1 << 17)
    assert page_walk(readback, f["cr3"], f["rip"]) == f["physical_pc"] == f["rip"]
    origin = page_walk(readback, g["cr3"], g["rip"])
    load = link["load"]
    delta = g["rip"] - load["vaddr"]
    assert 0 <= delta <= load["bytes"] - 16
    assert origin == g["physical_pc"] == load["paddr"] + delta == link["physical"]
    file_bytes = readback[origin]
    assert file_bytes == bytes.fromhex(link["first_16_bytes"])
    prefix = g["instruction"]
    assert file_bytes.startswith(prefix) and prefix[:3] == b"\x48\xc7\xc0" and len(prefix) == 7
    assert h["rip"] == g["rip"] + len(prefix) and h["physical_pc"] == origin + len(prefix)
    assert h["rax"] == struct.unpack_from("<i", prefix, 3)[0] % (1 << 64)
    assert all(h[key] == g[key] for key in ("cr0", "cr3", "cr4", "efer", "descriptor"))
    return {"bootstrap_pml4": hex(link["pml4"]), "pae": True, "page_size_bytes": 2 * 1024**2,
            "efer_after_wrmsr": hex(b["efer"]), "efer_after_pg": hex(d["efer"]),
            "far_jump_cs": hex(f["cs"]), "identity_entry": hex(f["rip"]),
            "higher_half_entry": hex(g["rip"]), "higher_half_physical": hex(origin),
            "file_offset": hex(load["offset"] + delta), "first_bytes": file_bytes.hex(),
            "retired_instruction": prefix.hex(), "next_rip": hex(h["rip"]), "after_rax": hex(h["rax"])}


def negative_controls(source, words, loc):
    """Use five offline mutations to falsify separate premises without perturbing the guest."""
    high_slot = loc["pml4"] + 8 * ((loc["high"] >> 39) & 511)
    leaf = loc["pd"] + 8 * ((loc["high"] >> 21) & 511)
    refused = []
    for name in ("lma-early", "cs-long-early", "high-path-absent", "wrong-large-frame", "wrong-retirement"):
        states, readback = deepcopy(source), words.copy()
        if name == "lma-early":
            states["post-wrmsr"]["efer"] |= 1 << 10
        elif name == "cs-long-early":
            states["pre-far"]["descriptor"] |= 1 << 21
        elif name == "high-path-absent":
            readback[high_slot] = struct.pack("<Q", struct.unpack("<Q", words[high_slot])[0] & ~1)
        elif name == "wrong-large-frame":
            readback[leaf] = struct.pack("<Q", struct.unpack("<Q", words[leaf])[0] ^ (1 << 21))
        else:
            states["retired"]["rax"] ^= 1
        try:
            architectural_match(states, readback, loc)
        except AssertionError:
            refused.append(name)
        else:
            raise AssertionError(f"accepted {name}")
    return refused


def audit(contents):
    """Bind receipts to both preregistered profiles and independently check the claims."""
    receipt = json.loads(contents)
    for key, path in (("protocol_sha256", "protocol.json"), ("retirement_protocol_sha256", "retirement-protocol.json")):
        assert receipt[key] == sha256((HERE / path).read_bytes()).hexdigest()
    assert receipt["runs"].keys() == KERNELS.keys()
    summary = {}
    for name, run in receipt["runs"].items():
        assert run["media"]["kernel_sha256"] == KERNELS[name]
        states, readback = parse_trace(run)
        loc = run["linked"]
        summary[name] = architectural_match(states, readback, loc) | {"refusals": negative_controls(states, readback, loc)}
    return summary


def main():
    """Audit raw observations and optionally verify a fully fresh same-byte run."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    parser.add_argument("--compare", type=Path)
    args = parser.parse_args()
    contents = args.raw.read_bytes()
    verdict = audit(contents)
    if args.compare:
        assert contents == args.compare.read_bytes()
    print(json.dumps(verdict, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
