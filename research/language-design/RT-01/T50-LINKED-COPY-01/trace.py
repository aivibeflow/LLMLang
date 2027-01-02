"""Single-step the fixture's own child and observe exact buffer addresses and System V state."""

import ctypes as c
import os
from pathlib import Path
import re
import signal
import subprocess

MASK = (1 << 64) - 1
REGISTERS = ("r15 r14 r13 r12 rbp rbx r11 r10 r9 r8 rax rcx rdx rsi rdi orig_rax rip cs "
             "eflags rsp ss fs_base gs_base ds es fs gs").split()
PRESERVED = ("rbx", "rbp", "r12", "r13", "r14", "r15")
LIBC = c.CDLL(None, use_errno=True)
PTRACE = LIBC.ptrace
PTRACE.argtypes = (c.c_uint32, c.c_int32, c.c_void_p, c.c_void_p)
PTRACE.restype = c.c_long


class Registers(c.Structure):
    """Linux x86-64 user register layout returned by PTRACE_GETREGS."""

    _fields_ = [(name, c.c_uint64) for name in REGISTERS]


def ptrace(request, pid, address=0, argument=None):
    """Operate exclusively on the fixture child and report kernel errors precisely."""
    c.set_errno(0)
    value = PTRACE(request, pid, address, argument)
    if value == -1 and c.get_errno():
        raise OSError(c.get_errno(), os.strerror(c.get_errno()))
    return value


def registers(pid):
    """Snapshot the stopped child registers."""
    value = Registers()
    ptrace(12, pid, argument=c.cast(c.byref(value), c.c_void_p))
    return value


def trapped(pid):
    """Require a normal trap transition in the local observer."""
    _, status = os.waitpid(pid, 0)
    assert os.WIFSTOPPED(status) and os.WSTOPSIG(status) == signal.SIGTRAP, status


def address(operands, state):
    """Calculate one effective address from a decoded AT&T memory operand."""
    decoded, = re.findall(r"(-?0x[a-f0-9]+)?\((%\w+)(?:,(%\w+),(\d+))?\)", operands)
    displacement, base, index, scale = decoded
    return ((int(displacement, 0) if displacement else 0) + getattr(state, base[1:])
            + (getattr(state, index[1:]) * int(scale) if index else 0)) & MASK


def access(instruction, state):
    """Classify memory operations in the admitted closure, with stack return handled separately."""
    name, args = instruction["opcode"], instruction["operands"]
    if name == "movzbl":
        return "read", address(args, state)
    if name == "mov" and "(" in args:
        assert args.startswith(("%r9b,", "%cl,", "%r8b,", "%dil,", "%dl,"))
        return "write", address(args, state)
    assert "(" not in (args or "") or name in {"lea", "nopl"}
    return None


def run_trace(observer: Path, file: Path, entry, decoded, count, placement, control=None):
    """Compare executed addresses with source steps, check the return, and stop on a control witness."""
    child = subprocess.Popen([str(observer), str(file), str(count), str(placement), "1"],
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    try:
        trapped(child.pid)
        before = registers(child.pid)
        assert before.rdx == count and before.rsp % 16 == 0
        assert [getattr(before, name) for name in PRESERVED] == [31, 37, 41, 43, 47, 53]
        assert not (before.eflags & (1 << 10))
        base = before.rax - entry
        ptrace(9, child.pid)
        trapped(child.pid)
        start = registers(child.pid)
        assert start.rip == before.rax and start.rsp + 8 == before.rsp
        expected_code = b"".join(bytes.fromhex(decoded[pc]["bytes"]) for pc in sorted(decoded))
        loaded_code = b"".join((ptrace(2, child.pid, start.rip + offset) & MASK).to_bytes(8, "little")
                               for offset in range(0, len(expected_code), 8))
        assert loaded_code[:len(expected_code)] == expected_code
        return_address = ptrace(2, child.pid, start.rsp) & MASK
        assert return_address == before.rip + 2
        observed, flow, steps = [], [], 0
        expected = [(kind, region + i) for i in range(count)
                    for kind, region in (("read", before.rsi), ("write", before.rdi))]
        state = start
        while steps <= 40 + 16 * count:
            pc = state.rip - base
            if pc not in decoded:
                assert state.rip == return_address and steps
                break
            operation = decoded[pc]
            flow.append(pc)
            event = access(operation, state)
            if event:
                if len(observed) >= len(expected) or expected[len(observed)] != event:
                    assert control == "frame"
                    return {"status": "outside-write", "instruction": pc, "address_relative_to_source": event[1] - before.rsi,
                            "operation": event[0], "events_before": observed}
                observed.append((event[0], event[1] - (before.rsi if event[0] == "read" else before.rdi)))
            if operation["opcode"] == "ret":
                assert state.rsp == start.rsp and (ptrace(2, child.pid, state.rsp) & MASK) == return_address
            last = state
            ptrace(9, child.pid)
            trapped(child.pid)
            state = registers(child.pid)
            steps += 1
            if last.rip == state.rip:
                assert control == "stall"
                assert all(getattr(last, r) == getattr(state, r) for r in REGISTERS)
                return {"status": "unchanged-instruction-state", "instruction": pc, "events_before": observed}
        else:
            raise AssertionError("bounded observer exceeded its instruction allowance")
        assert control is None and steps <= 40 + 16 * count
        assert observed == [(kind, i) for i in range(count) for kind in ("read", "write")]
        assert state.rsp == before.rsp and not state.eflags & (1 << 10)
        assert all(getattr(state, name) == getattr(before, name) for name in PRESERVED)
        ptrace(7, child.pid)
        trapped(child.pid)
        ptrace(7, child.pid)
        out, err = child.communicate(timeout=10)
        assert child.returncode == 0 and out == b"copy verified\n", (child.returncode, err)
        return {"status": "returned", "steps": steps, "flow": flow, "accesses": observed,
                "entry_stack_alignment": start.rsp % 16, "return_stack_restored": True,
                "return_slot_reads": 1, "callee_saved_preserved": list(PRESERVED),
                "direction_flag_clear": True, "loaded_entry_verified": True}
    finally:
        if child.returncode is None:
            child.kill()
            child.communicate(timeout=10)
