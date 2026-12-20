"""Raw decoder and finite machine model for the selected T41 arithmetic paths."""

from dataclasses import dataclass


MASK64 = (1 << 64) - 1
BASE = 4096
CONDITIONS = {0x70: "o", 0x74: "e", 0x75: "ne", 0x79: "ns", 0x7C: "l", 0x7E: "le"}
SET_CONDITIONS = {0x9D: "ge", 0x9F: "g"}


@dataclass(frozen=True)
class Instruction:
    operation: str
    ends: int
    operands: tuple = ()


@dataclass(frozen=True)
class Flags:
    sf: bool
    zf: bool
    of: bool

    def permits(self, condition):
        return {"o": self.of, "e": self.zf, "ne": not self.zf, "ns": not self.sf,
                "l": self.sf != self.of, "le": self.zf or self.sf != self.of,
                "g": not self.zf and self.sf == self.of, "ge": self.sf == self.of}[condition]


def signed_byte(value):
    return value - 256 if value >= 128 else value


def decode(code, start):
    """Decode only the explicit fixture subset and fail closed for all other encodings."""
    cursor = start

    def take():
        nonlocal cursor
        assert cursor < len(code)
        value = code[cursor]
        cursor += 1
        return value

    def immediate(width):
        return sum(take() << (8 * i) for i in range(width // 8))

    first = take()
    if first == 0x90:
        return Instruction("nop", cursor)
    if code[start:start+7] == b"\x0f\x1f\x80\x00\x00\x00\x00":
        return Instruction("nop", start + 7)
    if first in CONDITIONS:
        displacement = signed_byte(take())
        return Instruction("jump", cursor, (CONDITIONS[first], cursor + displacement))
    if first == 0xC3:
        return Instruction("ret", cursor)
    if first == 0x50:
        return Instruction("panic_boundary", cursor)

    has_rex = 0x40 <= first <= 0x4F
    rex = first & 15 if has_rex else 0
    opcode = take() if has_rex else first
    width = 64 if rex & 8 else 32
    reg_extension = (rex & 4) << 1
    rm_extension = (rex & 1) << 3

    if 0xB8 <= opcode <= 0xBF:
        destination = opcode - 0xB8 + rm_extension
        return Instruction("literal", cursor + width // 8, (width, destination, immediate(width)))

    secondary = take() if opcode == 0x0F else None
    operation_list = {0x85: "test", 0x31: "xor", 0x89: "mov", 0x29: "sub", 0x39: "cmp",
                      0x01: "add", 0x20: "and"}
    assert opcode in {*operation_list, 0x8B, 0xFF, 0x80} or secondary in SET_CONDITIONS, (
        f"unsupported reached encoding at offset {start}: {code[start:start+8].hex()}"
    )
    modrm = take()
    mode, raw_reg, raw_rm = modrm >> 6, (modrm >> 3) & 7, modrm & 7
    reg, rm = raw_reg + reg_extension, raw_rm + rm_extension

    if opcode == 0x8B and mode != 3:
        assert width == 64 and mode in (0, 1), (start, modrm)
        if raw_rm == 4:
            sib = take()
            raw_index = (sib >> 3) & 7
            raw_base = sib & 7
            assert raw_index != 4 and (mode != 0 or raw_base != 5)
            index = raw_index + ((rex & 2) << 2)
            base = raw_base + rm_extension
            scale = 1 << (sib >> 6)
        else:
            assert mode != 0 or raw_rm != 5
            index, base, scale = None, rm, 1
        displacement = signed_byte(take()) if mode == 1 else 0
        return Instruction("load", cursor, (reg, base, index, scale, displacement))

    assert mode == 3, (start, modrm)
    if opcode in operation_list:
        if opcode == 0x20:
            assert has_rex, "legacy high-byte registers outside this subset"
            width = 8
        return Instruction(operation_list[opcode], cursor, (width, rm, reg))
    if opcode == 0xFF:
        assert raw_reg in (0, 1) and reg_extension == 0 and width == 64
        return Instruction("inc" if raw_reg == 0 else "dec", cursor, (rm,))
    if opcode == 0x80:
        assert raw_reg == 7 and reg_extension == 0 and has_rex
        return Instruction("compare_literal", cursor + 1, (rm, take()))
    assert opcode == 0x0F and raw_reg == reg_extension == 0 and has_rex
    return Instruction("set", cursor, (rm, SET_CONDITIONS[secondary]))


def partition(code):
    steps = {}
    offset = 0
    while offset < len(code):
        instruction = decode(code, offset)
        steps[offset] = instruction
        if instruction.operation == "panic_boundary":
            break
        offset = instruction.ends
    assert steps and steps[max(steps)].operation == "panic_boundary"
    assert all(item.operands[1] in steps for item in steps.values() if item.operation == "jump")
    return steps


class Registers:
    def __init__(self, length):
        self.words = [0] * 16
        self.defined = [0] * 16
        self.write(7, 64, BASE)
        self.write(6, 64, length)

    def read(self, reg, width):
        mask = (1 << width) - 1
        assert self.defined[reg] & mask == mask, (reg, width)
        return self.words[reg] & mask

    def write(self, reg, width, value):
        mask = (1 << width) - 1
        if width == 8:
            self.words[reg] = (self.words[reg] & ~mask) | (value & mask)
            self.defined[reg] |= mask
        else:
            assert width in (32, 64)
            self.words[reg] = value & mask
            self.defined[reg] = MASK64


def numeric(left, right, width, operation):
    """Compute the subset's result and the three flags consumed by its conditions."""
    sign = 1 << (width - 1)
    mask = (sign << 1) - 1
    if operation in ("cmp", "sub"):
        value = (left - right) & mask
        overflow = bool((left ^ right) & (left ^ value) & sign)
    elif operation == "add":
        value = (left + right) & mask
        overflow = bool((left ^ value) & (right ^ value) & sign)
    else:
        assert operation in ("test", "xor", "and")
        value = left ^ right if operation == "xor" else left & right
        overflow = False
    return value, Flags(bool(value & sign), value == 0, overflow)


def execute(steps, inputs):
    """Return only the modelled termination kind, RAX payload, exact offsets and reads."""
    r = Registers(len(inputs))
    pc = 0
    flags = None
    reached = []
    reads = []
    for _ in range(32 + 24 * len(inputs)):
        reached.append(pc)
        item = steps[pc]
        op, fields, pc = item.operation, item.operands, item.ends
        if op == "nop":
            continue
        if op == "ret":
            return {"status": "return", "payload": r.read(0, 64), "instructions": reached, "read_indices": reads}
        if op == "panic_boundary":
            return {"status": "panic_boundary", "instructions": reached, "read_indices": reads}
        if op == "jump":
            condition, target = fields
            assert flags is not None
            if flags.permits(condition):
                pc = target
        elif op == "literal":
            width, dest, value = fields
            r.write(dest, width, value)
        elif op == "mov":
            width, dest, source = fields
            r.write(dest, width, r.read(source, width))
        elif op == "load":
            dest, base, index, scale, displacement = fields
            delta = scale * r.read(index, 64) if index is not None else 0
            offset = ((r.read(base, 64) + delta + displacement) & MASK64) - BASE
            assert offset % 8 == 0 and 0 <= offset < len(inputs) * 8, (offset, inputs)
            reads.append(offset // 8)
            r.write(dest, 64, inputs[reads[-1]])
        elif op == "set":
            dest, condition = fields
            assert flags is not None
            r.write(dest, 8, int(flags.permits(condition)))
        elif op in ("inc", "dec"):
            dest, = fields
            value, flags = numeric(r.read(dest, 64), 1, 64, "add" if op == "inc" else "sub")
            r.write(dest, 64, value)
        elif op == "compare_literal":
            reg, immediate = fields
            _, flags = numeric(r.read(reg, 8), immediate, 8, "cmp")
        else:
            width, dest, source = fields
            if op == "xor" and dest == source:
                value, flags = 0, Flags(False, True, False)
            else:
                value, flags = numeric(r.read(dest, width), r.read(source, width), width, op)
            if op not in ("cmp", "test"):
                r.write(dest, width, value)
    raise AssertionError("admitted fixture did not return within the expected step budget")
