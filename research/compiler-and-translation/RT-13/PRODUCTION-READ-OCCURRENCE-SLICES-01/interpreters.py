"""Interpret the reached LLVM and x86-64 slice with a deterministic C observer model."""
import re

MASK = 2**32 - 1
CALLS = ("reset", "read", "write", "finish")


def word(value):
    return value & MASK


def signed(value):
    return value - 2**32 if value >= 2**31 else value


class Observer:
    def __init__(self):
        self.cell = None
        self.events = []
        self.calls = []

    def call(self, target, value, site):
        self.calls.append({"operation": target, "arg": value, "site": site})
        if target == "reset":
            assert value in range(3) and self.cell is None
            self.cell = value
            return 0
        if target == "read":
            assert value == 0 and self.cell is not None
            self.events.append(["read", self.cell])
            return self.cell
        if target == "write":
            assert value in range(3) and self.cell is not None
            self.cell = value
            self.events.append(["write", value])
            return 0
        assert target == "finish" and value == 0 and self.cell is not None
        frame = 0
        for kind, event in self.events:
            frame = frame * 32 + (10 if kind == "read" else 20) + event
        return frame * 4 + self.cell


def llvm_blocks(ir, export):
    pattern = rf"^define noundef i32 @{export}\(i32 noundef %arg_0, i32 noundef %arg_1, i32 noundef %arg_2\).*?^}}"
    match = re.search(pattern, ir, re.M | re.S)
    assert match, export
    blocks = {}
    for index, raw in enumerate(match[0].splitlines()[1:-1], 1):
        line = raw.split(";", 1)[0].strip()
        if line.endswith(":"):
            block = line[:-1]
            blocks[block] = []
        elif line:
            blocks[block].append((index, line))
    return blocks


def llvm_run(blocks, case, import_prefix):
    state = Observer()
    vals = {f"%arg_{index}": value for index, value in enumerate(case)}

    def operand(token):
        return vals[token] if token.startswith("%") else word(int(token))

    current, predecessor = "start", None
    for _ in range(len(blocks)):
        for index, line in blocks[current]:
            branch = re.fullmatch(r"br i1 (\S+), label %(\S+), label %(\S+)", line)
            if branch:
                condition, yes, no = branch.groups()
                next_ = yes if operand(condition) else no
                break
            if line.startswith("br label %"):
                next_ = line.removeprefix("br label %")
                break
            if line.startswith("ret i32 "):
                return operand(line.removeprefix("ret i32 ")), state.calls, state.events
            dest, expr = line.split(" = ", 1)
            call = re.fullmatch(r"tail call noundef i32 @(\w+)\(i32 noundef (\S+)\) #3", expr)
            binary = re.fullmatch(r"(add|shl|and)( nsw)? i(?:32|1) (\S+), (\S+)", expr)
            compare = re.fullmatch(r"icmp (ult|eq|ne) i32 (\S+), (\S+)", expr)
            overflow = re.fullmatch(r"tail call \{ i32, i1 \} @llvm.sadd.with.overflow.i32\(i32 (\S+), i32 (\S+)\)", expr)
            projection = re.fullmatch(r"extractvalue \{ i32, i1 \} (\S+), ([01])", expr)
            if call:
                name, arg = call.groups()
                assert name.startswith(import_prefix) and name.removeprefix(import_prefix) in CALLS
                vals[dest] = state.call(name.removeprefix(import_prefix), operand(arg), index)
            elif binary:
                operator, flag, left, right = binary.groups()
                left, right = operand(left), operand(right)
                if operator == "shl":
                    assert 0 <= right < 32
                    if flag:
                        assert -(2**31) <= signed(left) * 2**right < 2**31
                    result = left << right
                elif operator == "add":
                    assert flag is None
                    result = left + right
                else:
                    assert flag is None and left in (0, 1) and right in (0, 1)
                    result = left & right
                vals[dest] = word(result)
            elif compare:
                operation, left, right = compare.groups()
                x, y = operand(left), operand(right)
                vals[dest] = {"ult": x < y, "eq": x == y, "ne": x != y}[operation]
            elif expr.startswith("phi i32 "):
                branches = {block: value for value, block in re.findall(r"\[ (\S+), %(\S+) \]", expr)}
                vals[dest] = operand(branches[predecessor])
            elif overflow:
                left, right = map(operand, overflow.groups())
                summed = signed(left) + signed(right)
                vals[dest] = (word(summed), not -(2**31) <= summed < 2**31)
            elif projection:
                aggregate, member = projection.groups()
                vals[dest] = vals[aggregate][int(member)]
            else:
                raise AssertionError((current, line))
        else:
            raise AssertionError(("missing terminator", current))
        predecessor, current = current, next_
    raise AssertionError(("cyclic/unbounded IR", current))


def x86_slots(mode):
    targets = {}
    prefixes = set()
    for line in mode["provider_symbols"]:
        _, addr, size, kind, bind, _, section, name = line.split()
        assert kind == "FUNC" and bind == "LOCAL" and int(section) > 0 and int(size) > 0
        prefix, operation = name.rsplit("_", 1)
        assert prefix.startswith("llmlang_import_") and operation in CALLS
        prefixes.add(prefix + "_")
        targets[int(addr, 16)] = operation
    assert len(prefixes) == 1 and len(targets) == 4
    slots = {}
    for line in mode["relevant_relocations"]:
        slot, _, kind, target = line.split()
        assert kind == "R_X86_64_RELATIVE"
        slots[int(slot, 16)] = targets[int(target, 16)]
    assert len(slots) == 4
    return slots, prefixes.pop()


REGISTERS = {"edi": "rdi", "esi": "rsi", "edx": "rdx", "eax": "rax", "ebx": "rbx",
             "ebp": "rbp", "ecx": "rcx", "r12d": "r12", "r14d": "r14", "r15d": "r15"}
BYTE_REGISTERS = {"al": "rax", "cl": "rcx"}


def x86_run(slice_, case, slots):
    state = Observer()
    registers = dict(zip(("rdi", "rsi", "rdx"), case))
    blocks = {row["address"]: row for row in slice_["instructions"]}
    pc = slice_["address"]
    zero, carry, overflow = None, None, None
    stack = []

    def read(token):
        if token in REGISTERS:
            return registers[REGISTERS[token]] & MASK
        if token in BYTE_REGISTERS:
            return registers.get(BYTE_REGISTERS[token], 0) & 255
        return int(token, 0)

    def write(token, value):
        if token in REGISTERS:
            registers[REGISTERS[token]] = word(value)
        else:
            base = BYTE_REGISTERS[token]
            registers[base] = (registers.get(base, 0) & ~255) | (value & 255)

    for _ in range(len(blocks)):
        row = blocks[pc]
        encoded = bytes.fromhex(row["bytes"])
        next_ = pc + len(encoded)
        mnemonic, *operands = row["text"].split(None, 1)
        ops = operands[0].split("#", 1)[0].strip() if operands else ""
        items = ops.split(",")
        if mnemonic == "call":
            assert encoded[:2] == b"\xff\x15" and len(encoded) == 6
            displacement = int.from_bytes(encoded[2:], "little", signed=True)
            slot = next_ + displacement
            assert int(operands[0].split("#", 1)[1].split()[0], 16) == slot
            value = state.call(slots[slot], read("edi"), pc - slice_["address"])
            for volatile in ("rax", "rcx", "rdx", "rsi", "rdi"):
                registers.pop(volatile, None)
            write("eax", value)
            zero, carry, overflow = None, None, None
        elif mnemonic == "mov":
            dest, source = items
            write(dest, read(source))
        elif mnemonic == "lea":
            dest, source = items
            source_parts = re.fullmatch(r"\[(r\w+)(?:\*(4))?([+-]0x[a-f0-9]+)\]", source)
            assert source_parts, source
            base, scale, disp = source_parts.groups()
            write(dest, registers[base] * int(scale or 1) + int(disp, 16))
        elif mnemonic in ("add", "cmp"):
            dest, source = items
            if dest == "rsp":
                assert mnemonic == "add" and read(source) == 8 and stack.pop() == "rax"
            else:
                a, b = read(dest), read(source)
                if mnemonic == "cmp":
                    zero, carry, overflow = a == b, a < b, False
                else:
                    summed = signed(a) + signed(b)
                    overflow = not -(2**31) <= summed < 2**31
                    zero = word(summed) == 0
                    carry = a + b > MASK
                    write(dest, summed)
        elif mnemonic in ("or", "xor", "shl"):
            dest, source = items
            if mnemonic == "xor":
                assert dest == source
                result = 0
            elif mnemonic == "or":
                result = read(dest) | read(source)
            else:
                result = read(dest) << read(source)
            write(dest, result)
            zero, carry, overflow = result == 0, False, False
        elif mnemonic in ("sete", "setne"):
            assert zero is not None
            write(ops, int(zero if mnemonic == "sete" else not zero))
        elif mnemonic in ("ja", "jne", "jb", "jo", "jmp"):
            target = int(ops.split()[0], 16)
            opcode = {"ja": 0x77, "jne": 0x75, "jb": 0x72, "jo": 0x70, "jmp": 0xeb}[mnemonic]
            assert len(encoded) == 2 and encoded[0] == opcode
            assert target == next_ + int.from_bytes(encoded[1:], "little", signed=True)
            if mnemonic in ("ja", "jne"):
                assert zero is not None
            if mnemonic in ("ja", "jb"):
                assert carry is not None
            if mnemonic == "jo":
                assert overflow is not None
            condition = {"ja": not carry and not zero, "jne": not zero, "jb": carry,
                         "jo": overflow, "jmp": True}[mnemonic]
            if condition:
                next_ = target
        elif mnemonic == "push":
            stack.append(ops)
        elif mnemonic == "pop":
            assert stack.pop() == ops
        elif mnemonic == "ret":
            assert not stack
            return read("eax"), state.calls, state.events
        else:
            raise AssertionError((pc, row))
        pc = next_
    raise AssertionError("non-returning x86 slice")
