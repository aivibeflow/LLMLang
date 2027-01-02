"""Independently check the recorded PC99 AP opcodes, linked targets and observed effects."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import struct

HERE = Path(__file__).resolve().parent


def constant_at(raw, linked, observed):
    """Map an observed virtual address through the exact ELF program headers."""
    phoff, = struct.unpack_from("<Q", raw, 32)
    entry_bytes, count = struct.unpack_from("<HH", raw, 54)
    assert entry_bytes == 56
    opcode = bytes.fromhex(observed["bytes"])
    address = observed["address"]
    matches = []
    for number in range(count):
        ptype, _, offset, virt, phys, files, _, _ = struct.unpack_from("<II6Q", raw, phoff + number * entry_bytes)
        if ptype == 1 and virt <= address and address + len(opcode) <= virt + files:
            delta = address - virt
            matches.append((phys + delta, raw[offset + delta:offset + delta + len(opcode)]))
    assert len(matches) == 1 and matches[0] == (observed["physical"], opcode)
    assert linked["address"] == address and linked["bytes"] == observed["bytes"]


def main():
    """Derive exact PC-relative targets from loaded opcodes without the disassembler."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--smp-elf", type=Path)
    args = parser.parse_args()
    evidence = json.loads((HERE / "evidence.json").read_text())
    control = evidence["results"]["control"]
    smp = evidence["results"]["smp"]
    expected_delta = {
        key: [value, smp["build"]["generated_config"][key]]
        for key, value in control["build"]["generated_config"].items()
        if value != smp["build"]["generated_config"][key]
    }
    assert expected_delta == evidence["configs_delta"] == {
        "MAX_NUM_NODES": ["1", "2"], "ENABLE_SMP_SUPPORT": [False, True]}
    assert control["media"]["probe_sha256"] == smp["media"]["probe_sha256"]
    assert len(control["observation"]["serial_nodes"]) == 1
    assert control["observation"]["serial_nodes"] == smp["observation"]["serial_nodes"][:1]
    assert smp["observation"]["serial_nodes"][-1] == {"apic_id": 1, "node": 1}
    control_probe, = control["observation"]["stops"]
    smp_aps = [row for row in smp["observation"]["stops"] if row["cpu"] == 1]
    smp_probe, = [row for row in smp["observation"]["stops"] if row["cpu"] == 0]
    for probe in (control_probe, smp_probe):
        assert probe["name"] == "user_probe" and probe["address"] == 0x40000A
        assert probe["selector"] & 3 == 3 and probe["bytes"] == "f390"
        assert probe["r15"] == int.from_bytes(b"LLMLPC99", "big")
    entry, exchange, jump = smp_aps
    assert [row["name"] for row in smp_aps] == ["ap_entry", "ap_clh_exchange", "ap_schedule_call"]
    assert all(row["selector"] & 3 == 0 for row in smp_aps)
    symbols = smp["linked"]["symbols"]
    assert entry["address"] == symbols["boot_node"]
    op, call = bytes.fromhex(exchange["bytes"]), bytes.fromhex(jump["bytes"])
    assert len(op) == 7 and op[:3] == b"\x48\x87\x05"
    assert len(call) == 5 and call[0] == 0xE8
    exchange_target = exchange["address"] + len(op) + int.from_bytes(op[3:], "little", signed=True)
    schedule_target = jump["address"] + len(call) + int.from_bytes(call[1:], "little", signed=True)
    assert exchange_target - symbols["big_kernel_lock"] == 0x140
    assert schedule_target == symbols["schedule"]
    if args.smp_elf:
        raw = args.smp_elf.read_bytes()
        assert sha256(raw).hexdigest() == smp["build"]["sha256"]
        for row, linked in ((entry, smp["linked"]["disassembled_ap"][0]),
                            (exchange, smp["linked"]["exchange"]), (jump, smp["linked"]["schedule_call"])):
            constant_at(raw, linked, row)
    print(json.dumps({"exchange_target": hex(exchange_target), "schedule_target": hex(schedule_target),
                      "ap_stops": len(smp_aps), "ring3_stops": 2,
                      "verified_elf_file_bytes": bool(args.smp_elf)}, sort_keys=True))


if __name__ == "__main__":
    main()
