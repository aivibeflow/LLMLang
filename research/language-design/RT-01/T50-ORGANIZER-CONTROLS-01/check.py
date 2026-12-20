"""Replay exact public T50 buffer, ABI, binding, and progress controls."""

import argparse
import gzip
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
STUDY = HERE.parent / "T50-LINKED-COPY-01"
PIN = "9c64b7585e120921fb83e6a5d3c59462a16ed801"
sys.path.insert(0, str(STUDY))
from elf import decode, elf
import trace

# Named destination slice, relative to the pointer passed to the routine.
CASES = {
    1: (0, 0, []),
    2: (1, 0, [0xff]),
    3: (3, -3, [0x80, 0, 0x7f, 0x80, 0, 0x7f]),
    4: (17, -3, [0xcc] * 3 + list(range(17)) + [0xcc]),
    5: (4, 0, [1, 2, 3, 4, 0xcc]),
    6: (1, 0, [0xab]),
    7: (0, 0, []),
    8: (2, 0, [0xab, 0xcd, 0xcc]),
    10: (1, 0, [0xab]),
}
# Fixed edits at validated offsets in this fixture's own ELF entry.
EDITS = {
    5: (0x0, "48 85 d2 0f 84 ba 00 00 00", "c6 47 04 00 c6 47 04 cc 90",
        ((0, 4, "guard"), (4, 4, "guard"), (8, 1, "other"))),
    6: (0x0, "48 85 d2 0f 84 ba 00 00 00", "41 bc 18 00 00 00 0f 1f 00",
        ((0, 6, "other"), (6, 3, "other"))),
    7: (0x0, "48 85 d2 0f 84 ba 00 00 00", "31 c0 ff 24 24 0f 1f 40 00",
        ((0, 2, "other"), (2, 3, "jump-return"), (5, 4, "other"))),
    8: (0x18, "0f 1f 84 00 00 00 00 00", "48 8d 7f 01 0f 1f 40 00",
        ((0, 4, "other"), (4, 4, "other"))),
    10: (0x3d, "75 e1", "eb fe", ((0, 2, "self"),)),
}


def identify(raw):
    """Identify an exact file or captured byte span."""
    return sha256(raw).hexdigest()


def public_rows():
    """Record exact public organizer key rows at the source pin."""
    key = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    rows = {row[2:8].decode(): identify(row) for row in key.splitlines() if re.match(rb"^\| T50\.\d{2} \|", row)}
    assert list(rows) == [f"T50.{index:02}" for index in range(1, 11)]
    return rows


def read_bytes(pid, address, size):
    """Read test-owned storage with aligned words, including page-end slices."""
    aligned = address & ~7
    prefix = address - aligned
    raw = b"".join((trace.ptrace(2, pid, offset) & trace.MASK).to_bytes(8, "little")
                   for offset in range(aligned, address + size, 8))
    return raw[prefix:prefix + size]


def altered_module(path, original, meta, program, row):
    """Bind each control to the exact original and altered bytes and instruction starts."""
    offset, before, after, partitions = EDITS[row]
    absolute = meta["offset"] + offset
    previous, replacement = bytes.fromhex(before), bytes.fromhex(after)
    assert original[absolute:absolute + len(previous)] == previous and len(previous) == len(replacement)
    path.write_bytes(original[:absolute] + replacement + original[absolute + len(previous):])
    entry = meta["entry"] + offset
    altered = {pc: instruction for pc, instruction in program.items() if not entry <= pc < entry + len(previous)}
    assert sum(width for _, width, _ in partitions) == len(previous)
    for start, width, kind in partitions:
        altered[entry + start] = {"bytes": replacement[start:start + width].hex(), "control_kind": kind}
    edited = elf(path)
    assert edited["artifact"] != meta["artifact"] and edited["entry_sha256"] != meta["entry_sha256"]
    assert edited["entry"] == meta["entry"]
    return edited, altered


def observe(observer, path, meta, program, row):
    """Measure physical accesses, output bytes, and ABI state in the fixture's own child."""
    count, target_offset, expected = CASES[row]
    child = subprocess.Popen([str(observer), str(path), str(row)], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        trace.trapped(child.pid)
        before = trace.registers(child.pid)
        assert before.rdx == count and before.rsp % 16 == 0 and before.r12 == 23
        assert not before.eflags & (1 << 10)
        assert before.rsi != before.rdi
        if row == 3:
            assert before.rsi + count == before.rdi
        initial_source = read_bytes(child.pid, before.rsi, count) if count else b""
        trace.ptrace(9, child.pid)
        trace.trapped(child.pid)
        entry = trace.registers(child.pid)
        assert before.rax == entry.rip and entry.rsp == before.rsp - 8
        base = entry.rip - meta["entry"]
        assert read_bytes(child.pid, entry.rip, meta["extent"]).hex() == meta["entry_bytes"]
        return_address = int.from_bytes(read_bytes(child.pid, entry.rsp, 8), "little")
        assert return_address == before.rip + 2
        accesses, guard_values, flow = [], [], []
        state = entry
        for _ in range(40 + 16 * count):
            if state.rip == return_address:
                break
            pc = state.rip - base
            instruction = program[pc]
            flow.append(pc)
            kind = instruction.get("control_kind")
            if kind == "guard":
                event = ("write", state.rdi + 4)
            elif kind:
                event = None
            else:
                event = trace.access(instruction, state)
            if event:
                role, address = event
                accesses.append([role, address - (before.rsi if role == "read" else before.rdi)])
            trace.ptrace(9, child.pid)
            trace.trapped(child.pid)
            previous, state = state, trace.registers(child.pid)
            if kind == "guard":
                guard_values.append(read_bytes(child.pid, before.rdi + 4, 1)[0])
            if state.rip == previous.rip:
                assert kind == "self"
                assert all(getattr(previous, name) == getattr(state, name) for name in trace.REGISTERS)
                return {"status": "self-transition", "steps": len(flow), "pc": pc, "accesses": accesses}
        else:
            raise AssertionError("unexpected bounded step limit")

        destination = list(read_bytes(child.pid, before.rdi + target_offset, len(expected))) if expected else []
        assert not count or read_bytes(child.pid, before.rsi, count) == initial_source
        restored_registers = {
            name: [getattr(before, name), getattr(state, name)] for name in trace.PRESERVED
        }
        result = {
            "status": "reached-return-address", "rax": state.rax, "steps": len(flow),
            "destination_slice": destination, "accesses": accesses,
            "outside_writes": [offset for role, offset in accesses if role == "write" and not 0 <= offset < count],
            "guard_values_after_stores": guard_values, "preserved_registers": restored_registers,
            "return_rsp_minus_entry_rsp": state.rsp - entry.rsp,
            "direction_flag_clear": not bool(state.eflags & (1 << 10)),
        }
        if state.rsp == before.rsp:
            trace.ptrace(7, child.pid)
            trace.trapped(child.pid)
            trace.ptrace(7, child.pid)
            out, err = child.communicate(timeout=10)
            assert child.returncode == 0 and out == b"copy returned\n", (child.returncode, err)
            result["observer_completed"] = True
        return result
    finally:
        if child.returncode is None:
            child.kill()
            child.communicate(timeout=10)


def main():
    """Run the admitted ELF and the distinct semantic and identity negative controls."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("cc", "objdump"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    assert platform.system() == "Linux" and platform.machine() == "x86_64"
    rows = public_rows()
    prior_file = STUDY / "evidence.json"
    prior = json.loads(prior_file.read_bytes())
    raw = gzip.decompress((STUDY / "generated/copy.elf.gz").read_bytes())
    with TemporaryDirectory(prefix="llmlang-t50-controls-") as temporary:
        work = Path(temporary)
        exact = work / "copy.so"
        exact.write_bytes(raw)
        meta = elf(exact)
        assert all(json.loads(json.dumps(value)) == prior["linked_subject"][name] for name, value in meta.items())
        program = decode(exact, args.objdump, meta)
        assert {str(pc): fields for pc, fields in program.items()} == json.loads((STUDY / "generated/entry.json").read_bytes())
        wrapper = work / "observer.S"
        assembly = (STUDY / "observer.S").read_text()
        assert assembly.count("mov $41, %r12") == 1
        wrapper.write_text(assembly.replace("mov $41, %r12", "mov $23, %r12"))
        observer = work / "observer"
        subprocess.run([str(args.cc), "-O2", "-Wall", "-Wextra", "-Werror", "-o", str(observer),
                        str(HERE / "observer.c"), str(wrapper), "-ldl"], check=True, timeout=40)
        result = {}
        for row, (count, _, expected) in CASES.items():
            observation = observe(observer, exact, meta, program, row)
            expected_events = [[role, index] for index in range(count) for role in ("read", "write")]
            assert observation["accesses"] == expected_events
            assert observation["destination_slice"] == expected and not observation["outside_writes"]
            assert observation["rax"] == 0 and observation["observer_completed"] and observation["direction_flag_clear"]
            assert observation["return_rsp_minus_entry_rsp"] == 8
            assert all(start == end for start, end in observation["preserved_registers"].values())
            result[f"T50.{row:02}"] = {"reference": observation}

        binding = {name: prior[name] for name in ("exact_source", "linked_subject", "proof", "machine_model")}
        encoded = json.dumps(binding, sort_keys=True, separators=(",", ":")).encode()
        assert identify(encoded) == prior["binding"]
        submitted = binding | {"linked_subject": binding["linked_subject"] | {"entry": meta["entry"] + 1}}
        submitted_digest = identify(json.dumps(submitted, sort_keys=True, separators=(",", ":")).encode())
        assert submitted_digest != prior["binding"]
        assert submitted["linked_subject"]["artifact"] == meta["artifact"]
        result["T50.09"] = {
            "artifact": meta["artifact"], "receipt_entry": meta["entry"], "receipt_binding": prior["binding"],
            "submitted_entry": submitted["linked_subject"]["entry"], "submitted_binding": submitted_digest,
            "mapping_matches": False, "entered_machine_composition": False,
        }
        controls = {}
        for row in EDITS:
            mutant = work / f"changed-{row}.so"
            changed, instructions = altered_module(mutant, raw, meta, program, row)
            controls[row] = observe(observer, mutant, changed, instructions, row)
            result[f"T50.{row:02}"]["control"] = controls[row] | {
                "old_binding_matches": False, "artifact": changed["artifact"], "entry_sha256": changed["entry_sha256"],
            }
        assert controls[5]["outside_writes"] == [4, 4] and controls[5]["guard_values_after_stores"] == [0, 0xcc]
        assert controls[5]["observer_completed"] and controls[5]["destination_slice"] == CASES[5][2]
        assert controls[6]["preserved_registers"]["r12"] == [23, 24]
        assert controls[6]["observer_completed"] and controls[6]["destination_slice"] == CASES[6][2]
        assert controls[7]["status"] == "reached-return-address" and controls[7]["return_rsp_minus_entry_rsp"] == 0
        assert controls[8]["outside_writes"] == [2] and controls[8]["destination_slice"] == [0xcc, 0xab, 0xcd]
        assert controls[10]["status"] == "self-transition" and controls[10]["accesses"] == [["read", 0], ["write", 0]]
    assert rows.keys() == result.keys()
    print(json.dumps({
        "source_revision": PIN, "public_rows_sha256": rows,
        "scope": "public development controls for one exact Linux x86-64 ELF",
        "original_receipt_sha256": identify(prior_file.read_bytes()), "artifact_sha256": meta["artifact"],
        "entry_sha256": meta["entry_sha256"], "observations": result,
        "tools": {name: {"sha256": identify(getattr(args, name).read_bytes()),
                         "version": subprocess.check_output([str(getattr(args, name)), "--version"],
                                                             text=True).splitlines()[0]}
                  for name in ("cc", "objdump")},
        "python": platform.python_version(), "kernel": platform.release(),
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
