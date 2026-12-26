"""Offline evidence for the proposed Linux 0006 boundary. No provider registration."""

import argparse
import hashlib
from pathlib import Path
import re
import subprocess

# Upstream adc218676eef25575469234709c2d87185ca223a and the comparison build
# described in implementation-080-pipe-frame.md.
PINS = {
    "src/arch/x86/entry/syscalls/syscall_64.tbl": "980ce3115028c71c5618e7864d262017bde8103bcfe7b413147a14fd312c92ac",
    "src/include/uapi/asm-generic/poll.h": "800ec73ce21e427587fda77b35a804f522d9e4a18eef87d516e10d1b28fc8b90",
    "src/include/uapi/asm-generic/fcntl.h": "0908276bc4c3da9314d4986bd07c19f9ce8f403f602d40a8be0599249db95515",
    "src/fs/pipe.c": "a9c48d85993a1a5bc1c293f0dd8ea94e1f7cabe029d17e04a06faa60ade4ccf7",
    "src/fs/select.c": "72c1bc009a59831c31af544cbc5f1aef0dde6e0b647522349bb08f7e1936de9c",
    "src/fs/file.c": "b7941baea1a17ce6bedc84fdf7096ecf4963ff0ee65929ed620a6b56401be99b",
    "src/fs/open.c": "587769343f2fc32552fb8593138c72f47110de8b7933f921a0bf9b627282b59a",
    "src/fs/read_write.c": "81883d53d3c5fc03f6bc96c3dc9ca85418f792f3aee698e8452c1da56753dbfc",
    "src/arch/x86/kernel/signal.c": "2d2ffe66b706dd6acbbcebfe6272888eb05fe61bb43e3e2b32b054a238fe5f77",
    "build/.config": "c5ddc841f60a52b9facfccc91adbc6d0bd9140b7963aeb8a0833ef7e4c3ce497",
    "build/fs/pipe.o": "d14708bc06a95b523d531353266a8ebc60cb35ff390417793cba3c7a6c4d0d5c",
    "build/fs/select.o": "85c09f4935bd128d03cda2f47415ecaf322e4fb392ee6e83969e0286aad33ea9",
    "build/vmlinux": "6cb2774eb586283e7c15db8747dc49e4b56e431d3cbe32aedd80d529ad6b05fe",
}

# Instruction landmarks in disassembly order, including both outcomes.
SITES = {
    "__x64_sys_pipe2": ["<do_pipe2>"],
    "do_pipe2": [
        "<__do_pipe_flags>",
        "ba 08 00 00 00",
        "<_copy_to_user>",
        "74 28",
        "<fput>",
        "<fput>",
        "<put_unused_fd>",
        "<put_unused_fd>",
        "<fd_install>",
        "<fd_install>",
    ],
    "__x64_sys_poll": ["<do_sys_poll>", "3d fe fd ff ff", "4c 89 a0 e8 02 00 00"],
    "do_sys_poll": ["<_copy_from_user>", "<poll_freewait>", "66 89 77 06", "48 83 44 24 40 08"],
    "do_restart_poll": ["4c 8b 47 10", "<do_sys_poll>"],
}


def check(root):
    for file, expected in PINS.items():
        with (root / file).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != expected:
                raise ValueError("changed comparison input " + file)
    src = root / "src"
    rows = [
        line.split() for line in (src / "arch/x86/entry/syscalls/syscall_64.tbl").read_text().splitlines()
    ]
    for n, role in [(0, "read"), (1, "write"), (3, "close"), (7, "poll"), (293, "pipe2")]:
        assert [str(n), "common", role, "sys_" + role] in rows
    uapi = src / "include/uapi"
    flags = (uapi / "asm-generic/fcntl.h").read_text()
    assert int(re.search(r"^#define\s+O_CLOEXEC\s+(\d+)", flags, re.M)[1], 8) == 524288
    subprocess.run(
        ["gcc", "-std=c11", "-m64", "-nostdinc", "-I", str(uapi), "-fsyntax-only", "-x", "c", "-"],
        input=b"""
#include <asm-generic/poll.h>
#define FIELD(f, t, n) _Static_assert(__builtin_offsetof(struct pollfd,f)==n && _Generic(((struct pollfd*)0)->f, t:1, default:0), #f)
_Static_assert(sizeof(long)==8 && sizeof(int[2])==8 && _Alignof(int[2])==4, "pair");
_Static_assert(POLLIN==1 && sizeof(struct pollfd)==8 && _Alignof(struct pollfd)==4, "poll");
FIELD(fd,int,0);
FIELD(events,short,4);
FIELD(revents,short,6);
""",
        check=True,
        timeout=15,
    )
    for symbol, sites in SITES.items():
        asm = subprocess.check_output(
            ["objdump", "-d", "--disassemble=" + symbol, str(root / "build/vmlinux")], text=True, timeout=20
        )
        for site in sites:
            _, match, asm = asm.partition(site)
            assert match, (symbol, site)
    print(
        len(PINS),
        "pinned inputs, LP64 layout and",
        sum(map(len, SITES.values())),
        "instruction landmarks checked. Release remains unproved.",
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    if not __debug__:
        parser.error("requires assertions")
    check(parser.parse_args().root.resolve())
