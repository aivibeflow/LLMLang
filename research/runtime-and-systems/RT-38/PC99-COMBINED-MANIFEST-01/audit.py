"""Recompute the combined-profile qualifier from exact linked and raw debugger evidence."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
ARCHIVED = json.loads((RT / "X64-PROFILE-COMPOSITION-AUDIT-01/evidence.json").read_bytes())
SMP = json.loads((RT / "PC99-SMP-STARTUP-01/evidence.json").read_bytes())
BOOT = json.loads((RT / "SEL4-X64-BOCHS-BOOT-01/evidence.json").read_bytes())
MARKER = 0x4C4C4D4C50433939


def field(pattern, raw):
    """Parse one numeric debugger value with its exact position."""
    match = re.search(pattern, raw, re.MULTILINE)
    assert match, pattern
    return int(match[1].replace("_", ""), 16)


def observe(state, coarse):
    """Decode recorded stops and their privilege, byte and register evidence."""
    observation = state["observation"]
    media = observation["media"]
    assert media["kernel_sha256"] == state["elf_sha256"]
    expected = BOOT["results"]["upstream-default"]["media"]
    for field_name in ("probe_sha256", "probe_bytes", "loader_script_sha256"):
        assert media[field_name] == expected[field_name]
    raw = observation["raw"]
    targets = observation["targets"]
    linked = state["linked"]
    sparse_exclusions = {"vtd_zero_units", "start_boot_aps", "apic_send_startup_ipi"} if coarse else set()
    assert targets == {"entry": linked["entry"]["physical"], "user_probe": 0x40000A,
                       **{name: facts["virtual"] for name, facts in linked["sites"].items() if name not in sparse_exclusions}}
    events = []
    for index, command in enumerate(raw):
        stop = re.search(r"(?m)^\(([01])\) Breakpoint (\d+), (0x[0-9a-f]+) in ", command["response"])
        if command["command"] != "c" or not stop:
            continue
        cpu, address = int(stop[1]), int(stop[3], 16)
        name, = [name for name in targets if targets[name] == address]
        assert [r["command"] for r in raw[index + 1:index + 5]] == [f"cpu {cpu}", "r", "creg", "sreg"]
        registers, control, segments = [r["response"] for r in raw[index + 2:index + 5]]
        assert re.search(rf"(?m)^CPU{cpu}:", registers), registers
        pattern = rf"^\({cpu}\) \[(0x[0-9a-f]+)\] ([0-9a-f]+):[0-9a-f]+ .*?; ([0-9a-f]+)$"
        instruction = re.search(pattern, command["response"], re.MULTILINE)
        assert instruction, command["response"]
        physical, selector, opcode = int(instruction[1], 16), int(instruction[2], 16), instruction[3]
        assert selector == field(r"^cs:0x([0-9a-f]+),", segments)
        assert address == field(r"^rip: ([0-9a-f_]+)$", registers)
        row = {"name": name, "cpu": cpu, "address": address, "trace_index": index}
        event = {"name": name, "cpu": cpu, "rip": hex(address), "physical": hex(physical),
                 "instruction": opcode, "ring": selector & 3}
        if name == "user_probe":
            assert event["ring"] == 3 and opcode == "f390"
            assert field(r"^r15: ([0-9a-f_]+)$", registers) == MARKER
            event["marker"] = hex(MARKER)
        else:
            site = linked["entry"] if name == "entry" else linked["sites"][name]
            assert event["ring"] == 0 and site["physical"] == physical
            assert site["bytes"].startswith(opcode)
        if name == "entry":
            assert row["cpu"] == 0 and field(r"^rax: ([0-9a-f_]+)$", registers) == 0x36D76289
            assert not field(r"^CR0=0x([0-9a-f]+)", control) & (1 << 31)
        if name in ("vtx_init", "vmxon"):
            event["cr4_vmxe"] = bool(field(r"^CR4=0x([0-9a-f]+)", control) & (1 << 13))
        if name == "vmxon":
            assert event["cr4_vmxe"]
            assert [r["command"] for r in raw[index + 5:index + 7]] == [f"step {cpu} 1", "r"]
            after = raw[index + 6]["response"]
            assert re.search(rf"(?m)^CPU{cpu}:", after)
            event["after_rip"] = hex(field(r"^rip: ([0-9a-f_]+)$", after))
            event["cf_or_zf"] = bool(field(r"^eflags: 0x([0-9a-f]+):", after) & 0x41)
            event["instruction_completed"] = event["after_rip"] == hex(address + len(opcode) // 2)
        if name == "vtd_init_num_iopts":
            event["discovered_remapping_units"] = field(r"^rdi: ([0-9a-f_]+)$", registers) & 0xFFFFFFFF
        events.append((row, event))
    assert [row for row, _ in events] == observation["events"]
    decoded = [event for _, event in events]
    assert decoded and decoded[0]["name"] == "entry"
    if observation["terminal"] == "user-and-ap-observed":
        assert any(event["name"] == "boot_node" and event["cpu"] == 1 for event in decoded)
        assert any(event["name"] == "user_probe" for event in decoded)
    return decoded


def refused(record, digest):
    """Test explicit identity and claim refusals on modified evidence-only inputs."""
    state = record["states"]["combined"]

    def accepts(boundary, image, config, observation, proof):
        """Admit only the exercised boundaries of this exact artifact."""
        if image != state["elf_sha256"] or config != state["configuration_sha256"]:
            return False
        if boundary == "linked":
            return True
        if boundary == "loaded":
            return observation and observation[0]["name"] == "entry" and not proof
        return False

    assert accepts("linked", state["elf_sha256"], state["configuration_sha256"], (), False)
    assert accepts("loaded", state["elf_sha256"], state["configuration_sha256"], digest, False)
    prior_smp = SMP["results"]["smp"]["build"]["sha256"]
    rows = [
        ("other-smp-elf", "loaded", prior_smp, state["configuration_sha256"], digest, False),
        ("verification-config", "loaded", state["elf_sha256"],
         record["states"]["verification-control"]["configuration_sha256"], digest, False),
        ("linked-alone-as-loaded", "loaded", state["elf_sha256"], state["configuration_sha256"], (), False),
    ]
    rows.extend((f"no-{claim}-scope", claim, state["elf_sha256"], state["configuration_sha256"], digest, True)
                for claim in ("guest", "dma", "physical", "proof"))
    assert all(not accepts(*values) for _, *values in rows)
    changed = deepcopy(record)
    changed["source_files"] -= 1
    assert not input_matches(changed)
    trace_refusals = []
    for name, pattern, substitute in (("wrong-loaded-instruction", r"89c7", "90c7"),
                                       ("wrong-stopped-cpu", r"CPU0:", "CPU1:")):
        changed_state = deepcopy(state)
        replay = changed_state["observation"]["raw"]
        entry_stop = changed_state["observation"]["events"][0]["trace_index"]
        affected = entry_stop + (2 if name == "wrong-stopped-cpu" else 0)
        replay[affected]["response"], count = re.subn(pattern, substitute, replay[affected]["response"], count=1)
        assert count == 1
        try:
            observe(changed_state, record["observer"] == "coarse")
        except AssertionError:
            trace_refusals.append(name)
        else:
            raise AssertionError(f"accepted {name}")
    return ["missing-source-file", *[row[0] for row in rows], *trace_refusals]


def input_matches(record):
    """Check pinned provenance before classifying claims."""
    return (record["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
            and record["observer_protocol_sha256"] == sha256((HERE / "observer-protocol.json").read_bytes()).hexdigest()
            and record["source_files"] == 1010
            and record["tools"] == ARCHIVED["configured_combination"]["tool_manifest"])


def audit(record):
    """Recover exact observed startup categories independently of the runner."""
    assert input_matches(record) and set(record["states"]) == set(PROTOCOL["profiles"])
    facts = {}
    for name, state in record["states"].items():
        case = ARCHIVED["configured_combination"]["cases"][PROTOCOL["profiles"][name]]
        assert state["configuration_sha256"] == case["config_sha256"] and state["requested"] == case["requested"]
        assert {key: state["configuration"][key] for key in case["realized"]} == case["realized"]
        assert state["configuration"]["ENABLE_SMP_SUPPORT"]
        sequence = observe(state, record["observer"] == "coarse")
        common = {"boot_node", "init_cpu", "halt", "start_boot_aps", "apic_send_startup_ipi"}
        vt = {"vtx_init", "vmxon", "vtd_init_num_iopts", "vtd_init", "vtd_zero_units"}
        assert set(state["linked"]["sites"]) == common | (vt if name == "combined" else set())
        facts[name] = {"elf_sha256": state["elf_sha256"], "elf_size": state["elf_size"],
                       "configuration_sha256": state["configuration_sha256"], "observed": sequence,
                       "terminal": state["observation"]["terminal"],
                       "apic_events": [line[11:] for line in state["observation"]["apic_log"]]}
    return {"observer": record["observer"], "profiles": facts, "refusals": refused(record, facts["combined"]["observed"])}



def apic_order(log):
    """Recover ordering of the final logged INIT, SIPI and secondary CPU transition."""
    events = []
    for row in log:
        tick, message = re.fullmatch(r"(\d{11})i\[[^]]+\] (.*)", row).groups()
        events.append((int(tick), message))
    last_init = max(i for i, (_, message) in enumerate(events) if message == "Deliver INIT IPI")
    startup = events[last_init:]
    init_tick = startup[0][0]
    sipi, = [tick for tick, message in startup if message == "Deliver Start Up IPI"]
    assert init_tick <= sipi
    return {"init_tick": init_tick, "sipi_tick": sipi, "sipi_minus_init_ticks": sipi - init_tick,
            "events": [{"tick": tick, "message": message} for tick, message in startup]}


def compare_observers(detailed, coarse):
    """Bind both observer variants to exactly the same pre-execution artifact inputs."""
    assert detailed["observer"] == "detailed" and coarse["observer"] == "coarse"
    assert detailed["tools"] == coarse["tools"] and detailed["inspectors"] == coarse["inspectors"]
    comparisons = {}
    for name, state in detailed["states"].items():
        control = coarse["states"][name]
        assert {k: v for k, v in state.items() if k != "observation"} == {
            k: v for k, v in control.items() if k != "observation"}
        left, right = state["observation"], control["observation"]
        for key in ("media", "tools", "observer"):
            assert left[key] == right[key]
        comparisons[name] = {"detailed": apic_order(left["apic_log"]), "coarse": apic_order(right["apic_log"])}
    return comparisons


def repeat(record):
    """Compare artifacts, tool identities and audited state across independent replay runs."""
    projected = deepcopy(record)
    for state in projected["states"].values():
        del state["observation"]["raw"]
        del state["observation"]["events"]
        del state["observation"]["apic_log"]
    return projected


def main():
    """Emit the qualification summary and optionally compare the detached replay."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    parser.add_argument("--compare", type=Path)
    parser.add_argument("--coarse", type=Path)
    args = parser.parse_args()
    record = json.loads(args.raw.read_bytes())
    summary = audit(record)
    if args.compare:
        other = json.loads(args.compare.read_bytes())
        assert summary == audit(other)
        assert repeat(record) == repeat(other)
    if args.coarse:
        coarse = json.loads(args.coarse.read_bytes())
        summary["coarse_control"] = audit(coarse)
        summary["observer_comparison"] = compare_observers(record, coarse)
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
