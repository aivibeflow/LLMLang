"""Replay T42, verify the actual linked entry closure and trace its ABI and memory effects."""

import argparse
import gzip
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import shutil
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from elf import decode, elf, identity
from trace import run_trace

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T42 = HERE.parent / "T42-TYPED-COPY-REPLAY-01"
QUALIFICATION = HERE.parent / "T42-RANGE-COPY-QUALIFICATION-01"
SOURCE_MODEL = HERE.parent / "T42-OPERATIONAL-COPY-01"
MODELS = (QUALIFICATION / "Copy.lean", SOURCE_MODEL / "Operational.lean", HERE / "Machine.lean")
MEMORY_CASES = tuple(range(13)) + (17, 31, 32, 33, 64, 65, 127, 257)


def encoded(value):
    """Serialize the full binding independently of JSON field order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def proof(lean, directory):
    """Independently replay the exact source theorem and the block/cursor model."""
    source = subprocess.check_output([sys.executable, "-B", str(SOURCE_MODEL / "run.py"), str(lean)], timeout=90)
    pinned = (SOURCE_MODEL / "evidence.json").read_bytes()
    assert source == pinned
    directory.mkdir()
    for model in MODELS:
        shutil.copyfile(model, directory / model.name)
    env = dict(environ, LEAN_PATH=str(directory))
    for model in MODELS[:-1]:
        subprocess.run([str(lean), "-DwarningAsError=true", "-o", model.stem + ".olean", model.name],
                       cwd=directory, env=env, check=True, capture_output=True, timeout=60)
    machine = subprocess.check_output([str(lean), "-DwarningAsError=true", MODELS[-1].name],
                                      cwd=directory, env=env, text=True, timeout=60).splitlines()
    allowed = {"propext", "Classical.choice", "Quot.sound"}
    assert len(machine) == 8 and all(set(line.partition("[")[2].rstrip("]").split(", ")) <= allowed
                                    for line in machine if "[" in line)
    return {"source_receipt": identity(source), "source_subjects": json.loads(source)["subjects"],
            "machine_axioms": machine}


def build(executable, work, output):
    """Build the unchanged reference T42 package and compare its exact archived subject."""
    tools = runpy.run_path(str(T42 / "run.py"))
    fixture = json.loads((T42 / "evidence.json").read_bytes())["observations"]["reference"]
    body = json.loads((T42 / "copy.body.json").read_bytes())["canonicalBody"].strip()
    try:
        with tools["server"](executable, work) as client:
            published, subject, primitive = tools["author"](client, "copy_reference", body, 0)
            assert subject == fixture["subject"] and primitive == fixture["premise"]
            artifact = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                      "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                      "optimize": True})
            shutil.copyfile(artifact["artifact"], output)
    finally:
        tools["shutdown_suite_daemons"]()
    return {"subject": subject, "primitive": primitive}, published["snapshot_id"]


def load_libraries(linked):
    """Pin the resolved loader and dynamic library files outside the direct entry closure."""
    output = subprocess.check_output(["ldd", str(linked)], text=True)
    result = {}
    for row in output.splitlines():
        match = re.search(r"(/[^\s]+) \(0x[0-9a-f]+\)", row)
        if match:
            path = Path(match[1]).resolve(strict=True)
            result[path.name] = identity(path.read_bytes())
    assert {"libgcc_s.so.1", "libc.so.6", "ld-linux-x86-64.so.2"} <= result.keys(), output
    return result


def bound_static(entry, decoded):
    """Require the pinned executable closure and confirm the decoded instruction partition."""
    tail = [pc for pc, row in decoded.items() if row["opcode"] == "movzbl" and row["operands"] == "(%rsi),%r9d"]
    body = [pc for pc, row in decoded.items() if row["opcode"] == "movzbl" and row["operands"] == "(%rsi),%ecx"]
    assert len(tail) == len(body) == 1
    backward = [(pc, row["successors"][-1]) for pc, row in decoded.items()
                if row["opcode"] == "jne" and row["successors"][-1] < pc]
    assert sorted(target for _, target in backward) == sorted((tail[0], body[0]))
    ordered = sorted(decoded)
    final, = [pc for pc in ordered if decoded[pc]["opcode"] == "ret"]
    phase_counts = {pc: sum(pc <= node <= end for node in ordered) for end, pc in backward}
    assert phase_counts[tail[0]] == 10 and phase_counts[body[0]] <= 32
    assert len(decoded) - sum(phase_counts.values()) <= 40
    assert min(decoded) == entry and final == max(decoded)
    return {"instruction_count": len(decoded), "scalar_remainder_entry": tail[0], "bulk_entry": body[0],
            "return_instruction": final, "loop_instructions": phase_counts,
            "external_calls": [], "entry_relocations": []}


def variants(path, info, program):
    """Generate independent retained-receipt failures for a frame, a loop and the load environment."""
    raw = path.read_bytes()
    frame = bytearray(raw)
    altered, = [addr for addr, step in program.items() if step["operands"] == "%r9b,(%rdi)"]
    offset = info["offset"] + altered - info["entry"]
    assert frame[offset:offset + 3] == b"\x44\x88\x0f"
    frame[offset + 2] = 0x0e
    stalled = bytearray(raw)
    backward = max(pc for pc, step in program.items() if step["opcode"] == "jne")
    offset = info["offset"] + backward - info["entry"]
    assert stalled[offset] == 0x75
    stalled[offset + 1] = 0xfe
    relocation = bytearray(raw)
    *_, original_addend, position = info["relocations"][0]
    struct.pack_into("<q", relocation, position + 16, original_addend + 1)
    return {"frame": frame, "stall": stalled, "load_mapping": relocation}


def main():
    """Replay the proof and report the exact distinction between model and machine observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean", "cc", "objdump", "rustc"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    parser.add_argument("--session", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-t50-") as temporary:
        work = Path(temporary)
        replay = proof(args.lean, work / "proof")
        linked = work / "copy.so"
        with patch.dict(environ, {"RUSTC": str(args.rustc)}):
            source, snapshot = build(args.server, work / "catalog", linked)
        assert replay["source_subjects"]["reference"]["impl_hash"] == source["subject"]["impl_hash"]
        metadata = elf(linked)
        metadata["load_library_sha256"] = load_libraries(linked)
        program = decode(linked, args.objdump, metadata)
        static = bound_static(metadata["entry"], program)
        observer = work / "observer"
        subprocess.run([str(args.cc), "-O2", "-Wall", "-Wextra", "-Werror", "-o", str(observer),
                        str(HERE / "observer.c"), str(HERE / "observer.S"), "-ldl"], check=True, timeout=40)
        samples = {}
        for n in MEMORY_CASES:
            for placement in range(3):
                scenario = f"{n}-{placement}"
                samples[scenario] = run_trace(observer, linked, metadata["entry"], program, n, placement)
        controls = {}
        for label, mutation in variants(linked, metadata, program).items():
            path = work / f"{label}.so"
            path.write_bytes(mutation)
            updated = elf(path)
            assert updated["artifact"] != metadata["artifact"]
            if label == "load_mapping":
                assert updated["entry_sha256"] == metadata["entry_sha256"] and updated["relocations"] != metadata["relocations"]
                observation = None
            else:
                assert updated["entry_sha256"] != metadata["entry_sha256"]
                machine = decode(path, args.objdump, updated)
                observation = run_trace(observer, path, metadata["entry"], machine, 3 if label == "frame" else 8,
                                        2, control=label)
            controls[label] = {"artifact": updated["artifact"], "entry_hash": updated["entry_sha256"],
                               "binding_rejected": True, "observation": observation}
        if args.generated:
            args.generated.mkdir()
            (args.generated / "copy.elf.gz").write_bytes(gzip.compress(linked.read_bytes(), mtime=0))
            (args.generated / "entry.json").write_text(json.dumps(program, indent=2, sort_keys=True) + "\n")
        if args.session:
            args.session.write_text(json.dumps({"publication_snapshot": snapshot, "elf": metadata["artifact"]},
                                               indent=2, sort_keys=True) + "\n")
    files = (Path(__file__), HERE / "elf.py", HERE / "trace.py", HERE / "observer.c", HERE / "observer.S",
             *MODELS, T42 / "copy.body.json", SOURCE_MODEL / "evidence.json",
             ROOT / "agent-test-tasks/examples/T50-linked-range-copy.md")
    stream = identity(encoded(samples))
    base = {"exact_source": source, "linked_subject": metadata, "proof": replay,
            "machine_model": identity(MODELS[-1].read_bytes())}
    print(json.dumps(base | {"binding": identity(encoded(base)), "static": static, "controls": controls,
                             "observation_matrix": {"cases": len(samples),
                                                    "buffer_accesses": sum(len(row["accesses"]) for row in samples.values()),
                                                    "instructions": sum(row["steps"] for row in samples.values()),
                                                    "stream_sha256": stream},
                             "observations": {key: val for key, val in samples.items() if key in ("0-0", "4-1", "17-2")},
                             "python": platform.python_version(), "kernel": platform.release(),
                             "sources_sha256": {str(path.relative_to(ROOT)): identity(path.read_bytes()) for path in files},
                             "tools": {name: identity(getattr(args, name).read_bytes())
                                       for name in ("server", "lean", "cc", "objdump", "rustc")}}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
