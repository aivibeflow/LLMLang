"""Decode exact file-backed x86-64 instructions from the stock PC99 ELF subjects."""

from hashlib import sha256
import json
from pathlib import Path
import re
import struct
import subprocess

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())


def sha(raw):
    """Identify immutable consumed bytes."""
    return sha256(raw).hexdigest()


def profiles(images):
    """Check study input digests and return both exact stock images."""
    assert all(sha((RT / name).read_bytes()) == digest for name, digest in PROTOCOL["inputs"].items())
    build_receipt = json.loads((RT / "SEL4-X64-BUILD-SCOPE-01/evidence.json").read_bytes())
    result = {}
    for name in PROTOCOL["profiles"]:
        path = images / f"{name}.elf"
        data = path.read_bytes()
        pinned = build_receipt["profiles"][name]
        assert sha(data) == pinned["elf_sha256"] and len(data) == pinned["elf_bytes"]
        result[name] = (path, data, pinned)
    return result


def loads(data):
    """Read the ELF64 load mappings and bind them to file length."""
    ident, kind, arch, _, entry, table, _, _, _, size, count, *_ = struct.unpack_from("<16sHHIQQQIHHHHHH", data)
    assert ident[:7] == b"\x7fELF\x02\x01\x01" and (kind, arch, size, count) == (2, 62, 56, 3)
    rows = []
    for i in range(count):
        typ, flags, offset, virtual, physical, filesz, memsz, _ = struct.unpack_from("<IIQQQQQQ", data, table + i * size)
        assert (typ, flags) == (1, 7) and offset + filesz <= len(data) and filesz <= memsz
        rows.append({"offset": offset, "virtual": virtual, "physical": physical, "file_bytes": filesz,
                     "memory_bytes": memsz})
    assert rows[0]["virtual"] <= entry < rows[0]["virtual"] + rows[0]["file_bytes"]
    return rows


def mapped(data, segments, virtual, size):
    """Return the instruction bytes and physical address for one exact linked PC."""
    candidates = [row for row in segments if row["virtual"] <= virtual
                  and virtual + size <= row["virtual"] + row["file_bytes"]]
    if not candidates:
        return None
    row, = candidates
    delta = virtual - row["virtual"]
    start = row["offset"] + delta
    return row["physical"] + delta, data[start:start + size]


def disassemble(path, switches):
    """Parse GNU disassembly with one complete encoding per line."""
    output = subprocess.check_output(
        ["/usr/bin/objdump", "-d", "-M", "intel", "--insn-width=16", *switches, path], text=True)
    section = None
    for line in output.splitlines():
        if line.startswith("Disassembly of section "):
            section = line.removeprefix("Disassembly of section ").removesuffix(":")
        match = re.match(r"\s*([0-9a-f]+):\s+((?:[0-9a-f]{2}(?: |$))+)\s+([^\s].*)$", line)
        if match:
            assert section
            yield section, int(match[1], 16), bytes.fromhex(match[2]), match[3]
