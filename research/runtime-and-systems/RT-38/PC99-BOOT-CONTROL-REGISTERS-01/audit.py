"""Independently decode the CPUID and control-register changes in linked boot receipts."""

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
CPUID_BITS = {"smap": 20, "smep": 7}
CR4_BITS = {"smap": 21, "smep": 20}
WP = 1 << 16
STATUS_CPUS = ("rax", "rbx", "rcx", "rdx")
CPUID_MASK = sum(1 << bit for bit in CPUID_BITS.values())


def points(trace, cases):
    text = "\n".join(trace)
    breaks = [int(item) for item in re.findall(r"(?m)^\(0\) Breakpoint (\d+),", text)]
    expected = [1, 2, 3]
    if cases["smap"]:
        expected.append(4)
    expected.append(5)
    if cases["smep"]:
        expected.append(6)
    expected.append(7)
    assert breaks == expected, (breaks, expected)
    stops = list(re.finditer(r"(?m)^\(0\) \[(0x[0-9a-f]+)\] ([0-9a-f]+):([0-9a-f]+) .*?; ([0-9a-f]+)$", text))
    observations = []
    for index, current in enumerate(stops):
        tail = text[current.end():stops[index + 1].start() if index + 1 < len(stops) else None]
        fields = {
            "physical": int(current[1], 16), "ring": int(current[2], 16) & 3,
            "pc": int(current[3], 16), "bytes": current[4],
        }
        for key in ("rip", "r15", *STATUS_CPUS):
            match = re.search(rf"(?m)^{key}: ([a-f0-9_]+)$", tail)
            fields[key] = int(match[1].replace("_", ""), 16)
        for key in ("CR0", "CR3", "CR4", "EFER"):
            match = re.search(rf"(?m)^{key}=0x([a-f0-9]+)", tail)
            fields[key.lower()] = int(match[1], 16)
        flags = re.search(r"(?m)^eflags: 0x([0-9a-f]+):", tail)
        segment = re.search(r"(?m)^cs:0x([0-9a-f]+),", tail)
        assert fields["rip"] == fields["pc"] and int(segment[1], 16) & 3 == fields["ring"]
        fields["zf"] = bool(int(flags[1], 16) & (1 << 6))
        observations.append(fields)
    assert len(observations) == 9 + 2 * sum(cases.values())
    return observations


def site(record, encoded):
    assert record["ring"] == 0
    for name in ("physical", "pc", "bytes"):
        assert record[name] == encoded[name]


def only_changed(before, after, register, mask):
    assert not before[register] & mask
    assert (before[register] ^ after[register]) == mask
    for key in {"cr0", "cr3", "cr4", "efer"} - {register}:
        assert before[key] == after[key]


def check(rows, sites, cases, user):
    wp_before, wp_after, cpuid, cpu_after = rows[:4]
    for observation, point in zip(rows, ("wp", "wp-next", "cpuid", "smap-test"), strict=False):
        site(observation, sites[point])
    assert wp_before["bytes"] == "0f22c0" and wp_before["rax"] == wp_after["cr0"]
    only_changed(wp_before, wp_after, "cr0", WP)
    assert (cpuid["rax"], cpuid["rcx"]) == (7, 0) and cpuid["bytes"] == "0fa2"
    for key in ("cr0", "cr3", "cr4", "efer"):
        assert cpuid[key] == cpu_after[key]
    assert cpu_after["cr0"] & WP
    assert all(not cpu_after["cr4"] & (1 << bit) for bit in CR4_BITS.values())
    hardware = {name: bool(cpu_after["rbx"] & (1 << bit)) for name, bit in CPUID_BITS.items()}
    assert hardware == cases

    offset, writes = 4, {}
    for name, join_name in (("smap", "smep-test"), ("smep", "done")):
        before, after = rows[offset:offset + 2]
        jump = sites[f"{name}-branch"]
        site(before, jump)
        instruction = bytes.fromhex(jump["bytes"])
        assert len(instruction) == 2 and instruction[0] == 0x74
        taken_pc = jump["pc"] + 2 + int.from_bytes(instruction[1:], "little", signed=True)
        assert taken_pc == sites[join_name]["pc"]
        assert before["zf"] is (not hardware[name])
        branch_target = join_name if not hardware[name] else f"{name}-read"
        site(after, sites[branch_target])
        assert after["cr4"] == before["cr4"]
        offset += 2
        mask = 1 << CR4_BITS[name]
        writes[name] = {"wrote": hardware[name], "branch_target": hex(after["pc"]),
                        "cr4_before": hex(before["cr4"]), "cr4_after": hex(after["cr4"])}
        if hardware[name]:
            view_before, view_after = rows[offset:offset + 2]
            site(view_before, sites[f"{name}-write"])
            site(view_after, sites[join_name])
            assert view_before["bytes"] == "0f22e0" and view_before["rax"] == view_after["cr4"]
            assert view_before["cr4"] == before["cr4"]
            only_changed(view_before, view_after, "cr4", mask)
            writes[name]["cr4_after"] = hex(view_after["cr4"])
            offset += 2

    assert offset == len(rows) - 1
    marker = rows[offset]
    assert marker["pc"] == user["rip"] and marker["r15"] == user["r15"] and marker["ring"] == 3
    assert marker["bytes"] == "f390" and marker["cr0"] & WP
    assert all(bool(marker["cr4"] & (1 << CR4_BITS[name])) == hardware[name] for name in cases)
    return {"wp_before": hex(wp_before["cr0"]), "wp_after": hex(wp_after["cr0"]),
            "cpuid_07_0": {key: hex(cpu_after[key]) for key in STATUS_CPUS}, "cr4_writes": writes,
            "user_cr4": hex(marker["cr4"]), "user_wp": True, "user_ring": marker["ring"]}


def controls(rows, sites, cases, user):
    labels = ("linked-bytes", "wrong-leaf", "wrong-cpuid-bit", "wrong-branch",
              "unrelated-wp-bit", "wrong-user-cr4")
    for label in labels:
        bad = deepcopy(rows)
        if label == "linked-bytes":
            bad[0]["bytes"] = "90"
        elif label == "wrong-leaf":
            bad[2]["rax"] = 1
        elif label == "wrong-cpuid-bit":
            bad[3]["rbx"] ^= 1 << CPUID_BITS["smap"]
        elif label == "wrong-branch":
            bad[4]["zf"] = not bad[4]["zf"]
        elif label == "unrelated-wp-bit":
            bad[1]["cr0"] ^= 2
            bad[0]["rax"] ^= 2
        else:
            bad[-1]["cr4"] ^= 1 << CR4_BITS["smep"]
        try:
            check(bad, sites, cases, user)
        except AssertionError:
            continue
        raise AssertionError(f"accepted altered receipt: {label}")
    return labels


def audit(raw):
    assert raw["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert raw["source"]["source_cpuid_feature_bits"] == CPUID_BITS
    assert raw["source"]["source_cr_bits"] == {"CR0_WRITE_PROTECT": 16, "CR4_SMAP": 21, "CR4_SMEP": 20}
    assert set(raw["profiles"]) == set(PLAN["subjects"])
    rows = {}
    for profile, record in raw["profiles"].items():
        assert record["media"] == BOOT["results"][profile]["media"]
        assert set(record["observations"]) == set(PLAN["cpu_rows"])
        user = BOOT["results"][profile]["registers"]
        audited = {}
        for name, observation in record["observations"].items():
            if observation["status"] == "configuration-unavailable":
                assert observation["exit"] and observation["diagnostic"]
                audited[name] = {"status": observation["status"], "exit": observation["exit"]}
                continue
            assert observation["status"] == "observed"
            cases = PLAN["cpu_rows"][name]
            trace = points(observation["trace"], cases)
            audited[name] = check(trace, record["sites"], cases, user)
            audited[name]["rejected_mutations"] = controls(trace, record["sites"], cases, user)
        normalized = {}
        for name, result in audited.items():
            if "cpuid_07_0" not in result:
                continue
            values = result["cpuid_07_0"]
            normalized[name] = [int(values[key], 16) & (~CPUID_MASK if key == "rbx" else -1) for key in STATUS_CPUS]
        assert "baseline" in normalized
        rows[profile] = {"results": audited, "other_cpuid_words_equal": all(
            value == normalized["baseline"] for value in normalized.values())}
    assert rows["upstream-default"] == rows["fastpath-disabled"]
    return rows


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
        recalculate = runpy.run_path(str(HERE / "check.py"))["linked_sites"]
        for name, (path, data, _) in elf["profiles"](args.images).items():
            assert raw["profiles"][name]["sites"] == recalculate(path, data, elf)
    if args.compare:
        other = json.loads(args.compare.read_bytes())
        assert summary == audit(other)
        assert raw == other
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
