"""Native API client or fixed-image x86-64 interpreter, one blocking RPC at a time."""
import json
from pathlib import Path
import struct
import sys


def rpc(*request):
    print(json.dumps(request), flush=True)
    return json.loads(input())


def native(offset):
    fd, _ = rpc("open", "cloud/report", 0)
    a = rpc("read", fd, 1)
    result = rpc("pread", fd, 1, offset)
    b = rpc("read", fd, 1)
    rpc("close", fd)
    fresh, _ = rpc("open", "cloud/report", 0)
    v2 = rpc("read", fresh, 3)
    rpc("close", fresh)
    return [a, result, b, v2]


def elf(offset):
    image = bytes.fromhex(Path("reader.hex").read_text())
    pc = struct.unpack_from("<Q", image, 24)[0] - 0x400000
    ram = bytearray(image[4096:])
    regs = [0]*16
    output = []
    for _ in range(128):
        op = image[pc:pc+2]
        if op[0] in (72, 73) and 184 <= op[1] <= 191:
            regs[8*(op[0]-72)+op[1]-184] = struct.unpack_from("<q", image, pc+2)[0]
            pc += 10
        elif op == b"\x48\xa3":
            dest = struct.unpack_from("<Q", image, pc+2)[0] - 0x401000
            struct.pack_into("<q", ram, dest, regs[0])
            pc += 10
        elif image[pc:pc+4] == b"\x4c\x8b\x14\x25":
            addr = struct.unpack_from("<I", image, pc+4)[0] - 0x401000
            regs[10] = struct.unpack_from("<q", ram, addr)[0]
            pc += 8
        elif op == b"\x0f\x05":
            pc += 2
            nr, fd, buf, count = regs[0], regs[7], regs[6]-0x401000, regs[2]
            if nr == 60 and fd == 0:
                return output
            if nr == 257 and fd == -100:
                path = ram[buf:].split(b"\0")[0].decode()
                regs[0], _ = rpc("open", path, count)
            elif nr in (32, 3):
                regs[0], _ = rpc("dup" if nr == 32 else "close", fd)
            elif nr == 1 and fd == 1:
                output.append(ram[buf:buf+count].hex())
                regs[0] = count
            elif nr == 0 and fd == 0 and count == 8:
                struct.pack_into("<q", ram, buf, offset)
                regs[0] = 8
            elif nr in (0, 17):
                request = ["read", fd, count] if nr == 0 else ["pread", fd, count, regs[10]]
                regs[0], text = rpc(*request)
                ram[buf:buf+len(text)] = text.encode()
            else:
                raise ValueError(nr)
        else:
            raise ValueError(op)
    raise RuntimeError("instruction budget")


mode, position = sys.argv[1:]
print(json.dumps(["done", (native if mode == "native" else elf)(int(position))]), flush=True)
