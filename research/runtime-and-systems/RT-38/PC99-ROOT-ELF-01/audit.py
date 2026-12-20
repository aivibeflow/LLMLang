"""Independently reconstruct the root load image and audit every observed byte."""

import argparse
from base64 import b64decode
from copy import deepcopy
from gzip import decompress
from hashlib import sha256
import json
from pathlib import Path
import re
from struct import unpack_from

HERE = Path(__file__).resolve().parent
KERNELS = {
    "upstream-default": "6d2a49d08faf930059da6c94cb59cd298912bcb70dd5934933564bea21e51ce7",
    "fastpath-disabled": "c487b888316ae4893ec47b48a4c670feaf0bac6d73979bfd7f8fd1dd99b15934",
}
PAGE = 0x1000
STAGES = ("before-elf-load", "after-elf-load", "after-relocation", "user-entry", "fixture-marker")


def digest(data):
    """Identify exact raw bytes independently of their compressed representation."""
    return sha256(data).hexdigest()


def decode(blob):
    """Recover the complete exported byte sequence and verify its byte count and hash."""
    raw = decompress(b64decode(blob["gzip_base64"], validate=True))
    assert len(raw) == blob["bytes"] and digest(raw) == blob["sha256"]
    return raw


def project(module):
    """Decode only the two ordinary ELF64 load headers and build their exact RAM projection."""
    assert module[:7] == b"\x7fELF\x02\x01\x01"
    e_type, e_machine, version, entry, offset, _, _, ehsize, entsize, count = unpack_from("<HHIQQQIHHH", module, 16)
    assert (e_type, e_machine, version, ehsize, entsize, count) == (2, 62, 1, 64, 56, 2)
    assert 64 <= offset <= len(module) - count * entsize
    headers = [unpack_from("<II6Q", module, offset + i * entsize) for i in range(count)]
    loads = []
    for i, (kind, flags, source, address, phys, filesz, memsz, align) in enumerate(headers):
        assert kind == 1 and flags == (5, 6)[i] and align == PAGE
        assert address % PAGE == source % PAGE == 0 and phys == address
        assert 0 < filesz <= memsz and source + filesz <= len(module)
        loads.append((source, address, phys, filesz, memsz))
    assert loads[0][1] == entry == 0x400000 and loads[1][1] == 0x402000
    low, data = loads
    assert low[1] + low[4] < data[1] and low[4] == low[3]
    assert data[4] - data[3] > PAGE
    end = (data[1] + data[4] + PAGE - 1) & -PAGE
    material = bytearray(end - entry)
    for source, address, _, filesz, _ in loads:
        material[address - entry:address - entry + filesz] = module[source:source + filesz]
    return entry, end, loads, bytes(material)


def trace(run):
    """Read actual PCs, CPL, argument and marker registers, and the debugger mapping lines."""
    record = "\n".join(run["trace"])
    prefix, *parts = record.split("Next at t=<tick>\n")
    assert prefix.startswith("(0) Breakpoint 1, ") and len(parts) == len(STAGES)
    breaks = [(int(number), int(pc, 16)) for number, pc in
              re.findall(r"(?m)^\(0\) Breakpoint (\d+), 0x([a-f0-9]+) in", record)]
    assert len(breaks) == len(STAGES)
    sections = {}
    for i, (label, part) in enumerate(zip(STAGES, parts, strict=True), 1):
        regs = {}
        for name in ("rax", "rbx", "rcx", "rdi", "rsi", "r11", "r12", "r13", "r14", "r15", "rip"):
            value, = re.findall(rf"(?im)^{name}\s*:\s*([0-9a-f_]+)$", part)
            regs[name] = int(value.replace("_", ""), 16)
        cs, = re.findall(r"(?m)^cs:0x([0-9a-f]+),.*valid=1$", part)
        regs["cpl"] = int(cs, 16) & 3
        assert breaks[i - 1] == (i, regs["rip"])
        pages = [(int(virtual, 16), int(physical, 16)) for virtual, physical in
                 re.findall(r"(?m)^linear page 0x([a-f0-9]+) maps to physical page 0x([a-f0-9]+)$", part)]
        assert len(pages) == len(dict(pages))
        sections[label] = {"registers": regs, "pages": dict(pages)}
    return sections


def correspondence(states, data, layout, linked):
    """Relate module bytes, staging copy, final backing, and actual initial-task readout."""
    first, end, loads, desired = project(data["module"])
    assert layout["segments"] == [list(row) for row in loads]
    assert (layout["elf_entry"], layout["start"], layout["end"]) == (first, first, end)
    size = end - first
    assert set(data) == {"module", "staging-zero", "staged", "relocated", "user"}
    assert data["staging-zero"] == bytes(size)
    assert data["staged"] == data["relocated"] == data["user"] == desired
    before, after, relocated, user, marker = (states[label]["registers"] for label in STAGES)
    assert [s["cpl"] for s in (before, after, relocated, user, marker)] == [0, 0, 0, 3, 3]
    assert (before["rip"], after["rip"], relocated["rip"], user["rip"], marker["rip"]) == (
        linked["elf_call"], linked["elf_return"], linked["after_copy"], first, layout["fixture_breakpoint"])
    call = bytes.fromhex(linked["load_call_bytes"])
    assert call[0] == 0xE8 and linked["elf_return"] == linked["elf_call"] + len(call)
    assert linked["elf_return"] + int.from_bytes(call[1:], "little", signed=True) == linked["elf_load"]
    staging = before["rsi"] + first
    final = linked["kernel_end"]
    assert before["rsi"] == after["rsi"] and before["rdi"] < staging
    assert relocated["rbx"] == staging and relocated["rsi"] == final
    assert relocated["rax"] == relocated["r11"] == staging + size
    assert (relocated["rcx"] + staging) % (1 << 64) == final
    assert final == before["rdi"] and final + size <= staging
    assert before["rdi"] + 12 * 1024**2 == staging
    offsets = range(0, size, PAGE)
    assert states["after-relocation"]["pages"] == {final + offset: final + offset for offset in offsets}
    assert states["user-entry"]["pages"] == {first + offset: final + offset for offset in offsets}
    code, payload = loads
    data_start, filesz, memsz = payload[1], payload[3], payload[4]
    word = unpack_from("<Q", desired, data_start - first)[0]
    assert word == 0x0123456789ABCDEF
    assert (marker["r12"], marker["r13"], marker["r14"], marker["r15"]) == (word, 0, 0, 0x524F4F54454C4631)
    return {"module_address": hex(before["rdi"]), "staging_address": hex(staging), "final_address": hex(final),
            "user_start": hex(first), "mapped_pages": size // PAGE, "span_bytes": size,
            "file_bytes": sum(row[3] for row in loads), "bss_bytes": memsz - filesz,
            "gap_bytes": data_start - (code[1] + code[4]), "rounded_tail_bytes": end - (data_start + memsz),
            "initialized_qword": hex(word), "bss_boundary_qwords": [0, 0], "user_marker": hex(marker["r15"]),
            "span_sha256": digest(desired)}


def controls(states, data, layout, linked):
    """Falsify four independent premises using synthetic evidence mutations only."""
    first, _, loads, _ = project(data["module"])
    gap, code, bss = loads[0][4], 0, loads[1][1] - first + loads[1][3]
    verdict = []
    for name, field, index in (("gap-nonzero", "staged", gap), ("load-byte-altered", "relocated", code),
                               ("bss-nonzero", "user", bss), ("page-moved", "", 0)):
        test_states, test_data = deepcopy(states), data.copy()
        if field:
            original = data[field]
            test_data[field] = original[:index] + bytes([original[index] ^ 1]) + original[index + 1:]
        else:
            test_states["user-entry"]["pages"][first] += PAGE
        try:
            correspondence(test_states, test_data, layout, linked)
        except AssertionError:
            verdict.append(name)
        else:
            raise AssertionError(f"accepted {name}")
    return verdict


def audit(record):
    """Check identities, memory projections, observed mappings and mutation controls."""
    assert record["protocol_sha256"] == digest((HERE / "protocol.json").read_bytes())
    assert record["runs"].keys() == KERNELS.keys()
    layout = record["layout"]
    findings = {}
    for name, run in record["runs"].items():
        blobs = {key: decode(blob) for key, blob in run["blobs"].items()}
        module = blobs["module"]
        assert digest(module) == run["media"]["image"]
        assert digest(module + bytes(12 * 1024**2 - len(module))) == run["media"]["module"]
        assert run["media"]["kernel"] == KERNELS[name]
        states = trace(run)
        link = run["linked"]
        findings[name] = correspondence(states, blobs, layout, link) | {"refusals": controls(states, blobs, layout, link)}
    return findings


def comparable(record):
    """Exclude serialized ISO timestamps while retaining extracted boot payload and live state."""
    stable = deepcopy(record)
    for run in stable["runs"].values():
        del run["media"]["iso"]
    return stable


def main():
    """Audit the archived or replayed raw evidence and optionally compare stable receipts."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    p.add_argument("--compare", type=Path)
    args = p.parse_args()
    record = json.loads(args.raw.read_bytes())
    outcome = audit(record)
    if args.compare:
        assert comparable(record) == comparable(json.loads(args.compare.read_bytes()))
    print(json.dumps(outcome, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
