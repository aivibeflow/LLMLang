"""Observe the complete admitted I64 input-read prefix of each exact T41 O3 export."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
from itertools import product
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIOR = HERE.parent / "T41-CHECKED-ARRAY-SUM-01"
T50 = HERE.parent / "T50-LINKED-COPY-01"
sys.path.insert(0, str(T50))
import trace as native

FIELDS = ("tag", "total", "index")
PROGRAM = re.compile(r"\s*([0-9a-f]+):\s*((?:[0-9a-f]{2}[ \t]+)+)([a-z][a-z0-9.]*)\s*(.*?)\s*$")


def digest(data):
    """Bind exact source, ELF or observation bytes."""
    return sha256(data).hexdigest()


def load_entry(path, objdump, symbol):
    """Extract all bytes of a named ELF function and validate its disassembly partition."""
    raw = path.read_bytes()
    ident, kind, machine, _, _, phoff, shoff, _, _, phwidth, phcount, shwidth, shcount, _ = struct.unpack_from(
        "<16sHHIQQQIHHHHHH", raw)
    assert ident[:7] == b"\x7fELF\x02\x01\x01" and kind == 3 and machine == 62
    programs = [struct.unpack_from("<IIQQQQQQ", raw, phoff + i * phwidth) for i in range(phcount)]
    sections = [struct.unpack_from("<IIQQQQIIQQ", raw, shoff + i * shwidth) for i in range(shcount)]
    matches, relocations = [], []
    for _, typ, _, _, offset, size, link, _, _, width in sections:
        if typ == 11:
            strings = sections[link][4]
            for position in range(offset, offset + size, width):
                name, info, _, _, addr, extent = struct.unpack_from("<IBBHQQ", raw, position)
                start = strings + name
                if info & 15 == 2 and raw[start:raw.index(0, start)] == symbol.encode():
                    matches.append((addr, extent))
        if typ == 4:
            relocations.extend(struct.unpack_from("<Q", raw, position)[0]
                               for position in range(offset, offset + size, width))
    (address, extent), = matches
    segment, = (row for row in programs if row[0] == 1 and row[1] & 1
                and row[3] <= address and address + extent <= row[3] + row[5])
    offset = segment[2] + address - segment[3]
    code = raw[offset:offset + extent]
    assert all(not address <= item < address + extent for item in relocations)
    assembly = subprocess.check_output([str(objdump), "-d", "--insn-width=15",
                                        f"--disassemble={symbol}", str(path)], text=True)
    listing = {}
    cursor = address
    for line in assembly.splitlines():
        if not (match := PROGRAM.fullmatch(line)):
            continue
        pc, encoded, operation, operands = match.groups()
        pc = int(pc, 16)
        data = bytes.fromhex(encoded)
        assert pc == cursor and raw[offset + pc - address:offset + pc - address + len(data)] == data
        cursor += len(data)
        listing[pc] = {"bytes": data.hex(" "), "opcode": operation, "operands": operands}
    assert cursor == address + extent
    load_sites = [pc for pc, row in listing.items() if row["opcode"] == "mov" and "(" in row["operands"]]
    assert len(load_sites) == 2
    for row in listing.values():
        if row["opcode"].startswith("j"):
            assert int(row["operands"].split()[0], 16) in listing
    return code, address, listing


def execute(observer, path, symbol, code, entry, listing, values, expected_reads):
    """Trace only the fixture's child and require each executed load to be exactly the next I64."""
    child = subprocess.Popen([str(observer), str(path), symbol, *map(str, values)],
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        native.trapped(child.pid)
        initial = native.registers(child.pid)
        assert initial.rsi == len(values) and initial.rdi % 8 == 0
        base = initial.rax - entry
        native.ptrace(9, child.pid)
        native.trapped(child.pid)
        state = native.registers(child.pid)
        assert state.rip == initial.rax and state.rsp + 8 == initial.rsp
        loaded = b"".join((native.ptrace(2, child.pid, state.rip + offset) & native.MASK).to_bytes(8, "little")
                          for offset in range(0, len(code), 8))
        assert loaded[:len(code)] == code
        return_address = native.ptrace(2, child.pid, state.rsp) & native.MASK
        assert return_address == initial.rip + 2

        steps, reads, instructions = 0, [], []
        while state.rip != return_address:
            pc = state.rip - base
            row = listing[pc]
            opcode, operands = row["opcode"], row["operands"]
            assert opcode not in {"call", "callq", "push", "pop"}, row
            instructions.append(pc - entry)
            if "(" in operands and opcode not in {"lea", "nopl", "nopw"}:
                assert opcode == "mov" and re.fullmatch(r"(?:0x[0-9a-f]+)?\([^)]*\),%r\d+", operands), row
                address = native.address(operands, state)
                offset = address - initial.rdi
                assert offset % 8 == 0 and len(reads) < len(expected_reads)
                index = offset // 8
                assert index == expected_reads[len(reads)], (symbol, values, reads, index)
                reads.append(index)
            elif "(" not in operands:
                assert opcode in {"test", "je", "movabs", "mov", "dec", "xor", "jns", "sub",
                                  "inc", "cmp", "jl", "add", "jo", "setg", "and", "jne", "ret", "nop"}, row
            native.ptrace(9, child.pid)
            native.trapped(child.pid)
            state = native.registers(child.pid)
            steps += 1
            assert steps <= 32 + 24 * len(values)
        assert reads == expected_reads and state.rsp == initial.rsp
        result = state.rax
        native.ptrace(7, child.pid)
        native.trapped(child.pid)
        native.ptrace(7, child.pid)
        out, err = child.communicate(timeout=10)
        assert child.returncode == 0 and not err and int(out, 16) == result
        return result, reads, instructions
    finally:
        if child.returncode is None:
            child.kill()
            child.communicate(timeout=10)


def workload(alphabet):
    """Use all arrays through length three and directed longer first-failure placements."""
    low, high = alphabet[0], alphabet[-1]
    rows = [row for length in range(4) for row in product(alphabet, repeat=length)]
    for length in (4, 7, 16, 31, 64, 257):
        rows.append(tuple((1, -1)[i % 2] for i in range(length)))
        for location in sorted({1, length // 2, length - 1}):
            for edge, delta in ((low, -1), (high, 1)):
                head = (edge,) + (0,) * (location - 1) + (delta,)
                remaining = length - len(head)
                tail = (-delta,) + (0,) * (remaining - 1) if remaining else ()
                rows.append(head + tail)
    return rows


def main():
    """Publish the existing source, then observe every selected call under the O3 library."""
    args = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "cc", "objdump"):
        args.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args.add_argument("generated", type=Path)
    tools = args.parse_args()
    tools.generated.mkdir()
    t41 = runpy.run_path(str(PRIOR / "run.py"))
    raw = json.loads((PRIOR / "sum.body.json").read_bytes())["canonicalBody"].strip().replace("@PACKAGE@", "t41_reference")
    prior = json.loads((PRIOR / "evidence.json").read_bytes())
    files = [Path(__file__), HERE / "observer.c", PRIOR / "run.py", PRIOR / "sum.body.json", PRIOR / "evidence.json",
             T50 / "observer.S", T50 / "trace.py"]
    with TemporaryDirectory(prefix="llmlang-t41-load-trace-") as folder:
        work = Path(folder)
        try:
            with patch.dict(environ, {"RUSTC": str(tools.rustc)}), t41["server"](tools.server, work / "catalog") as client:
                published, subject = t41["author"](client, "reference", raw)
                assert subject == prior["variants"]["reference"]["subject"]
                library = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                                        "artifact_kind": "c_shared", "optimize": True})
                linked = work / "ordered_sum.so"
                data = Path(library["artifact"]).read_bytes()
                linked.write_bytes(data)
        finally:
            t41["shutdown_suite_daemons"]()
        (tools.generated / "ordered_sum.elf.gz").write_bytes(gzip.compress(data, mtime=0))
        observer = work / "observer"
        subprocess.run([str(tools.cc), "-O2", "-Wall", "-Wextra", "-Werror", "-o", str(observer),
                        str(HERE / "observer.c"), str(T50 / "observer.S"), "-ldl"], check=True, timeout=40)
        entries = {field: load_entry(linked, tools.objdump, f"llmlang_c_{field}") for field in FIELDS}
        listings = {field: {"entry": start, "entry_sha256": digest(code), "instructions": listing}
                    for field, (code, start, listing) in entries.items()}
        (tools.generated / "entries.json").write_text(json.dumps(listings, indent=2, sort_keys=True) + "\n")
        examples = {}
        counts = Counter()
        trace = sha256()
        trace_file = tools.generated / "trace.jsonl.gz"
        with trace_file.open("wb") as stream, gzip.GzipFile(filename="", mode="wb", fileobj=stream, mtime=0) as preserved:
            for values in workload(prior["alphabet"]):
                (tag, value), expected_reads = t41["oracle"](values)
                expected = {"tag": int(tag == "Overflow"), "total": value if tag == "Sum" else 0,
                            "index": value if tag == "Overflow" else 0}
                counts[tag] += 1
                for field, (code, entry, listing) in entries.items():
                    result, reads, pcs = execute(observer, linked, f"llmlang_c_{field}", code, entry,
                                                 listing, values, expected_reads)
                    mask = (1 << (32 if field == "tag" else 64)) - 1
                    assert result & mask == expected[field] & mask
                    counts.update({"calls": 1, "loads": len(reads), "steps": len(pcs)})
                    if tag == "Overflow":
                        counts["unvisited_elements_after_failure"] += len(values) - len(reads)
                    record = {"field": field, "input": values, "payload": expected[field], "read_indices": reads,
                              "instructions": pcs}
                    line = t41["encoded"](record) + b"\n"
                    trace.update(line)
                    preserved.write(line)
                    if values in t41["EXAMPLES"]:
                        examples.setdefault(str(values), []).append(record)
    print(json.dumps({"python": platform.python_version(), "kernel": platform.release(),
                      "tools": {name: digest(getattr(tools, name).read_bytes())
                                for name in ("server", "rustc", "cc", "objdump")},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in files},
                      "entry_sha256": {field: record["entry_sha256"] for field, record in listings.items()},
                      "subject": subject["implementation"],
                      "counts": counts, "stream_sha256": trace.hexdigest(), "examples": examples},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
