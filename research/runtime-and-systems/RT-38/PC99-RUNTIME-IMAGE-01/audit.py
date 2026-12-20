"""Independently recompute live section identity and the exact PC99 translation relation."""

import argparse
from base64 import b64decode, b64encode
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
from zlib import compress, decompress

HERE = Path(__file__).resolve().parent
RT = HERE.parent
FRAME = ((1 << 52) - 1) & ~0xfff


def sha(raw):
    """Hash an exact artifact or observed range."""
    return sha256(raw).hexdigest()


def registers(text):
    """Read only registers that qualify the sampled stage."""
    patterns = {"rip": r"^rip: ([0-9a-f_]+)$", "rdi": r"^rdi: ([0-9a-f_]+)$",
                "r15": r"^r15: ([0-9a-f_]+)$", "cs": r"^cs:0x([0-9a-f]+),",
                "cr3": r"^CR3=0x([0-9a-f]+)", "cr4": r"^CR4=0x([0-9a-f]+)",
                "cr0": r"^CR0=0x([0-9a-f]+)", "efer": r"^EFER=0x([0-9a-f]+)"}
    return {name: int(re.search(pattern, text, re.MULTILINE)[1].replace("_", ""), 16)
            for name, pattern in patterns.items()}


def physical_words(records):
    """Reconstruct each exact entry from independently observed low and high lanes."""
    result = {}
    for key, row in records.items():
        matched = re.fullmatch(r"(?:\[bochs\]:\n)?\s*(0x[0-9a-f]+) <bogus\+\s+0>:\s+0x([0-9a-f]+)\s+0x([0-9a-f]+)\s*", row)
        assert matched, row
        assert key == hex(int(matched[1], 16))
        address = int(key, 16)
        assert address % 8 == 0 and address not in result
        low, high = (int(matched[i], 16) for i in (2, 3))
        assert low < 1 << 32 and high < 1 << 32
        result[address] = low + (high << 32)
    return result


def walk(words, cr3, va):
    """Walk the captured four-level subset, including supported 2-MiB and 1-GiB leaves."""
    assert 0 <= va < 1 << 47 or (1 << 64) - (1 << 47) <= va < 1 << 64
    table = cr3 & FRAME
    used = []
    for shift in (39, 30, 21, 12):
        entry = table + ((va >> shift) & 511) * 8
        assert entry in words
        used.append(entry)
        flags = words[entry]
        assert flags & 1
        if shift == 39:
            assert not flags & 0x80
        if shift == 12 or (shift in (21, 30) and flags & 0x80):
            size = 1 << shift
            mask = size - 1
            assert not (flags & FRAME & mask & ~(1 << 12))
            return (flags & FRAME & ~mask) | (va & mask), size, used
        table = flags & FRAME
    raise AssertionError("no leaf")


def page_in_monitor(text):
    """Read Bochs' own page result as a separate translation view."""
    row = re.search(r"linear page (0x[0-9a-f]+) maps to physical page (0x[0-9a-f]+)", text)
    assert row, text
    return int(row[1], 16), int(row[2], 16)


def verify(run, data, expected, expected_sections, handoff):
    """Validate image identity, normal Yield states, bytes, and all covered physical frames."""
    assert run["media"] == expected["yield"]["media"]
    assert run["sections"] == expected_sections
    states = {name: registers(run["stages"][name]) for name in ("dispatcher", "user_resumed")}
    for name, values in states.items():
        assert all(expected["yield"]["states"][name][field] == value for field, value in values.items())
    syscall, user = states["dispatcher"], states["user_resumed"]
    assert syscall["rip"] == run["dispatcher"] and syscall["cs"] & 3 == 0 and syscall["rdi"] == (1 << 64) - 7
    assert user["rip"] == run["user_resumed"] and user["cs"] & 3 == 3
    assert (syscall["cr3"] & 0xfff, user["cr3"] & 0xfff) == (0, 1)
    assert syscall["cr3"] != user["cr3"]
    assert syscall["cr0"] & (1 << 31) and syscall["cr4"] & (1 << 5) and not syscall["cr4"] & (1 << 12)
    assert syscall["efer"] & (1 << 10)
    words = physical_words(run["physical_words"])
    expected_frames = {}
    scope, material = {}, {}
    for name, part in expected_sections.items():
        raw = decompress(b64decode(run["section_bytes_zlib_base64"][name], validate=True))
        assert len(raw) == part["length"]
        assert raw == data[part["offset"]:part["offset"] + part["length"]]
        assert sha(raw) == part["sha256"]
        material[name] = raw
        bias = part["physical"] - part["virtual"]
        addresses = list(range(part["virtual"] & ~4095, part["virtual"] + part["length"], 4096))
        for va in addresses:
            frame = va + bias
            assert expected_frames.setdefault(va, frame) == frame and frame % 4096 == 0
        scope[name] = {"bytes": len(raw), "sha256": sha(raw), "subpages": len(addresses)}
    text, read_only = expected_sections[".text"], expected_sections[".rodata"]
    assert text["offset"] == handoff["offset"] and text["physical"] == handoff["physical"]
    assert text["offset"] + text["length"] == read_only["offset"]
    assert text["length"] + read_only["length"] == handoff["file_bytes"]
    recovered = sha(material[".text"] + material[".rodata"])
    assert recovered == handoff["file_prefix_sha256"]
    assert set(run["page_output"]) == {hex(va) for va in expected_frames}
    leaves, observed_words = {}, set()
    for va, expected_pa in expected_frames.items():
        pa, leaf_size, used = walk(words, syscall["cr3"], va)
        assert pa == expected_pa
        assert page_in_monitor(run["page_output"][hex(va)]) == (va, pa)
        observed_words.update(used)
        leaves[(hex(va & ~(leaf_size - 1)), leaf_size)] = hex(pa & ~(leaf_size - 1))
    assert observed_words == set(words)
    return {"matched_ranges": scope, "matched_4k_subpages": len(expected_frames),
            "matched_table_words": len(observed_words), "matches_grub_third_load_prefix_sha256": recovered,
            "leaves": [{"virtual": va, "size": size, "physical": pa} for (va, size), pa in leaves.items()],
            "kernel_cr3": hex(syscall["cr3"]), "resumed_user_cr3": hex(user["cr3"]),
            "matched_bytes": sum(part["bytes"] for part in scope.values())}


def refusals(run, data, prior, layout, handoff, other):
    """Refuse exact byte, mapping and phase/profile mix-ups in copied evidence."""
    failed = []
    for label in ("changed-text-byte", "changed-rodata-byte", "wrong-physical-word", "wrong-monitor-frame",
                  "wrong-phase", "other-profile"):
        copied = deepcopy(run)
        if label.startswith("changed-"):
            section = "." + label.split("-")[1]
            raw = decompress(b64decode(copied["section_bytes_zlib_base64"][section]))
            copied["section_bytes_zlib_base64"][section] = b64encode(compress(bytes([raw[0] ^ 1]) + raw[1:])).decode()
        elif label == "wrong-physical-word":
            words = physical_words(copied["physical_words"])
            entry, = [addr for addr, value in words.items() if value & 0x80]
            altered = words[entry] ^ (1 << 30)
            copied["physical_words"][hex(entry)] = f"{entry:#x} <bogus+ 0>: {altered & 0xffffffff:#x} {altered >> 32:#x}"
        elif label == "wrong-monitor-frame":
            key = next(iter(copied["page_output"]))
            line = copied["page_output"][key]
            va, pa = page_in_monitor(line)
            prefix = line.partition("linear page")[0]
            copied["page_output"][key] = prefix + f"linear page {va:#x} maps to physical page {pa + 4096:#x}"
        elif label == "wrong-phase":
            copied["stages"]["dispatcher"] = copied["stages"]["user_resumed"]
        elif label == "other-profile":
            copied["media"] = other["media"]
            assert copied["media"] != run["media"]
        try:
            verify(copied, data, prior, layout, handoff)
        except AssertionError:
            failed.append(label)
        else:
            raise AssertionError(f"accepted {label}")
    return failed


def main():
    """Audit both profiles and optionally compare exact detached repeat observations."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("images", type=Path)
    cli.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    cli.add_argument("--compare", type=Path)
    args = cli.parse_args()
    record = json.loads(args.raw.read_bytes())
    assert record["protocol_sha256"] == sha((HERE / "protocol.json").read_bytes())
    if args.compare:
        assert record == json.loads(args.compare.read_bytes())
    elf = runpy.run_path(str(RT / "PC99-M1-TRANSITION-CENSUS-01/elf.py"))
    check = runpy.run_path(str(HERE / "check.py"))
    prior = json.loads((RT / "SEL4-X64-YIELD-DISPATCH-01/evidence.json").read_bytes())["profiles"]
    outcomes = {}
    initial = json.loads((RT / "SEL4-X64-LOADER-MATERIAL-01/evidence.json").read_bytes())["profiles"]
    profiles = elf["profiles"](args.images)
    assert set(record["profiles"]) == set(profiles)
    for name, (path, data, _) in profiles.items():
        run = record["profiles"][name]
        other, = [row for profile, row in record["profiles"].items() if profile != name]
        layout = check["sections"](path, data, elf["loads"](data))
        initial_segment = initial[name]["segments"][-1]
        scope = verify(run, data, prior[name], layout, initial_segment)
        scope["refusals"] = refusals(run, data, prior[name], layout, initial_segment, other)
        outcomes[name] = scope
    print(json.dumps(outcomes, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
