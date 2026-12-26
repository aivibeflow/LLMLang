"""Independently classify APIC receiver order and the exact inert endpoint."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re

from linked import PROTOCOL, decode_window

HERE = Path(__file__).resolve().parent
FIRMWARE_VECTOR = 0x9F00
KERNEL_VECTOR = 0x100
START = re.compile(r"CPU 1 started up at ([0-9A-F]+):00000000 by APIC")
SITES = {"ap-one-stop": "start_boot_aps", "vtd-one-stop": "vtd_zero_units",
         "vmxon-stop": "vmxon", "vmxon-step": "vmxon"}


def events(raw):
    """Recover the kernel's final APIC receiver episode separately from BIOS startup."""
    observed = []
    for line in raw:
        match = re.fullmatch(r"(\d{11})i\[(APIC1 |CPU1  )\] (.*)", line)
        assert match, line
        observed.append((int(match[1]), match[3]))
    assert observed == sorted(observed, key=lambda row: row[0])
    first, *_, last = [index for index, (_, message) in enumerate(observed) if message == "Deliver INIT IPI"]
    assert first < last
    baseline = observed[first:last]
    assert any(START.fullmatch(message) and int(START.fullmatch(message)[1], 16) == FIRMWARE_VECTOR
               for _, message in baseline), baseline
    kernel = observed[last:]
    init_tick = kernel[0][0]
    sipi_index, = [i for i, (_, msg) in enumerate(kernel) if msg == "Deliver Start Up IPI"]
    sipi_tick = kernel[sipi_index][0]
    reset_index, = [i for i, (_, msg) in enumerate(kernel) if msg == "cpu software reset"]
    wait_index, = [i for i, (_, msg) in enumerate(kernel) if "Halting until SIPI" in msg]
    accepted = [(i, int(START.fullmatch(msg)[1], 16)) for i, (_, msg) in enumerate(kernel) if START.fullmatch(msg)]
    refused_before_reset = any("but was not halted at that time" in msg for _, msg in kernel)
    if accepted:
        accepted_index, vector = accepted[0]
        assert len(accepted) == 1 and not refused_before_reset
        assert 0 < reset_index < wait_index < sipi_index < accepted_index
        assert vector == KERNEL_VECTOR
    elif refused_before_reset:
        assert 0 < sipi_index < reset_index < wait_index
    return {"init_tick": init_tick, "sipi_tick": sipi_tick, "sipi_minus_init_ticks": sipi_tick - init_tick,
            "reset_precedes_sipi": reset_index < sipi_index, "wait_precedes_sipi": wait_index < sipi_index,
            "kernel_trampoline_accepted": bool(accepted), "sipi_before_halt": refused_before_reset}


def stop(raw):
    """Read a stopped CPU address and instruction from the Bochs debugger text."""
    hit = re.search(r"(?m)^\(0\) Breakpoint \d+, (0x[0-9a-f]+) in ", raw)
    if not hit:
        return None
    found = re.search(r"(?m)^\(0\) \[(0x[0-9a-f]+)\] ([0-9a-f]+):([0-9a-f]+) .*?; ([0-9a-f]+)$", raw)
    assert found, raw
    physical, selector, rip = [int(found[i], 16) for i in (1, 2, 3)]
    assert rip == int(hit[1], 16)
    return {"physical": physical, "rip": rip, "ring": selector & 3, "instruction": found[4]}


def execution(run, linked):
    """Enforce the observer's prescribed actions and reconstruct positive state evidence."""
    raw = run["debugger"]
    mode = run["mode"]
    assert run["debugger_flag"] == (mode != "passive")
    state = {"terminal": run["terminal"], "prior_breakpoint_reached": False, "user_marker": None,
             "stepped_vmxon": False}
    if mode == "passive":
        assert not raw and run["preliminary"] is None and state["terminal"] != "user-endpoint"
        return state
    site = linked["sites"].get(SITES.get(mode))
    assert site == run["preliminary"]
    marker = int(PROTOCOL["boot"]["user_rip"], 16)
    commands = [line["command"] for line in raw]
    prefix = [f"lbreak {marker:#x}"]
    if site:
        prefix.insert(0, f"lbreak {site['virtual']:#x}")
    assert commands[:len(prefix)] == prefix
    continuations = [line for line in raw if line["command"] == "c"]
    assert 1 <= len(continuations) <= (2 if site else 1)
    observed = [stop(line["response"]) for line in continuations]
    remainder = commands[len(prefix):]
    if site and observed[0] and observed[0]["rip"] == site["virtual"]:
        first = observed.pop(0)
        assert first["physical"] == site["physical"] and first["ring"] == 0
        assert site["bytes"].startswith(first["instruction"])
        state["prior_breakpoint_reached"] = True
        if mode == "vmxon-step":
            assert remainder[:3] == ["c", "del 1", "step 0 1"]
            stepped, = [row["response"] for row in raw if row["command"] == "step 0 1"]
            next_pc = site["virtual"] + len(bytes.fromhex(first["instruction"]))
            assert re.search(rf"(?m)^\(0\) .*:{next_pc:016x} .*; 0f92c0$", stepped), stepped
            state["stepped_vmxon"] = True
        elif mode == "vmxon-stop":
            assert remainder[:3] == ["c", "del 1", "c"]
        else:
            assert remainder[:2] == ["c", "c"]
    assert len(observed) == 1
    last = observed[0]
    expected = ["c"]
    if state["prior_breakpoint_reached"]:
        if mode in ("vmxon-stop", "vmxon-step"):
            expected.append("del 1")
        if mode == "vmxon-step":
            expected.append("step 0 1")
        expected.append("c")
    if last:
        assert last["rip"] == marker and last["ring"] == 3 and last["instruction"] == "f390"
        assert state["terminal"] == "user-endpoint"
        expected += ["r"]
        assert raw[-1]["command"] == "r"
        marker_value = re.search(r"(?m)^r15: ([0-9a-f_]+)$", raw[-1]["response"])
        assert marker_value and int(marker_value[1].replace("_", ""), 16) == int(PROTOCOL["boot"]["user_marker"], 16)
        state["user_marker"] = PROTOCOL["boot"]["user_marker"]
    else:
        assert state["terminal"] in ("wall-timeout", "emulator-exit")
    assert remainder == expected, remainder
    return state


def inspect(record, subjects, linked, pairs, repeats):
    """Check repetitions, common media and raw observer claims."""
    actual = set()
    results = {}
    media = {}
    for row in record["runs"]:
        name, mode, repeat = row["profile"], row["mode"], row["repeat"]
        image = row["media"]
        assert image["kernel_sha256"] == subjects[name]["elf_sha256"]
        assert image == media.setdefault(name, image)
        assert (name, mode, repeat) not in actual
        actual.add((name, mode, repeat))
        assert any("Jumping to kernel" in line for line in row["serial"])
        assert mode in pairs[name] and repeat in range(repeats)
        info = events(row["apic_log"]) | execution(row, linked[name])
        results.setdefault(f"{name}/{mode}", []).append({"repeat": repeat, **info})
    assert actual == {(name, mode, i) for name, modes in pairs.items() for mode in modes for i in range(repeats)}
    return results, media


def refuse(run, linked, passive):
    """Refuse impossible observer claims and cross-vector attribution."""
    cases = []
    changed = deepcopy(run)
    changed["apic_log"] = [line.replace("at 0100:", "at 9F00:") for line in changed["apic_log"]]
    cases.append(("bios-vector-as-kernel-start", events, (changed["apic_log"],)))
    changed = deepcopy(run)
    line = changed["apic_log"].pop()
    changed["apic_log"].insert(-1, line)
    cases.append(("kernel-vector-before-sipi", events, (changed["apic_log"],)))
    changed = deepcopy(run)
    for row in changed["debugger"]:
        row["response"] = row["response"].replace("4c4c4d4c_50433939", "4c4c4d4c_50433938")
    cases.append(("wrong-user-marker", execution, (changed, linked)))
    changed = deepcopy(passive)
    changed["terminal"] = "user-endpoint"
    cases.append(("passive-as-user-endpoint", execution, (changed, linked)))
    rejected = []
    for name, test, arguments in cases:
        try:
            test(*arguments)
        except AssertionError:
            rejected.append(name)
        else:
            raise AssertionError(f"accepted {name}")
    return rejected


def main():
    """Emit checked counts, chronology and outcomes from the raw observations."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    cli.add_argument("--step", type=Path, default=HERE / "step-observation.json")
    args = cli.parse_args()
    initial = json.loads(args.raw.read_bytes())
    followup = json.loads(args.step.read_bytes())
    boundary = json.loads((HERE / "linked-apic.json").read_bytes())
    protocol_sha = sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    step_file = (HERE / "step-protocol.json").read_bytes()
    assert initial["protocol_sha256"] == followup["protocol_sha256"] == protocol_sha
    assert followup["step_protocol_sha256"] == sha256(step_file).hexdigest()
    assert initial["emulator_tools"] == followup["emulator_tools"]
    subjects = initial["subjects"]
    assert initial["source_files"] == 1010
    assert {name: artifact["elf_sha256"] for name, artifact in subjects.items()} == PROTOCOL["subject"]
    for name, row in boundary.items():
        assert row["elf_sha256"] == PROTOCOL["subject"][name]
        assert decode_window(row["instructions"]) == row["command_stores"]
    linked = {name: artifact["linked"] for name, artifact in subjects.items()}
    core, core_media = inspect(initial, subjects, linked, PROTOCOL["modes"], PROTOCOL["repeats"])
    plan = json.loads(step_file)
    steps, step_media = inspect(followup, subjects, linked, {"combined": plan["modes"]}, plan["repeats"])
    assert step_media["combined"] == core_media["combined"]
    positive = next(r for r in initial["runs"] if r["profile"] == "combined" and r["mode"] == "user-only")
    passive = next(r for r in initial["runs"] if r["profile"] == "combined" and r["mode"] == "passive")
    rejected = refuse(positive, linked["combined"], passive)
    print(json.dumps({"media": core_media, "runs": core | steps, "refused": rejected}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
