"""Candidate for this exact pinned static ELF. No guest call reaches a host syscall."""

import struct

from unicorn import (Uc, UC_ARCH_X86, UC_MODE_64, UC_HOOK_INSN, UC_HOOK_CODE,
                     UC_PROT_READ, UC_PROT_WRITE, UC_PROT_EXEC)
from unicorn.x86_const import (UC_X86_INS_SYSCALL, UC_X86_REG_RAX, UC_X86_REG_RDI,
                              UC_X86_REG_RSI, UC_X86_REG_RDX, UC_X86_REG_R10)

MASK = (1 << 64) - 1


def execute(image, content):
    cpu = Uc(UC_ARCH_X86, UC_MODE_64)
    entry, table = struct.unpack_from("<QQ", image, 24)
    stride, count = struct.unpack_from("<HH", image, 54)
    regions = []
    for i in range(count):
        kind, flags, offset, addr, _, size, span, _ = struct.unpack_from(
            "<II6Q", image, table + stride*i)
        if kind == 0x6474e551:
            continue
        if kind != 1 or size != span or not 0 < span <= 4096 - (addr % 4096):
            raise ValueError("unsupported layout")
        perm = {4: UC_PROT_READ, 5: UC_PROT_READ | UC_PROT_EXEC,
                6: UC_PROT_READ | UC_PROT_WRITE}[flags]
        cpu.mem_map(addr & ~4095, 4096, perm)
        cpu.mem_write(addr, image[offset:offset+size])
        regions.append([addr, size, flags])

    def valid(ptr, n, writing=False):
        return any(lo <= ptr and ptr+n <= lo+length and (not writing or flags == 6)
                   for lo, length, flags in regions)

    # Descriptor slots share a mutable open-file description after dup.
    files = {}
    output = bytearray()
    trace = []
    pending = []
    exits = []

    def operation(nr, fd, ptr, size, offset):
        if nr == 257:
            if fd != (-100 & MASK) or size != 0:
                raise ValueError("unsupported open")
            if not valid(ptr, 7):
                return -14
            if bytes(cpu.mem_read(ptr, 7)) != b"report\0":
                return -2
            new = next(n for n in range(3, 8) if n not in files)
            files[new] = [0]
            return new
        if nr == 60:
            exits.append(fd)
            cpu.emu_stop()
            return None
        if nr == 1 and fd == 1:
            if not valid(ptr, size):
                return -14
            output.extend(cpu.mem_read(ptr, size))
            return size
        if nr not in (0, 1, 3, 8, 17, 32):
            raise ValueError("unsupported number")
        if fd not in files or nr == 1:
            return -9
        ref = files[fd]
        if nr == 32:
            new = next(n for n in range(3, 8) if n not in files)
            files[new] = ref
            return new
        if nr == 3:
            del files[fd]
            return 0
        if nr == 8:
            if (ptr, size) != (0, 1):
                raise ValueError("only position queries")
            return ref[0]
        if not valid(ptr, size, True):
            return -14
        start = offset if nr == 17 else ref[0]
        data = content[start:start+size]
        if data:
            cpu.mem_write(ptr, data)
        if nr == 0:
            ref[0] += len(data)
        return len(data)

    def instruction(machine, pc, size, unused):
        if size == 2 and bytes(machine.mem_read(pc, 2)) == b"\x0f\x05":
            pending.append(pc)

    def dispatch(machine, unused):
        if len(pending) != 1:
            raise ValueError("unpaired instruction")
        args = [machine.reg_read(reg) for reg in
                (UC_X86_REG_RAX, UC_X86_REG_RDI, UC_X86_REG_RSI, UC_X86_REG_RDX, UC_X86_REG_R10)]
        result = operation(*args)
        trace.append([pending.pop(), args, result, [[k, v[0]] for k, v in files.items()]])
        if result is not None:
            machine.reg_write(UC_X86_REG_RAX, result & MASK)

    cpu.hook_add(UC_HOOK_CODE, instruction)
    cpu.hook_add(UC_HOOK_INSN, dispatch, None, 1, 0, UC_X86_INS_SYSCALL)
    cpu.emu_start(entry, 0, timeout=2000000, count=1000)
    return dict(stdout=output.hex(), stderr="", exits=exits, trace=trace,
                pending=pending, layout=regions)
