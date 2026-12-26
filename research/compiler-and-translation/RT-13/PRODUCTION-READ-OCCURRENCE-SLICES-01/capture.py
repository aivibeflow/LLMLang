"""Collect simultaneously emitted IR, linked slices and native event observations."""
import argparse
import gzip
from itertools import product
import json
import os
from pathlib import Path
import re
import runpy
import struct
from hashlib import sha256
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
RT13 = Path("research/compiler-and-translation/RT-13")
OLD = RT13 / "PRODUCTION-READ-OCCURRENCES-01"


def output(*args):
    return subprocess.check_output(args, text=True)


def executable_range(elf, virtual, size):
    assert elf[:7] == b"\x7fELF\x02\x01\x01"
    assert struct.unpack_from("<H", elf, 18)[0] == 62
    start = struct.unpack_from("<Q", elf, 32)[0]
    entry_size, count = struct.unpack_from("<HH", elf, 54)
    assert entry_size == 56
    executable = []
    for index in range(count):
        kind, flags, offset, address, _, stored, _, _ = struct.unpack_from(
            "<IIQQQQQQ", elf, start + index * entry_size)
        if kind == 1 and flags & 1 and address <= virtual and virtual + size <= address + stored:
            executable.append(offset + virtual - address)
    offset, = executable
    return offset, elf[offset:offset + size]


def linked_slice(artifact, export, objdump, symbols):
    disassembly = output(objdump, "-d", "-w", "-M", "intel", f"--disassemble={export}", artifact)
    symbol = re.search(rf"^([a-f0-9]+) <{export}>:$", disassembly, re.M)
    assert symbol, disassembly
    body = disassembly[symbol.start():]
    instructions = []
    for line in body.splitlines()[1:]:
        row = re.fullmatch(r"\s*([a-f0-9]+):\t([a-f0-9 ]+)\s*\t(.+)", line)
        if row:
            address, encoded, text = row.groups()
            instructions.append({"address": int(address, 16), "bytes": encoded.strip(), "text": text})
    assert instructions, disassembly
    address = int(symbol[1], 16)
    entries = {tuple(line.split()[1:3]) for line in symbols.splitlines()
               if line.split()[-1:] == [export] and " FUNC " in line and " GLOBAL " in line}
    point, size = next(iter(entries))
    assert len(entries) == 1 and int(point, 16) == address
    size = int(size)
    offset, exact = executable_range(artifact.read_bytes(), address, size)
    joined = bytearray()
    for row in instructions:
        assert row["address"] == address + len(joined)
        joined.extend(bytes.fromhex(row["bytes"]))
    assert joined == exact
    return {"symbol": export, "address": address, "elf_file_offset": offset, "elf_bytes": size,
            "elf_slice_sha256": sha256(exact).hexdigest(), "instructions": instructions}


def capture(args):
    from c_import_target import make_archive
    from mcp_e2e import server, stop_suite_daemon

    helper = runpy.run_path(str(args.root / OLD / "check.py"))
    identity = helper["identity"]
    old = json.loads((args.root / OLD / "evidence-37.json").read_text())
    for file, expected in PROTOCOL["previous_file_pins"].items():
        assert identity(args.root / file)["sha256"] == expected, file
    assert identity(args.server)["sha256"] == PROTOCOL["server_sha256"]
    cases = list(product(range(3), repeat=3))
    expected_source = (args.root / OLD / "generated-rust.rs").read_bytes()
    with TemporaryDirectory(prefix="read-occurrence-slice-") as stage:
        work = Path(stage)
        wrapper = work / "rustc"
        wrapper.write_text(f"#!{sys.executable}\n" + (HERE / "trace_rustc.py").read_text())
        wrapper.chmod(0o700)
        archive = make_archive(work, "rt13_read_occurrence_observer", (args.root / OLD / "observer.c").read_text(), "-O2")
        assert identity(archive) == old["archive"]
        generated, command, llvm = [work / file for file in ("package.rs", "command.json", "package.ll")]
        modes = {}
        for label in ("link_only", "with_ir"):
            state = work / label
            env = {"RUSTC": str(wrapper), "RT13_RUSTC": str(args.rustc), "RT13_GENERATED": str(generated),
                   "RT13_COMMAND": str(command)}
            if label == "with_ir":
                env["RT13_LLVM"] = str(llvm)
            try:
                with patch.dict(os.environ, env), server(args.server, state) as client:
                    snapshot, graph, providers, report = helper["author"](client, archive)
                    assert graph == old["graph"] and providers == old["providers"]
                    client.install_archives(archive)
                    build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                          "artifact_kind": "c_shared", "optimize": True})
                    artifact = Path(build["artifact"])
                    try:
                        assert build["snapshot_id"] == snapshot and build["verification_status"] == "unchecked"
                        assert generated.read_bytes() == expected_source
                        resolved = helper["rust_occurrences"](generated.read_text(), graph, providers)
                        relocations = output(args.readelf, "-Wr", artifact)
                        symbols = output(args.readelf, "-Ws", artifact)
                        slices = {name: linked_slice(artifact, row["c_export"], args.objdump, symbols)
                                  for name, row in resolved.items()}
                        provider_symbols = [line for line in symbols.splitlines() if "rt13_occurrence" in line]
                        target_addresses = {int(line.split()[1], 16) for line in provider_symbols}
                        relevant = [line for line in relocations.splitlines()
                                    if len(line.split()) == 4 and line.split()[2] == "R_X86_64_RELATIVE"
                                    and int(line.split()[3], 16) in target_addresses]
                        assert len(relevant) == 4, (provider_symbols, relevant)
                        modes[label] = {"artifact": identity(artifact), "compiler": json.loads(command.read_text()),
                                        "binding": resolved, "slices": slices, "verification": report,
                                        "native": helper["execute"](artifact, graph, cases), "snapshot": snapshot,
                                        "build_status": build["verification_status"],
                                        "provider_symbols": provider_symbols, "relevant_relocations": relevant}
                    finally:
                        artifact.unlink()
            finally:
                stop_suite_daemon(state)
        assert modes["link_only"]["compiler"]["args"] == modes["with_ir"]["compiler"]["args"]
        assert modes["link_only"]["native"] == modes["with_ir"]["native"]
        ir = llvm.read_bytes()
        args.llvm.write_bytes(gzip.compress(ir, mtime=0))
        return {"archive": old["archive"], "baseline": PROTOCOL["baseline"], "graph": graph,
                "providers": providers, "modes": modes, "llvm": identity(llvm),
                "generated_rust": identity(generated), "tools": {
                    "rustc": identity(args.rustc), "rustc_version": output(args.rustc, "-vV"),
                    "objdump": identity(args.objdump), "readelf": identity(args.readelf),
                    "server": identity(args.server)}}


def main():
    parser = argparse.ArgumentParser()
    for key in ("root", "server", "rustc", "objdump", "readelf", "llvm", "evidence"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    for key in ("root", "server", "rustc", "objdump", "readelf"):
        setattr(args, key, getattr(args, key).resolve())
    for folder in ("draft/build/server", "draft/build/server/tests"):
        sys.path.insert(0, str(args.root / folder))
    args.evidence.write_text(json.dumps(capture(args), sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
