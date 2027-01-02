"""Observe an isolated QEMU TCG child over its local debugger pipes."""

import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import time
from types import SimpleNamespace

from build import HERE, PREV, RT, digest, execute, load, pair


class Guest:
    """Use only execution control, virtual breakpoints and register/memory reads."""

    def __init__(self, process):
        self.reader = process.stdout
        self.writer = process.stdin

    def command(self, text):
        data = text.encode()
        self.writer.write(b"$" + data + b"#%02x" % (sum(data) % 256))
        self.writer.flush()
        if self.reader.read(2) != b"+$":
            raise RuntimeError("debugger acknowledgement")
        reply = bytearray()
        while len(reply) < 65536:
            ch = self.reader.read(1)
            if not ch:
                raise EOFError(text)
            if ch == b"#":
                break
            reply.extend(ch)
        if int(self.reader.read(2), 16) != sum(reply) % 256:
            raise ValueError("packet checksum")
        self.writer.write(b"+")
        self.writer.flush()
        return reply.decode()

    def breakpoint(self, addr, enabled=True):
        assert self.command(f"{'Z' if enabled else 'z'}1,{addr:x},1") == "OK"

    def stop(self, addr):
        reply = self.command("c")
        if not reply.startswith(("T05", "S05")):
            raise ValueError(reply)
        regs = bytes.fromhex(self.command("g"))
        pc = struct.unpack_from("<Q", regs, 128)[0]
        if pc != addr:
            raise RuntimeError(f"unexpected stop {pc:#x}, expected {addr:#x}")
        return regs[:148]

    def memory(self, addr, length):
        result = bytes.fromhex(self.command(f"m{addr:x},{length:x}"))
        if len(result) != length:
            raise ValueError("short memory read")
        return result


def capture(proc, out, n, init, cut):
    guest = Guest(proc)
    point = 0x402144 if n == 32 else 0x402147
    guard = 0x402122 if n == 32 else 0x402125
    guest.breakpoint(0x400000)
    regs = guest.stop(0x400000)
    info = struct.unpack_from("<Q", regs, 40)[0]  # RDI
    page = b"".join(guest.memory(info+i, 1024) for i in range(0,4096,1024))
    guest.breakpoint(0x400000, False)
    guest.breakpoint(0x40000c)
    guest.breakpoint(point)
    with (out / "pairs.bin").open("xb", buffering=0) as log:
        for directory in (out, out.parent):
            fd = os.open(directory, os.O_RDONLY | os.O_DIRECTORY)
            try:
                os.fsync(fd)
            finally:
                os.close(fd)
        previous = hashlib.sha256(init).digest()

        def save(payload):
            nonlocal previous
            body = struct.pack("<Q", time.monotonic_ns()-start) + payload
            previous = hashlib.sha256(previous + body).digest()
            if log.write(body + previous) != len(body)+32:
                raise OSError("incomplete checkpoint")
            os.fsync(log.fileno())

        start = time.monotonic_ns()
        save(regs + page)
        for i in range(n):
            regs = guest.stop(point)
            state = guest.memory(0x406000, 64)
            rows = guest.memory(0x406040 + 488*i, 488)
            if struct.unpack_from("<Q", state, 16)[0] != 2*(i+1):
                raise ValueError("unexpected pair index")
            save(regs + state + rows)
            if cut and i == 7:
                raise InterruptedError("development interruption after eight durable pairs")
            if i+1 < n:
                guest.breakpoint(point, False)
                # An interrupt can return to the same instruction. Cross
                # a distinct loop head before rearming the pair breakpoint.
                guest.breakpoint(guard)
                next_regs = guest.stop(guard)
                assert struct.unpack_from("<Q", next_regs, 8)[0] == i+2
                guest.breakpoint(guard, False)
                guest.breakpoint(point)
        guest.breakpoint(point, False)
        save(guest.stop(0x40000c) + guest.memory(0x406000, 64))
    print(json.dumps(dict(pairs=n, elapsed_ns=time.monotonic_ns()-start,
                          final_digest=previous.hex())))


def run(n, revision, work, grub, tcg, out, *, cut=False):
    pins = load(HERE / "pins.json")
    kernel, image = work / "build/kernel.elf", work / str(n) / "root.elf"
    assert digest(kernel) == pins["kernel"] and digest(image) == pins[str(n)]
    config = work / "build/gen_config/kernel/gen_config.json"
    assert digest(config) == pins["config"]
    tools = {k: grub / "usr/bin" / k for k in ("genisoimage", "isoinfo", "grub-mkimage")}
    tools.update(qemu=tcg / "usr/bin/qemu-system-x86_64", bios=tcg / "usr/share/seabios/bios-256k.bin")
    known = load(RT / "SEL4-X64-BOOT-QUALIFICATION-01/evidence.json")["tools_sha256"]
    lib = tcg / "usr/lib/x86_64-linux-gnu"
    assert digest(lib / "libslirp.so.0") == pins["slirp"]
    for name, path in tools.items():
        assert digest(path) == known[name]
    out.mkdir()
    iso, hashes = pair["media"](out, SimpleNamespace(grub_tools=grub), tools, kernel, image)
    argv = [str(tools["qemu"]), "-L", str(tcg / "usr/share/qemu"), "-bios", str(tools["bios"]),
            "-machine", "pc,accel=tcg", "-cpu", "max", "-m", "256M", "-smp", "1",
            "-display", "none", "-vga", "none", "-monitor", "none", "-nic", "none",
            "-no-reboot", "-serial", "file:serial.log", "-boot", "d", "-cdrom", str(iso),
            "-S", "-gdb", "stdio"]
    init = json.dumps(dict(revision=revision, count=n, media=hashes, argv=argv,
                           config=digest(config), tools={k: digest(v) for k,v in tools.items()}),
                      indent=2).encode()
    with (out / "identity.json").open("xb") as identity:
        identity.write(init)
        identity.flush()
        os.fsync(identity.fileno())
    env = pair["ENV"] | {"LD_LIBRARY_PATH": str(lib)}
    with (out / "qemu.stderr").open("xb") as err, subprocess.Popen(
            argv, cwd=out, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=err) as vm:
        try:
            capture(vm, out, n, init, cut)
        finally:
            vm.terminate()
            vm.wait(timeout=10)


if __name__ == "__main__":
    mode, rev, *paths = sys.argv[1:]
    if not __debug__ or mode not in ("dev", "dev-cut", "registered"):
        raise ValueError("requires assertions and an explicit mode")
    if mode == "registered":
        assert execute(["git", "rev-parse", "HEAD"], HERE).decode().strip() == rev
        assert not execute(["git", "status", "--porcelain"], HERE)
        assert not execute(["git", "diff", "--name-only", load(HERE/"pins.json")["base"],
                            rev, "--", PREV], HERE)
    run(10000 if mode == "registered" else 32, rev, *(Path(p).resolve() for p in paths),
        cut=mode == "dev-cut")
