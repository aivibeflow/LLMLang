"""Build one static x86-64 Linux ELF from literal direct syscall instructions."""
import struct
from pathlib import Path

base, data = 0x400000, 0x401000
code = bytearray()


def mov(reg, value):
    code.extend(bytes([0x49 if reg >= 8 else 0x48, 0xb8 + reg % 8]))
    code.extend(struct.pack("<q", value))


def call(number, fd, buf=0, count=0, slot=None):
    mov(0, number)
    mov(7, fd)
    mov(6, buf)
    mov(2, count)
    code.extend(b"\x0f\x05")
    if slot is not None:
        code.extend(b"\x48\xa3" + struct.pack("<Q", data + 16 + 8*slot))


# The private fixture starts with only stdin/stdout/stderr. First free fd is 3.
call(257, -100, data+112, 0, 0)
call(32, 3, slot=1)
call(0, 3, data+8, 1, 2)
call(1, 1, data+8, 32)                  # open barrier
call(0, 0, data, 8)
code.extend(b"\x4c\x8b\x14\x25" + struct.pack("<I", data))  # r10 = offset
call(17, 4, data+9, 1, 3)
call(0, 4, data+10, 1, 4)
call(3, 3, slot=5)
call(0, 3, data+11, 1, 6)
call(3, 4, slot=7)
call(257, -100, data+112, 0, 8)
call(0, 3, data+12, 3, 9)
call(3, 3, slot=10)
call(1, 1, data+8, 96)
call(60, 0)

header = struct.pack("<16sHHIQQQIHHHHHH", b"\x7fELF\x02\x01\x01", 2, 62, 1,
                     base+176, 64, 0, 0, 64, 56, 2, 0, 0, 0)
for flags, offset, size in [(5, 0, 4096), (6, 4096, 128)]:
    header += struct.pack("<IIQQQQQQ", 1, flags, offset, base+offset, base+offset,
                          size, size, 4096)
image = (header + code).ljust(4096, b"\0") + bytes(112) + b"cloud/report".ljust(16, b"\0")
if __name__ == "__main__":
    print(image.hex())
