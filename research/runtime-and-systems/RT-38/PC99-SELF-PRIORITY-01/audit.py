"""Independently check the ordinary compare, branch, store and generated API reply."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import struct

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())


def steps(trace):
    """Recover exact debugger instruction checkpoints and register words."""
    joined = "\n".join(trace)
    stops = [int(num) for num in re.findall(r"(?m)^\(0\) Breakpoint (\d+),", joined)]
    assert stops == [1, 2, 3, 1, 3, 1, 2, 3], stops
    positions = list(re.finditer(r"(?m)^\(0\) \[(0x[0-9a-f]+)\] ([0-9a-f]+):([0-9a-f]+) .*?; ([0-9a-f]+)$",
                                joined))
    result = []
    for i, current in enumerate(positions):
        block = joined[current.end():positions[i + 1].start() if i + 1 < len(positions) else None]
        fields = {"physical": int(current[1], 16), "ring": int(current[2], 16) & 3,
                  "virtual": int(current[3], 16), "bytes": current[4]}
        for name in ("rip", "rax", "rbp", "rbx", "rcx", "rdx", "rdi", "rsi"):
            found = re.search(rf"(?m)^{name}: ([0-9a-f_]+)$", block)
            assert found, name
            fields[name] = int(found[1].replace("_", ""), 16)
        flags = re.search(r"(?m)^eflags: 0x([0-9a-f]+):", block)
        assert flags and fields["rip"] == fields["virtual"]
        fields["carry"] = bool(int(flags[1], 16) & 1)
        result.append(fields)
    assert len(result) == 16
    return result


def exact(observed, linked):
    """Bind monitored linked PCs to file-backed bytes, addresses and supervisor state."""
    assert observed["ring"] == 0
    assert all(observed[key] == linked[key] for key in ("physical", "virtual", "bytes"))


def check(records, sites, memory, user):
    """Apply an independent range predicate and exact state/reply checks to the samples."""
    assert sites["mcp_offset"] == 0x350 and sites["priority_offset"] == 0x358
    assert sites["compare"]["bytes"] == "4839e8"
    assert sites["store"]["bytes"] == "4889ab58030000"
    opcode = bytes.fromhex(sites["branch"]["bytes"])
    assert opcode[:2] == b"\x0f\x82" and len(opcode) == 6
    successor = sites["branch"]["virtual"] + len(opcode)
    taken = successor + int.from_bytes(opcode[2:], "little", signed=True)
    assert (successor, taken) == (sites["accepted"]["virtual"], sites["rejected"])
    offset, previous, tcb = 0, 255, None
    rows = []
    for requested in PLAN["workload"]["requests"]:
        compare, branch, target = records[offset:offset + 3]
        exact(compare, sites["compare"])
        exact(branch, sites["branch"])
        assert compare["rbp"] == requested
        assert compare["rcx"] == compare["rdx"] and compare["rcx"] >> 48 == 0xffff
        assert tcb is None or tcb == compare["rcx"]
        tcb = compare["rcx"]
        mcp, priority = struct.unpack("<QQ", bytes.fromhex(memory[f"before-{requested}"]))
        assert mcp == compare["rax"] == 255 and priority == previous
        reject = requested > mcp
        assert branch["carry"] == reject
        assert target["virtual"] == (taken if reject else successor) and target["ring"] == 0
        did_store = not reject
        offset += 3
        if did_store:
            before, after = records[offset:offset + 2]
            exact(before, sites["store"])
            exact(after, sites["stored"])
            assert before["rbx"] == after["rbx"] == tcb and before["rbp"] == after["rbp"] == requested
            assert struct.unpack("<QQ", bytes.fromhex(memory[f"after-{requested}"])) == (mcp, requested)
            offset += 2
        else:
            assert f"after-{requested}" not in memory
        reply = records[offset]
        assert reply["ring"] == 3 and reply["virtual"] == user and reply["rdi"] == requested
        assert (reply["rsi"], reply["rdx"], reply["rcx"]) == ((4, 0, mcp) if reject else (0, 0, 0))
        previous = priority if reject else requested
        rows.append({"request": requested, "authority_mcp": mcp, "old_priority": priority,
                     "priority_after": previous, "priority_store": did_store,
                     "error": reply["rsi"], "bounds": [reply["rdx"], reply["rcx"]] if reject else None,
                     "branch_target": hex(target["virtual"])})
        offset += 1
    assert offset == len(records)
    return {"root_tcb": hex(tcb), "ordered_results": rows}


def refuse(records, sites, memory, user):
    """Refuse conflicting target, threshold, control-flow, store and reply observations."""
    refusals = []
    for label in ("wrong-authority", "wrong-mcp", "wrong-rejected-branch", "refusal-mutates-priority", "wrong-user-bounds"):
        mutated, data = deepcopy(records), memory.copy()
        if label == "wrong-authority":
            mutated[0]["rdx"] ^= 0x800
        elif label == "wrong-mcp":
            mutated[0]["rax"] ^= 1
        elif label == "wrong-rejected-branch":
            mutated[8]["virtual"] = sites["accepted"]["virtual"]
        elif label == "refusal-mutates-priority":
            data["before-255"] = struct.pack("<QQ", 255, 256).hex()
        else:
            mutated[9]["rcx"] = 254
        try:
            check(mutated, sites, data, user)
        except AssertionError:
            refusals.append(label)
        else:
            raise AssertionError(f"accepted {label}")
    return refusals


def audit(raw):
    """Derive every sampled effect for both exact executable subjects."""
    assert raw["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    build = json.loads((HERE.parent / "SEL4-X64-BUILD-SCOPE-01/evidence.json").read_bytes())["profiles"]
    assert set(raw["profiles"]) == {"upstream-default", "fastpath-disabled"}
    result = {}
    for name, run in raw["profiles"].items():
        assert run["media"]["kernel"] == build[name]["elf_sha256"]
        trace = steps(run["trace"])
        derived = check(trace, run["sites"], run["memory"], run["user_report"])
        derived["refusals"] = refuse(trace, run["sites"], run["memory"], run["user_report"])
        result[name] = derived
    return result


def stable(raw):
    """Normalize only ISO packing time, leaving kernel and module identities intact."""
    stable_raw = deepcopy(raw)
    for run in stable_raw["profiles"].values():
        del run["media"]["iso"]
    return stable_raw


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    cli.add_argument("--compare", type=Path)
    cli.add_argument("--images", type=Path)
    args = cli.parse_args()
    raw = json.loads(args.raw.read_bytes())
    summary = audit(raw)
    if args.images:
        elf = runpy.run_path(str(HERE.parent / "PC99-M1-TRANSITION-CENSUS-01/elf.py"))
        inspect_linked = runpy.run_path(str(HERE / "check.py"))["sites"]
        for name, (path, bytes_, _) in elf["profiles"](args.images).items():
            assert raw["profiles"][name]["sites"] == inspect_linked(path, bytes_, elf)
    if args.compare:
        partner = json.loads(args.compare.read_bytes())
        assert summary == audit(partner) and stable(raw) == stable(partner)
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
