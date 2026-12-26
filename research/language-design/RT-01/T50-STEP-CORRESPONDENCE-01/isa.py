"""Decode and evaluate the x86-64 integer instruction subset in the T50 entry."""

from dataclasses import dataclass

REGISTERS = ("rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi",
             "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15")
MASK = (1 << 64) - 1
CF, PF, ZF, SF, DF, OF = (1 << bit for bit in (0, 2, 6, 7, 10, 11))
DEFINED = CF | PF | ZF | SF | OF


@dataclass(frozen=True)
class Memory:
    """A supported register-based effective address."""

    base: str
    index: str | None = None
    scale: int = 1
    displacement: int = 0

    def address(self, values):
        """Compute the address using the instruction's 64-bit address width."""
        index = values[self.index] if self.index else 0
        return (values[self.base] + self.scale * index + self.displacement) & MASK


@dataclass(frozen=True)
class Instruction:
    """An exact local instruction with normalized inputs and control-flow operands."""

    operation: str
    width: int
    destination: str | Memory | None
    source: str | Memory | int | None
    length: int

    def successors(self, pc):
        """Compute the static next addresses from the encoded displacement."""
        following = pc + self.length
        if self.operation == "ret":
            return []
        if self.operation == "jmp":
            return [following + self.source]
        if self.operation in ("je", "jne", "jae", "jb"):
            return [following, following + self.source]
        return [following]


class Bytes:
    """Read instruction fields while checking operand encodings."""

    def __init__(self, source):
        self.source = source
        self.position = 0
        first = source[0]
        self.rex = self.take() if 0x40 <= first <= 0x4F else None
        self.bits = self.rex or 0
        self.width = 64 if self.bits & 8 else 32

    def take(self):
        """Consume a single byte."""
        result = self.source[self.position]
        self.position += 1
        return result

    def number(self, size, *, signed):
        """Consume a little-endian immediate or displacement."""
        raw = self.source[self.position:self.position + size]
        assert len(raw) == size
        self.position += size
        return int.from_bytes(raw, "little", signed=signed)

    def reg(self, index, width):
        """Map an encoded register and refuse unsupported legacy high-byte operands."""
        assert width != 8 or self.rex is not None or index < 4
        return REGISTERS[index]

    def operands(self, rm_width, register_width):
        """Read the ModRM operand pair and any SIB or displacement fields."""
        modrm = self.take()
        mode, digit, rm = modrm >> 6, (modrm >> 3) & 7, modrm & 7
        register = self.reg(digit + (8 if self.bits & 4 else 0), register_width)
        rm_extended = rm + (8 if self.bits & 1 else 0)
        if mode == 3:
            return self.reg(rm_extended, rm_width), register, digit
        index, scale = None, 1
        if rm == 4:
            sib = self.take()
            scale, raw_index, rm = 1 << (sib >> 6), (sib >> 3) & 7, sib & 7
            rm_extended = rm + (8 if self.bits & 1 else 0)
            if raw_index != 4 or self.bits & 2:
                index = REGISTERS[raw_index + (8 if self.bits & 2 else 0)]
        assert mode != 0 or rm != 5, "unsupported instruction-relative or baseless address"
        displacement = self.number({1: 1, 2: 4}[mode], signed=True) if mode else 0
        return Memory(REGISTERS[rm_extended], index, scale, displacement), register, digit

    def build(self, name, width=0, destination=None, source=None):
        """Return a decoded instruction with its exact consumed byte length."""
        return Instruction(name, width, destination, source, self.position)


BINARY = {0x85: "test", 0x89: "mov", 0x31: "xor", 0x39: "cmp", 0x01: "add", 0x29: "sub"}
SHORT_JUMP = {0x74: "je", 0x75: "jne", 0x72: "jb", 0x73: "jae", 0xEB: "jmp"}
CONDITIONS = {"je": (ZF, True), "jne": (ZF, False), "jae": (CF, False), "jb": (CF, True)}


def decode(source):
    """Decode only the integer, NOP and direct control encodings admitted by this fixture."""
    stream = Bytes(source)
    op, width = stream.take(), stream.width
    if op in BINARY:
        destination, operand, _ = stream.operands(width, width)
        assert isinstance(destination, str)
        return stream.build(BINARY[op], width, destination, operand)
    if op in SHORT_JUMP:
        return stream.build(SHORT_JUMP[op], source=stream.number(1, signed=True))
    if op == 0x8D:
        memory, destination, _ = stream.operands(width, width)
        assert width == 64 and isinstance(memory, Memory)
        return stream.build("lea", width, destination, memory)
    if op == 0x88:
        memory, operand, _ = stream.operands(8, 8)
        assert isinstance(memory, Memory)
        return stream.build("store", 8, memory, operand)
    if op == 0x83:
        destination, _, digit = stream.operands(width, width)
        assert isinstance(destination, str) and not stream.bits & 4
        return stream.build({0: "add", 4: "and", 7: "cmp"}[digit], width, destination,
                            stream.number(1, signed=True))
    if op == 0xFF:
        destination, _, digit = stream.operands(width, width)
        assert isinstance(destination, str) and digit == 0 and not stream.bits & 4
        return stream.build("inc", width, destination)
    if 0xB8 <= op <= 0xBF:
        assert width == 32
        destination = stream.reg(op - 0xB8 + (8 if stream.bits & 1 else 0), width)
        return stream.build("mov", width, destination, stream.number(4, signed=False))
    if op == 0xC3:
        assert stream.rex is None
        return stream.build("ret")
    if op == 0x66:
        assert stream.rex is None and stream.take() == 0x90
        return stream.build("nop")
    assert op == 0x0F
    extension = stream.take()
    if extension == 0x84:
        return stream.build("je", source=stream.number(4, signed=True))
    if extension == 0xB6:
        memory, destination, _ = stream.operands(8, width)
        assert isinstance(memory, Memory) and width == 32
        return stream.build("load", width, destination, memory)
    if extension == 0x95:
        destination, _, digit = stream.operands(8, 32)
        assert isinstance(destination, str) and digit == 0
        return stream.build("setne", 8, destination)
    assert extension == 0x1F
    memory, _, digit = stream.operands(width, width)
    assert isinstance(memory, Memory) and digit == 0
    return stream.build("nop")


def arithmetic(operation, width, left, right, flags):
    """Evaluate a normalized integer operation and its architecturally defined tracked flags."""
    modulus = 1 << width
    mask = modulus - 1
    sign = modulus >> 1
    left, right = left & mask, right & mask
    if operation in ("test", "and", "xor"):
        result = left ^ right if operation == "xor" else left & right
        carry, overflow = False, False
    elif operation in ("add", "inc"):
        raw = left + right
        result = raw & mask
        carry = bool(flags & CF) if operation == "inc" else raw >= modulus
        overflow = bool((left ^ result) & (right ^ result) & sign)
    else:
        assert operation in ("sub", "cmp")
        result = (left - right) & mask
        carry = left < right
        overflow = bool((left ^ right) & (left ^ result) & sign)
    result_flags = (CF if carry else 0) | (OF if overflow else 0)
    result_flags |= (ZF if result == 0 else 0) | (SF if result & sign else 0)
    result_flags |= PF if (result & 255).bit_count() % 2 == 0 else 0
    return result, result_flags | (flags & DF)


def transition(instruction, previous, read_byte, read_stack):
    """Predict the next integer registers, checked flags, and one explicit memory event."""
    values = {name: getattr(previous, name) for name in REGISTERS}
    flags = previous.eflags & (DEFINED | DF)
    operation, width = instruction.operation, instruction.width
    destination, operand = instruction.destination, instruction.source
    pc, event = previous.rip + instruction.length, None
    if operation == "ret":
        pc = read_stack(values["rsp"])
        values["rsp"] = (values["rsp"] + 8) & MASK
    elif operation == "jmp":
        pc += operand
    elif operation in CONDITIONS:
        mask, required = CONDITIONS[operation]
        if bool(flags & mask) == required:
            pc += operand
    elif operation == "store":
        event = ("write", destination.address(values), values[operand] & 255)
    elif operation == "load":
        address = operand.address(values)
        values[destination] = read_byte(address)
        event = ("read", address, values[destination])
    elif operation == "lea":
        values[destination] = operand.address(values)
    elif operation == "setne":
        values[destination] = (values[destination] & ~255) | int((flags & ZF) == 0)
    elif operation == "mov":
        value = values[operand] if isinstance(operand, str) else operand
        values[destination] = value & ((1 << width) - 1)
    elif operation != "nop":
        right = 1 if operation == "inc" else values[operand] if isinstance(operand, str) else operand
        result, flags = arithmetic(operation, width, values[destination], right, flags)
        if operation not in ("cmp", "test"):
            values[destination] = result
    return pc, values, flags, event
