"""Independently check PAT source masks, loaded instructions and normal observations."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BOOT = json.loads((RT / "SEL4-X64-BOCHS-BOOT-01/evidence.json").read_bytes())
MASK32 = (1 << 32) - 1
MASK64 = (1 << 64) - 1


def canonical(keep, bits):
    return keep & ~bits & MASK64, bits


def reference(initial, field_width, interval, settings):
    field = (1 << field_width) - 1
    for slot, row in settings.items():
        position = int(slot) * interval
        assert 0 <= row["value"] <= field
        initial = (initial & ~(field << position)) | (row["value"] << position)
    return initial


def linked_formula(view):
    routine = view["routine"]
    sites = view["sites"]
    assert sites["cpuid"]["bytes"] == "0fa2"
    assert sites["cpuid-next"]["bytes"] == "81e200000100"
    assert sites["low"]["bytes"] == sites["high"]["bytes"] == "0f32"
    assert sites["low-next"]["bytes"] == "89c6"
    assert sites["present"]["bytes"] == "b977020000"
    assert sites["absent"]["bytes"] == "31c0"
    assert sites["write"]["bytes"] == "0f30"
    assert sites["write-next"]["bytes"] == "b801000000"
    high, = [index for index, row in enumerate(routine) if row["pc"] == sites["high"]["pc"]]
    write, = [index for index, row in enumerate(routine) if row["pc"] == sites["write"]["pc"]]
    operations = [bytes.fromhex(row["bytes"]) for row in routine[high + 1:write]]
    upper_and, save_low, upper_or, lower_and, left, lower_or, combine, right = operations
    assert upper_and[:2] == b"\x83\xe2" and len(upper_and) == 3
    assert upper_or[:2] == b"\x83\xca" and len(upper_or) == 3
    assert lower_and[0] == 0x25 and lower_or[0] == 0x0d and len(lower_and) == len(lower_or) == 5
    assert save_low.hex() == "89f0" and combine.hex() == "4809d0"
    assert left.hex() == "48c1e220" and right.hex() == "48c1ea20"
    assert [row["bytes"] for row in routine[write + 2:write + 4]] == ["5b", "c3"]
    absent, = [index for index, row in enumerate(routine) if row["pc"] == sites["absent"]["pc"]]
    assert [row["bytes"] for row in routine[absent + 1:absent + 3]] == ["5b", "c3"]
    high_mask = int.from_bytes(upper_and[2:], "little", signed=True) & MASK32
    high_bits = int.from_bytes(upper_or[2:], "little", signed=True) & MASK32
    return ((high_mask << 32) | int.from_bytes(lower_and[1:], "little"),
            (high_bits << 32) | int.from_bytes(lower_or[1:], "little"))


def formula_controls(view, static):
    width, spacing, slots = static["field_width"], static["field_interval"], static["settings"]
    assert (width, spacing, static["msr"], static["cpuid_bit"]) == (3, 8, 0x277, 16)
    assert set(slots) == {"0", "1", "2", "3", "4"}
    cleared = sum(((1 << width) - 1) << (int(slot) * spacing) for slot in slots)
    source = canonical(MASK64 ^ cleared, reference(0, width, spacing, slots))
    machine = linked_formula(view)
    assert source == canonical(*machine)
    for initial in (0, MASK64, *(1 << index for index in range(64))):
        assert reference(initial, width, spacing, slots) == ((initial & machine[0]) | machine[1])

    stale = deepcopy(view)
    or_op, = [row for row in stale["routine"] if row["bytes"] == "0d06040700"]
    or_op["bytes"] = "0d06040600"
    assert source != canonical(*linked_formula(stale))
    stale = deepcopy(view)
    high_mask, = [row for row in stale["routine"] if row["bytes"] == "83e2f8"]
    high_mask["bytes"] = "83e2f0"
    assert source != canonical(*linked_formula(stale))
    return {
        "canonical_keep_mask": f"0x{source[0]:016x}", "replace_mask": f"0x{cleared:016x}",
        "set_bits": f"0x{source[1]:016x}", "raw_linked_and": f"0x{machine[0]:016x}",
        "raw_linked_or": f"0x{machine[1]:016x}", "independent_basis_inputs": 66,
        "rejected_controls": ["wrong-slot-constant", "wrong-preservation-bit"],
    }


def records(trace, present):
    text = "\n".join(trace)
    stops = [int(num) for num in re.findall(r"(?m)^\(0\) Breakpoint (\d+),", text)]
    assert stops == (list(range(1, 8)) if present else [1, 2, 6]), stops
    printed = list(re.finditer(r"(?m)^\(0\) \[(0x[0-9a-f]+)\] ([0-9a-f]+):([0-9a-f]+) .*?; ([0-9a-f]+)$", text))
    result = []
    for index, point in enumerate(printed):
        block = text[point.end():printed[index + 1].start() if index + 1 < len(printed) else None]
        row = {"physical": int(point[1], 16), "ring": int(point[2], 16) & 3,
               "pc": int(point[3], 16), "bytes": point[4]}
        for register in ("rip", "rax", "rbx", "rcx", "rdx", "r15"):
            matched = re.search(rf"(?m)^{register}: ([0-9a-f_]+)$", block)
            row[register] = int(matched[1].replace("_", ""), 16)
        flags = re.search(r"(?m)^eflags: 0x([0-9a-f]+):", block)
        row["zf"] = bool(int(flags[1], 16) & 0x40)
        assert row["pc"] == row["rip"]
        saved = re.search(r"(?m)^pat = 0x([a-f0-9]+)$", block)
        if saved:
            row["saved_pat"] = int(saved[1], 16)
        result.append(row)
    assert len(result) == (12 if present else 5)
    return result


def site(row, expected):
    assert row["ring"] == 0
    assert all(row[key] == expected[key] for key in ("physical", "pc", "bytes"))


def value(row):
    return ((row["rdx"] & MASK32) << 32) | (row["rax"] & MASK32)


def observed(rows, view, static, user, present):
    sites = view["sites"]
    cpuid, result, branch, successor = rows[:4]
    for row, name in zip(rows, ("cpuid", "cpuid-next", "branch", "present" if present else "absent"), strict=False):
        site(row, sites[name])
    assert (cpuid["rax"], cpuid["rcx"]) == (1, 0)
    assert bool(result["rdx"] & (1 << static["cpuid_bit"])) is present
    assert branch["zf"] is not present
    jump = bytes.fromhex(branch["bytes"])
    assert len(jump) == 2 and jump[0] == 0x74
    target = branch["pc"] + len(jump) + int.from_bytes(jump[1:], "little", signed=True)
    assert sites["absent"]["pc"] == target
    assert successor["pc"] == (branch["pc"] + len(jump) if present else target)

    return_index = 10 if present else 4
    returned = rows[return_index]
    site(returned, view["caller_return"])
    assert returned["rax"] == int(present)
    info = {"cpuid_leaf_1_edx": f"0x{result['rdx']:08x}", "branch_target": hex(successor["pc"]),
            "kernel_return": returned["rax"], "reached_pat_reads": 2 if present else 0,
            "reached_pat_writes": int(present)}
    if not present:
        return info

    low, low_next, high, high_next, write, write_next = rows[4:10]
    for row, name in zip(rows[4:10], ("low", "low-next", "high", "high-next", "write", "write-next"), strict=True):
        site(row, sites[name])
    for row in (low, high, write):
        assert row["rcx"] == static["msr"]
    old = low["saved_pat"]
    assert old == value(low_next) == value(high_next)
    expected = reference(old, static["field_width"], static["field_interval"], static["settings"])
    final = rows[-1]
    assert value(write) == expected == write_next["saved_pat"] == final["saved_pat"]
    assert final["pc"] == user["rip"] and final["r15"] == user["r15"] and final["ring"] == 3
    info.update(old=f"0x{old:016x}", new=f"0x{expected:016x}", user_ring=3,
                changed=f"0x{old ^ expected:016x}")
    return info


def altered_receipts(rows, view, static, user, present):
    labels = ["wrong-loaded-site", "wrong-leaf", "wrong-feature", "wrong-return"]
    if present:
        labels += ["wrong-msr", "different-read-snapshots", "wrong-write-operand", "wrong-observed-pat"]
    for label in labels:
        changed = deepcopy(rows)
        if label == "wrong-loaded-site":
            changed[0]["physical"] += 1
        elif label == "wrong-leaf":
            changed[0]["rax"] = 0
        elif label == "wrong-feature":
            changed[1]["rdx"] ^= 1 << static["cpuid_bit"]
        elif label == "wrong-return":
            changed[10 if present else 4]["rax"] ^= 1
        elif label == "wrong-msr":
            changed[4]["rcx"] += 1
        elif label == "different-read-snapshots":
            changed[7]["rdx"] ^= 1
        elif label == "wrong-write-operand":
            changed[8]["rdx"] ^= 1
        else:
            changed[9]["saved_pat"] ^= 1
        try:
            observed(changed, view, static, user, present)
        except AssertionError:
            continue
        raise AssertionError(f"accepted altered receipt: {label}")
    return labels


def audit(raw):
    assert raw["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert set(raw["profiles"]) == set(PLAN["subjects"])
    summary = {}
    for name, profile in raw["profiles"].items():
        assert profile["media"] == BOOT["results"][name]["media"]
        user = BOOT["results"][name]["registers"]
        static, view = raw["source"], profile["linked"]
        formula = formula_controls(view, static)
        observations = {}
        for label, item in profile["observations"].items():
            if item["status"] == "unavailable":
                assert item["diagnostic"]
                observations[label] = {"status": "unavailable", "exit": item["exit"]}
                continue
            assert item["status"] == "observed", item
            present = label == "baseline"
            trace = records(item["trace"], present)
            result = observed(trace, view, static, user, present)
            result["rejected_controls"] = altered_receipts(trace, view, static, user, present)
            observations[label] = result
        assert "old" in observations["baseline"]
        summary[name] = {"formula": formula, "observations": observations}
    assert summary["upstream-default"] == summary["fastpath-disabled"]
    return summary


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    cli.add_argument("--images", type=Path)
    cli.add_argument("--compare", type=Path)
    args = cli.parse_args()
    raw = json.loads(args.raw.read_bytes())
    summary = audit(raw)
    if args.images:
        elf = runpy.run_path(str(RT / "PC99-M1-TRANSITION-CENSUS-01/elf.py"))
        extract = runpy.run_path(str(HERE / "check.py"))["linked"]
        for name, (path, data, _) in elf["profiles"](args.images).items():
            assert raw["profiles"][name]["linked"] == extract(path, data, elf)
    if args.compare:
        comparison = json.loads(args.compare.read_bytes())
        assert summary == audit(comparison) and raw == comparison
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
