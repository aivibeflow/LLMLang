"""Extract one linked ELF entry and check its relative branch and relocation closure."""

from hashlib import sha256
import re
import struct
import subprocess


def identity(data):
    """Return the exact content identity of a file or loaded byte slice."""
    return sha256(data).hexdigest()


def elf(path):
    """Read ELF64 program headers, dynamic symbol and relocation records independently of objdump."""
    raw = path.read_bytes()
    ident, kind, machine, _, _, phoff, shoff, _, _, phsize, phcount, shsize, shcount, strings = struct.unpack_from(
        "<16sHHIQQQIHHHHHH", raw)
    assert ident[:7] == b"\x7fELF\x02\x01\x01" and kind == 3 and machine == 62
    programs = [struct.unpack_from("<IIQQQQQQ", raw, phoff + i * phsize) for i in range(phcount)]
    sections = [struct.unpack_from("<IIQQQQIIQQ", raw, shoff + i * shsize) for i in range(shcount)]

    def text(start, end):
        """Decode a terminated ELF section or dynamic symbol name."""
        return raw[start:raw.index(0, start, end)].decode()

    def section_name(section):
        """Look up a section name in the section-name table."""
        names, extent = sections[strings][4:6]
        return text(names + section[0], names + extent)

    symbols = []
    relocations = []
    for section in sections:
        _, typ, _, _, offset, size, link, _, _, width = section
        assert typ != 9 or not size
        if typ == 11:
            arena, end = sections[link][4:6]
            for position in range(offset, offset + size, width):
                name, info, _, index, address, ext = struct.unpack_from("<IBBHQQ", raw, position)
                if name and text(arena + name, arena + end) == "llmlang_c_probe":
                    symbols.append((info, index, address, ext))
        if typ == 4:
            assert width == 24
            for position in range(offset, offset + size, width):
                address, bits, addend = struct.unpack_from("<QQq", raw, position)
                relocations.append((section_name(section), address, bits & 0xffffffff, bits >> 32, addend, position))
    (info, section_index, address, ext), = symbols
    assert info & 15 == 2 and info >> 4 == 1 and sections[section_index][2] & 4
    segment, = [ph for ph in programs if ph[0] == 1 and ph[1] & 1
                and ph[3] <= address and address + ext <= ph[3] + ph[5]]
    offset = segment[2] + (address - segment[3])
    assert all(not address <= item[1] < address + ext for item in relocations)
    loaded = raw[offset:offset + ext]
    return {"artifact": identity(raw), "entry": address, "extent": ext, "offset": offset,
            "entry_bytes": loaded.hex(), "entry_sha256": identity(loaded),
            "load_segments": [ph for ph in programs if ph[0] == 1], "relocations": relocations}


def decode(path, objdump, meta):
    """Check every decoded byte and prove the observed direct target closure is internal."""
    text = subprocess.check_output([str(objdump), "-d", "-w", "--disassemble=llmlang_c_probe", str(path)], text=True)
    extracted = bytes.fromhex(meta["entry_bytes"])
    result = {}
    for line in text.splitlines():
        match = re.match(r"^\s*([a-f0-9]+):\s*((?:[a-f0-9]{2} +)+)\s*([^\s]+)(?:\s+(.*))?$", line)
        if not match:
            continue
        pc, raw, name, args = match.groups()
        address = int(pc, 16)
        width = len(bytes.fromhex(raw))
        offset = address - meta["entry"]
        assert offset >= 0 and extracted[offset:offset + width] == bytes.fromhex(raw)
        assert name in {"test", "je", "mov", "and", "lea", "xor", "nopl", "movzbl", "cmp", "setne",
                        "add", "inc", "jne", "sub", "jae", "jmp", "jb", "xchg", "ret"}
        assert "%rip" not in (args or "")
        branch = int(args.split()[0], 16) if name.startswith("j") else None
        fall = address + width
        successors = [] if name == "ret" else [branch] if name == "jmp" else (
            [fall, branch] if branch is not None else [fall])
        assert address not in result
        result[address] = {"bytes": raw.strip(), "opcode": name, "operands": args, "successors": successors}
    assert sum(len(bytes.fromhex(row["bytes"])) for row in result.values()) == meta["extent"]
    known, work = set(), [meta["entry"]]
    while work:
        address = work.pop()
        if address not in known:
            known.add(address)
            work.extend(result[address]["successors"])
    assert sorted(known) == sorted(result)
    assert sum(row["opcode"] == "ret" for row in result.values()) == 1
    return result
