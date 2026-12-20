"""Compare an independent decoder and step semantics with the exact T50 fixture child."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from isa import CF, DEFINED, DF, MASK, REGISTERS, ZF, Instruction, decode, transition

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PRIOR = HERE.parent / "T50-LINKED-COPY-01"
sys.path.insert(0, str(PRIOR))
from elf import elf
import trace as native


def identity(path):
    """Hash an exact local artifact."""
    return sha256(path.read_bytes()).hexdigest()


def instructions(code, entry, archive):
    """Partition bytes independently and compare all instruction boundaries and successors."""
    result = {}
    offset = 0
    while offset < len(code):
        instruction = decode(code[offset:])
        result[entry + offset] = instruction
        offset += instruction.length
    assert offset == len(code) and result.keys() == archive.keys()
    aliases = {"load": {"movzbl"}, "store": {"mov"}, "nop": {"nopl", "xchg"}}
    for pc, instruction in result.items():
        archived = archive[pc]
        assert archived["opcode"] in aliases.get(instruction.operation, {instruction.operation})
        assert instruction.successors(pc) == archived["successors"]
        assert all(next_pc in result for next_pc in instruction.successors(pc))
        window = code[pc - entry:pc - entry + instruction.length]
        assert window == bytes.fromhex(archived["bytes"])
    return result


class Observer:
    """Predict only the local fixture's next state and compare it after the hardware step."""

    def __init__(self, cases, entry, count):
        self.cases, self.entry, self.count = cases, entry, count
        self.base = None
        self.predict = None
        self.states = 0
        self.events = Counter()
        self.instructions = Counter()
        self.edges = Counter()
        self.last = None
        self.before = native.registers
        self.stack = None

    def grants(self, kind, address):
        """Restrict observation to the declared source and destination buffers."""
        base = self.source if kind == "read" else self.destination
        assert base <= address < base + self.count

    def byte(self, pid, address):
        """Read a byte from an aligned machine word in an admitted buffer page."""
        offset = address % 8
        word = native.ptrace(2, pid, address - offset) & MASK
        return (word >> (8 * offset)) & 255

    def collect(self, pid):
        """Compare the predecessor prediction and prepare exactly one subsequent prediction."""
        state = self.before(pid)
        if self.base is None:
            self.base = state.rax - self.entry
            self.source, self.destination = state.rsi, state.rdi
            return state

        if self.predict is not None:
            pc, values, flags, event = self.predict
            assert state.rip == pc, (self.last, state.rip - self.base, pc - self.base)
            assert state.eflags & (DEFINED | DF) == flags, (self.last, state.eflags, flags)
            for name, value in values.items():
                assert getattr(state, name) == value, (self.last, name, getattr(state, name), value)
            if event:
                kind, address, value = event
                self.grants(kind, address)
                if kind == "write":
                    assert self.byte(pid, address) == value, (self.last, kind, value)
                self.events[kind] += 1
            self.states += 1
            successor = state.rip - self.base
            self.edges[f"{self.last}->{successor}" if successor in self.cases else f"{self.last}->return"] += 1

        pc = state.rip - self.base
        if pc in self.cases:
            if self.stack is None:
                self.stack = state.rsp
            operation = self.cases[pc]

            def read_byte(address):
                self.grants("read", address)
                return self.byte(pid, address)

            def read_stack(address):
                assert address == self.stack
                self.events["return-slot"] += 1
                return native.ptrace(2, pid, address) & MASK

            self.predict = transition(operation, state, read_byte, read_stack)
            self.last = pc
            self.instructions[pc] += 1
        else:
            assert self.predict is not None and self.cases[self.last].operation == "ret"
            self.predict = None
        return state


def controls(decoded):
    """Use fixed arithmetic examples to distinguish carry, zero and direction semantics."""
    class State:
        def __init__(self, flags):
            self.rip, self.eflags = 1000, flags
            for name in REGISTERS:
                setattr(self, name, MASK)

    predictions = {}
    for label, encoding, width in (
        ("low_byte_rex", "40 0f 95 c7", 8),
        ("word_clear", "31 ff", 32),
        ("signed_imm", "48 83 f8 ff", 64),
        ("add_wrap", "48 83 c0 01", 64),
    ):
        operation = decode(bytes.fromhex(encoding))
        assert operation.width == width
        predicted = transition(operation, State(CF | ZF | DF), None, None)
        predictions[label] = predicted[1]["rax"], predicted[1]["rdi"], predicted[2]
    assert predictions["low_byte_rex"] == (MASK, MASK - 255, CF | ZF | DF)
    assert predictions["word_clear"] == (MASK, 0, ZF | DF | 4)
    assert predictions["signed_imm"] == (MASK, MASK, ZF | DF | 4)
    assert predictions["add_wrap"] == (0, MASK, CF | ZF | DF | 4)

    backward = [row for pc, row in decoded.items() if any(next_pc < pc for next_pc in row.successors(pc))]
    assert len(backward) == 2
    return predictions


def branch_coverage(decoded, observed, lean):
    """Bind the only unobserved internal edge to a checked unsigned arithmetic premise."""
    prefix = {
        4352: Instruction("test", 64, "rdx", "rdx", 3),
        4355: Instruction("je", 0, None, 186, 6),
        4361: Instruction("mov", 64, "rax", "rdx", 3),
        4364: Instruction("and", 64, "rax", 3, 4),
        4368: Instruction("je", 0, None, 59, 2),
        4429: Instruction("mov", 64, "r8", "rdx", 3),
        4432: Instruction("cmp", 64, "rdx", 4, 4),
        4436: Instruction("jb", 0, None, 109, 2),
    }
    assert all(decoded[pc] == row for pc, row in prefix.items())
    for pc, previous in zip(list(prefix)[1:], list(prefix)[:-1], strict=True):
        assert [start for start, row in decoded.items() if pc in row.successors(start)] == [previous]
    internal = {f"{pc}->{target}" for pc, row in decoded.items() for target in row.successors(pc)}
    assert internal - observed.keys() == {"4436->4547"}
    assert observed.keys() - internal == {"4549->return"}
    theorem = HERE / "ImpossibleBranch.lean"
    axioms = subprocess.check_output([str(lean), "-DwarningAsError=true", theorem.name],
                                     cwd=HERE, text=True, timeout=45).strip()
    assert axioms == ("'LinkedCopy.zeroRemainderCannotBranchBelowFour' depends on axioms: "
                      "[propext, Classical.choice, Quot.sound]")
    return {"static_internal_edges": len(internal), "observed_internal_edges": len(internal & observed.keys()),
            "unobserved_edge": "4436->4547", "modeled_unsigned_word_theorem": axioms,
            "lean_version": subprocess.check_output([str(lean), "--version"], text=True).strip(),
            "lean_sha256": identity(lean)}


def main():
    """Bind exact archived bytes and compare every stepped hardware transition on the retained roster."""
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("cc", type=lambda value: Path(value).resolve(strict=True))
    args.add_argument("lean", type=lambda value: Path(value).resolve(strict=True))
    tools = args.parse_args()
    evidence = json.loads((PRIOR / "evidence.json").read_bytes())
    archive = {int(key): value for key, value in
               json.loads((PRIOR / "generated/entry.json").read_bytes()).items()}
    files = (Path(__file__), HERE / "isa.py", HERE / "ImpossibleBranch.lean", PRIOR / "generated/entry.json", PRIOR / "generated/copy.elf.gz",
             PRIOR / "evidence.json", PRIOR / "run.py", PRIOR / "elf.py", PRIOR / "trace.py", PRIOR / "observer.c", PRIOR / "observer.S")
    exact_runner = runpy.run_path(str(PRIOR / "run.py"))
    result, samples = {}, {}
    frequencies, edges = Counter(), Counter()
    with TemporaryDirectory(prefix="llmlang-t50-step-") as folder:
        temporary = Path(folder)
        library = temporary / "copy.so"
        library.write_bytes(gzip.decompress((PRIOR / "generated/copy.elf.gz").read_bytes()))
        subject = elf(library)
        assert subject["artifact"] == evidence["linked_subject"]["artifact"]
        assert subject["entry_sha256"] == evidence["linked_subject"]["entry_sha256"]
        decoded = instructions(bytes.fromhex(subject["entry_bytes"]), subject["entry"], archive)
        assert len(decoded) == 61
        tests = controls(decoded)
        observer = temporary / "observer"
        subprocess.run([str(tools.cc), "-O2", "-Wall", "-Wextra", "-Werror", "-o", str(observer),
                        str(PRIOR / "observer.c"), str(PRIOR / "observer.S"), "-ldl"], check=True, timeout=40)
        for count in exact_runner["MEMORY_CASES"]:
            for placement in range(3):
                name = f"{count}-{placement}"
                compare = Observer(decoded, subject["entry"], count)
                with patch.object(native, "registers", compare.collect):
                    outcome = native.run_trace(observer, library, subject["entry"], archive, count, placement)
                samples[name] = outcome
                assert compare.states == outcome["steps"]
                assert compare.events == Counter({"read": count, "write": count, "return-slot": 1})
                frequencies.update(compare.instructions)
                edges.update(compare.edges)
                result[name] = {"matched_steps": compare.states, "events": compare.events}
    matrix = evidence["observation_matrix"]
    stream = sha256(exact_runner["encoded"](samples)).hexdigest()
    assert stream == matrix["stream_sha256"]
    assert sum(frequencies.values()) == sum(edges.values()) == matrix["instructions"]
    assert len(samples) == matrix["cases"]
    assert sum(len(row["accesses"]) for row in samples.values()) == matrix["buffer_accesses"]
    assert set(frequencies) == decoded.keys()
    compiler = subprocess.check_output([str(tools.cc), "--version"], text=True).splitlines()[0]
    print(json.dumps({
        "python": platform.python_version(), "kernel": platform.release(), "cc": compiler, "cc_sha256": identity(tools.cc), "linked_subject": subject["artifact"],
        "entry_sha256": subject["entry_sha256"], "observation_stream_sha256": stream,
        "instruction_frequencies": frequencies,
        "observed_edges": edges, "coverage": branch_coverage(decoded, edges, tools.lean),
        "controls": tests, "observations": result,
        "sources_sha256": {str(path.relative_to(ROOT)): identity(path) for path in files},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
