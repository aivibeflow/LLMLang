"""Independently record and decode the stock kernel APIC command-store interval."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
ICR = 0xC0000300
SEQUENCE = (0xC500, 0x8500, 0x601)


def decode_window(rows):
    """Decode three destination/command pairs from six consecutive x86-64 stores."""
    assert len(rows) == 6
    for left, right in zip(rows, rows[1:]):
        assert left["address"] + len(bytes.fromhex(left["bytes"])) == right["address"]
    decoded = []
    for index in range(0, len(rows), 2):
        address, command = (bytes.fromhex(row["bytes"]) for row in rows[index:index + 2])
        assert address[:3] == b"\x89\x04\x25" and len(address) == 7
        assert int.from_bytes(address[3:7], "little") == ICR + 0x10
        assert command[:3] == b"\xc7\x04\x25" and len(command) == 11
        assert int.from_bytes(command[3:7], "little") == ICR
        value = int.from_bytes(command[7:11], "little")
        decoded.append({"command": hex(value), "delivery_mode": (value >> 8) & 7,
                        "vector": value & 0xff, "trigger_level": bool(value & 0x8000),
                        "level_asserted": bool(value & 0x4000)})
    assert [int(row["command"], 16) for row in decoded] == list(SEQUENCE)
    return decoded


def linked(kernel):
    """Identify the packaged ELF and extract file-backed objdump command stores."""
    digest = sha256(kernel.read_bytes()).hexdigest()
    assert digest in PROTOCOL["subject"].values()
    output = subprocess.check_output(
        ["/usr/bin/objdump", "-d", "--insn-width=16", "--disassemble=start_boot_aps", kernel], text=True)
    rows = [{"address": int(address, 16), "bytes": "".join(opcode.split()), "assembly": assembly}
            for address, opcode, assembly in re.findall(r"(?m)^\s*([0-9a-f]+):\s+([0-9a-f ]+)\t([^\n]+)", output)]
    last, = [index for index, row in enumerate(rows) if row["assembly"].startswith("movl   $0x601,")]
    window = rows[last - 5:last + 1]
    return {"elf_sha256": digest, "instructions": window, "command_stores": decode_window(window),
            "objdump_sha256": sha256(Path("/usr/bin/objdump").read_bytes()).hexdigest()}


def main():
    """Replay the linked comparison on both exact profile images."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("combined", type=Path)
    cli.add_argument("control", type=Path)
    args = cli.parse_args()
    identities = {name: linked(path) for name, path in (("combined", args.combined),
                                                        ("verification-control", args.control))}
    assert all(row["elf_sha256"] == PROTOCOL["subject"][name] for name, row in identities.items())
    print(json.dumps(identities, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
