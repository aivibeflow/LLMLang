"""Census exact linked checkpoints and independently audit boot FPU state transfer."""

import argparse
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path
import re
import struct
import subprocess

from elf import HERE, RT, PROTOCOL, disassemble, loads, mapped, profiles, sha

FAMILY = {form: family for family, forms in PROTOCOL["families"].items() for form in forms}
INSTRUCTION = re.compile(r"^\(0\) \[(0x[0-9a-f]+)\] ([0-9a-f]+):([0-9a-f]+) .*?\): (.*?)\s+; ([0-9a-f]+)$")


def form(asm):
    """Use only preregistered families, normalizing GNU operand-width aliases."""
    mnemonic, _, operands = asm.strip().partition(" ")
    if mnemonic == "mov":
        dst, _, src = operands.strip().partition(",")
        if re.fullmatch(r"cr[0-8]", dst.strip()):
            return "mov-cr-write"
        if re.fullmatch(r"cr[0-8]", src.strip()):
            return "mov-cr-read"
    aliases = {"sysretq": "sysret", "iretq": "iret", "iretd": "iret",
               "pushfq": "pushf", "popfq": "popf", "pushfd": "pushf", "popfd": "popf",
               "xsave64": "xsave", "xrstor64": "xrstor", "fxsave64": "fxsave", "fxrstor64": "fxrstor"}
    return aliases.get(mnemonic, mnemonic)


def checkpoint(line):
    """Recover the address, privilege, encoding and emulator mnemonic from a raw line."""
    match = INSTRUCTION.match(line)
    if match is None:
        return None
    physical, cs, pc = [int(match[i], 16) for i in (1, 2, 3)]
    return {"physical": physical, "virtual": pc, "ring": cs & 3, "assembly": match[4], "bytes": match[5]}


def raw_instructions(value, pointer=()):
    """Yield only raw Bochs CPU0 instruction lines and their exact JSON input paths."""
    if isinstance(value, dict):
        for key, item in value.items():
            yield from raw_instructions(item, (*pointer, key))
    elif isinstance(value, list):
        for index, item in enumerate(value):
            yield from raw_instructions(item, (*pointer, str(index)))
    elif isinstance(value, str):
        row = checkpoint(value)
        if row:
            yield pointer, row


def static_profile(path, data):
    """Census selected instructions within the 64-bit boot and text sections."""
    segments = loads(data)
    decoded = {}
    for section, pc, code, asm in disassemble(path, ["-j", ".boot", "-j", ".text"]):
        assert pc not in decoded
        location = mapped(data, segments, pc, len(code))
        assert location is not None and location[1] == code
        f = form(asm)
        decoded[pc] = {"section": section, "virtual": pc, "physical": location[0], "bytes": code.hex(),
                       "assembly": asm, "form": f, "family": FAMILY.get(f)}
    assert {row["section"] for row in decoded.values()} == {".boot", ".text"}
    return decoded


def binding(row, data, segments, static):
    """Separate trusted linked identity matches from user and mode-boundary observations."""
    if row["ring"] == 3:
        return "user-fixture"
    code = bytes.fromhex(row["bytes"])
    mapped_pc = mapped(data, segments, row["virtual"], len(code))
    if mapped_pc is None:
        return "outside-file-backed-elf"
    if mapped_pc[0] != row["physical"]:
        return "physical-mismatch"
    if mapped_pc[1] != code:
        return "elf-byte-mismatch"
    site = static.get(row["virtual"])
    if site is None:
        return "linked-outside-64-bit-census"
    if site["bytes"] != row["bytes"]:
        return "static-boundary-mismatch"
    return "selected" if site["family"] else "unselected-linked"


def field(pattern, block):
    """Read an exact hexadecimal value in a debugger checkpoint."""
    match = re.search(pattern, block, re.MULTILINE)
    assert match, pattern
    return int(match[1].replace("_", ""), 16)


def fpu_check(run):
    """Verify successful steps and initial-state round trip using independent format offsets."""
    text = "\n".join(run["checkpoints"])
    locations = [(i, row) for i, line in enumerate(run["checkpoints"]) if (row := checkpoint(line))]
    assert len(locations) == 5
    states = []
    ptr = None
    for number, name in enumerate(("xsave", "xsave_after", "xrstor", "xrstor_after")):
        i, row = locations[number]
        end, _ = locations[number + 1]
        block = "\n".join(run["checkpoints"][i:end])
        linked = run["linked"][name]
        assert all(row[key] == linked[key] for key in ("virtual", "physical", "bytes")) and row["ring"] == 0
        assert field(r"^rip: ([0-9a-f_]+)$", block) == row["virtual"]
        candidate = field(r"^r14: ([0-9a-f_]+)$", block)
        assert candidate and candidate % 64 == 0 and (ptr is None or ptr == candidate)
        ptr = candidate
        assert field(r"^rax: ([0-9a-f_]+)$", block) == 3 and field(r"^rdx: ([0-9a-f_]+)$", block) == 0
        assert field(r"^XCR0=0x([0-9a-f]+)", block) == 3
        assert field(r"^CR4=0x([0-9a-f]+)", block) & (1 << 18)
        assert not field(r"^CR0=0x([0-9a-f]+)", block) & 0xc
        states.append((field(r"^control word: 0x([0-9a-f]+)", block),
                       field(r"^status  word: 0x([0-9a-f]+)", block),
                       field(r"^MXCSR: 0x([0-9a-f]+)", block)))
    for name, bytes_ in (("xsave", "410fae26"), ("xrstor", "410fae2e")):
        assert run["linked"][name]["bytes"] == bytes_
        assert run["linked"][name + "_after"]["virtual"] == run["linked"][name]["virtual"] + 4
    before, saved, restored = [bytes.fromhex(run["memory"][name]) for name in ("before", "saved", "restore")]
    assert len(before) == len(saved) == len(restored) == 576 and not any(before)
    assert before != saved and saved == restored
    fcw, fsw = struct.unpack_from("<HH", saved)
    mxcsr, mxcsr_mask = struct.unpack_from("<II", saved, 24)
    xstate, xcomp = struct.unpack_from("<QQ", saved, 512)
    assert not (xstate & ~3) and xcomp == 0 and not any(saved[528:576])
    assert states == [(fcw, fsw, mxcsr)] * 4 == [(0x037f, 0, 0x1f80)] * 4
    i, user = locations[-1]
    assert (user["virtual"], user["ring"], user["bytes"]) == (0x40000a, 3, "f390")
    assert field(r"^r15: ([0-9a-f_]+)$", text[text.index(run["checkpoints"][i]):]) == 0x4c4c4d4c50433939
    return {"buffer": hex(ptr), "mask": 3, "area_bytes": len(saved),
            "changed_bytes": sum(a != b for a, b in zip(before, saved)), "fcw": hex(fcw), "fsw": hex(fsw),
            "mxcsr": hex(mxcsr), "mxcsr_mask": hex(mxcsr_mask), "xstate_bv": hex(xstate), "xcomp_bv": hex(xcomp),
            "initial_user_marker": "0x4c4c4d4c50433939"}


def refuse(run, raw, data, segments, static, expected_sha):
    """Refuse independent corrupted state, mapping and identity claims in offline copies."""
    assert sha(data) == expected_sha
    substituted_elf = b"\x00" + data[1:]
    assert sha(substituted_elf) != expected_sha
    altered_pc = raw | {"physical": raw["physical"] ^ 0x1000}
    assert binding(altered_pc, data, segments, static) == "physical-mismatch"
    assert binding(raw | {"virtual": raw["virtual"] + 1}, data, segments, static) != "selected"
    failures = ["wrong-elf", "wrong-physical-address", "wrong-checkpoint-pc"]
    for name in ("wrong-mask", "misaligned-context", "corrupt-saved-area", "wrong-restore-rip"):
        copied = deepcopy(run)
        trace = copied["checkpoints"]
        if name == "wrong-mask":
            index = next(i for i, line in enumerate(trace) if line.startswith("rax:"))
            trace[index] = trace[index].replace("_00000003", "_00000007")
        elif name == "misaligned-context":
            index = next(i for i, line in enumerate(trace) if line.startswith("r14:"))
            trace[index] = f"r14: {int(trace[index][5:].replace('_', ''), 16) + 1:016x}"
        elif name == "corrupt-saved-area":
            copied["memory"]["saved"] = "81" + copied["memory"]["saved"][2:]
        else:
            copied["linked"]["xrstor_after"]["virtual"] += 1
        try:
            fpu_check(copied)
        except AssertionError:
            failures.append(name)
        else:
            raise AssertionError(f"accepted {name}")
    return failures



def feature_route(prior):
    """Bind measured families and configured exclusions to the exact generated settings."""
    original = (RT / "SEL4-X64-XSAVE-BOOT-01/default-configuration.json").read_bytes()
    assert original.count(b'"FASTPATH": true,') == 1
    selected = prior["configuration"]["FASTPATH"]
    body = original if selected else original.replace(b'"FASTPATH": true,', b'"FASTPATH": false,')
    assert sha(body) == prior["generated_configuration_sha256"]
    generated = json.loads(body)
    assert all(generated[name] == value for name, value in prior["configuration"].items())
    relevant = ("SYSCALL", "SYSENTER", "SUPPORT_PCID", "XAPIC", "X2APIC", "FSGSBASE_INST",
                "FSGSBASE_GDT", "FSGSBASE_MSR", "XSAVE", "FXSAVE", "XSAVE_XSAVE", "XSAVE_XSAVEOPT",
                "XSAVE_XSAVEC", "XSAVE_XSAVES", "XSAVE_FEATURE_SET", "XSAVE_SIZE", "FASTPATH",
                "EXCEPTION_FASTPATH", "SIGNAL_FASTPATH", "VTX", "IOMMU", "ENABLE_SMP_SUPPORT")
    flags = {name: generated[name] for name in relevant}
    excluded = {"SYSENTER": ("sysenter", "sysexit"), "FXSAVE": ("fxsave", "fxrstor"),
                "XSAVE_XSAVEOPT": ("xsaveopt",), "XSAVE_XSAVEC": ("xsavec",), "XSAVE_XSAVES": ("xsaves", "xrstors"),
                "VTX": ("vmxon", "vmxoff", "vmlaunch", "vmresume", "invept", "invvpid")}
    excluded_forms = sorted(form for flag, forms in excluded.items() if not flags[flag] for form in forms)
    assert flags["SYSCALL"] and flags["SUPPORT_PCID"] and flags["FSGSBASE_INST"] and flags["XSAVE_XSAVE"]
    assert flags["XSAVE_FEATURE_SET"] == "3" and flags["XSAVE_SIZE"] == "576"
    return {"settings": flags, "disabled_config_forms": excluded_forms}


def vector_slots(path, static, observations):
    """Count linked handler slots and distinguish observed ordinary IRQs from fault coverage."""
    symbols = subprocess.check_output(["/usr/bin/nm", "-n", path], text=True)
    vectors = {int(vector, 16): int(addr, 16)
               for addr, vector in re.findall(r"(?m)^([a-f0-9]+) T int_([a-f0-9]{2})$", symbols)}
    assert list(vectors) == list(range(256)) and all(pc in static for pc in vectors.values())
    ends = list(vectors.values())[1:]
    following = [int(addr, 16) for addr in re.findall(r"(?m)^([a-f0-9]+) [tT] \S+$", symbols)
                 if int(addr, 16) > vectors[255]]
    ends.append(min(following))
    observed = [n for n, end in enumerate(ends) if any(vectors[n] <= pc < end for pc in observations)]
    return {"linked_slots": len(vectors), "architectural_vector_slots_0_to_31": 32,
            "sampled_kernel_stubs": observed, "sampled_architectural_exception_slots": [n for n in observed if n < 32]}


def census(images, profile, fresh):
    """Join the immutable archived checkpoint corpus to the independent static census."""
    path, data, prior = images[profile]
    static, segments = static_profile(path, data), loads(data)
    assert all(static[row["virtual"]]["bytes"] == row["bytes"] for row in fresh["linked"].values())
    contexts = {name: list(raw_instructions(json.loads((RT / name / "raw-observation.json").read_bytes())))
                for name in PROTOCOL["archives"]}
    contexts["new-boot-fpu-control"] = list(raw_instructions({"runs": {profile: fresh}}))
    sources, matched, outside, counts, addresses = {}, {}, {}, Counter(), set()
    for source, instructions in contexts.items():
        seen = Counter()
        for pointer, row in instructions:
            if profile not in pointer and not any(piece.startswith(profile + "/") for piece in pointer):
                continue
            here = binding(row, data, segments, static)
            seen[here] += 1
            if here in ("selected", "unselected-linked"):
                addresses.add(row["virtual"])
            prior_key = (row["virtual"], row["physical"], row["bytes"], row["ring"])
            context = {"input": source, "pointer": "/" + "/".join(piece.replace("~", "~0").replace("/", "~1")
                                                                  for piece in pointer)}
            if here == "selected":
                linked = static[row["virtual"]]
                assert form(row["assembly"]) == linked["form"], (row, linked)
                matched.setdefault(row["virtual"], []).append(context)
            else:
                item = outside.setdefault(prior_key, {"classification": here, "evidence": [], **row})
                item["evidence"].append(context)
        sources[source] = dict(seen)
        counts += seen
    assert not any(counts[key] for key in ("physical-mismatch", "elf-byte-mismatch", "static-boundary-mismatch"))
    roster = [row | {"evidence": matched.get(pc, [])} for pc, row in static.items() if row["family"]]
    breakdown = {family: {"defined_forms": len(forms), "present_forms": sorted({r["form"] for r in roster
                 if r["family"] == family}), "linked_sites": sum(r["family"] == family for r in roster),
                 "archived_sites": sum(r["family"] == family and any(t["input"] != "new-boot-fpu-control"
                                       for t in r["evidence"]) for r in roster),
                 "sites_with_fpu_control": sum(r["family"] == family and bool(r["evidence"]) for r in roster)}
                 for family, forms in PROTOCOL["families"].items()}
    assert fresh["media"]["kernel_sha256"] == prior["elf_sha256"]
    probe = next(r for _, r in contexts["new-boot-fpu-control"] if form(r["assembly"]) == "xsave")
    missing = sum(not row["evidence"] for row in roster)
    settings = feature_route(prior)
    assert not set(settings["disabled_config_forms"]) & {row["form"] for row in roster}
    return {"elf_sha256": prior["elf_sha256"], "generated_config_sha256": prior["generated_configuration_sha256"],
            "configuration": prior["configuration"], "feature_route": settings,
            "vector_boundaries": vector_slots(path, static, addresses),
            "decoded_instructions": len(static), "linked_sites": len(roster),
            "observed_sites_including_control": len(matched), "unobserved_sites": missing,
            "raw_checkpoints_by_class": dict(counts), "raw_checkpoints_by_input": sources,
            "scoped_families": breakdown, "roster": roster, "other_checkpoints": list(outside.values()),
            "fpu_control": fpu_check(fresh), "refusals": refuse(fresh, probe, data, segments, static, prior["elf_sha256"])}


def main():
    """Produce an independently checked census and optionally verify a fresh replay."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("images", type=Path)
    cli.add_argument("raw", type=Path, nargs="?", default=HERE / "fpu-raw.json")
    cli.add_argument("--compare", type=Path)
    args = cli.parse_args()
    raw = json.loads(args.raw.read_bytes())
    assert raw["protocol_sha256"] == sha((HERE / "protocol.json").read_bytes())
    if args.compare:
        other = json.loads(args.compare.read_bytes())
        assert raw == other
    images = profiles(args.images)
    rows = {name: census(images, name, raw["runs"][name]) for name in PROTOCOL["profiles"]}
    tool = Path("/usr/bin/objdump")
    print(json.dumps({"objdump_sha256": sha(tool.read_bytes()), "profiles": rows}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
