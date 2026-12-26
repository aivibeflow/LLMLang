"""Conditional stream invariants and a negative Linux deployment check for 0008."""

import argparse
import ast
import hashlib
import json
from pathlib import Path
import re
import subprocess

import z3 as z

from check_pipe_image import PINS

SOURCES = {
    "0004-syscall-echo": "f3acba00a075476df6fca98b056c3272bcc94a687422aed4b048060e4bdf0ef4",
    "0005-syscall-copy": "dbc993f8e4c39756e84ff78869d4ee5b40400c3eb4b3d799df39ba01672f22f4",
    "0008-syscall-tcp-echo": "11d5164939895dbbcaa2e222816466079fd8babf4008b4af0d783c29d33a67bf",
}
TABLE = "src/arch/x86/entry/syscalls/syscall_64.tbl"
IMAGE = {
    **{k: PINS[k] for k in [TABLE, "build/.config", "build/vmlinux"]},
    "src/net/socket.c": "26573c98db58359bd892a3db6664efd27674d765db2c6377b2c126e03e54c5e2",
    "src/net/ipv4/af_inet.c": "4a055450bbb5d8e578ca2f44e4be31e262d1ced7b2fee9b129027b499ec98eac",
    "src/include/uapi/linux/in.h": "3bb445c8af184c6aaf286ac3e72875e2062b139d2c4229adc0a03ed9db0a628b",
}


def check_image(root):
    for name, expected in IMAGE.items():
        with (root / name).open("rb") as f:
            if hashlib.file_digest(f, "sha256").hexdigest() != expected:
                raise ValueError("changed input " + name)
    assert "# CONFIG_NET is not set" in (root / "build/.config").read_text().splitlines()
    table = [line.split() for line in (root / TABLE).read_text().splitlines()]
    for number, name in [
        (41, "socket"),
        (42, "connect"),
        (43, "accept"),
        (49, "bind"),
        (50, "listen"),
        (51, "getsockname"),
    ]:
        assert [str(number), "common", name, "sys_" + name] in table
        symbol = "__x64_sys_" + name
        asm = subprocess.check_output(
            ["objdump", "-d", "--disassemble=" + symbol, str(root / "build/vmlinux")], text=True, timeout=15
        )
        code = [
            bytes.fromhex(line.split("\t")[1]) for line in asm.splitlines() if re.match("^[0-9a-f]+:", line)
        ]
        # mov $-ENOSYS,%rax ; ret
        assert code == [bytes.fromhex("48 c7 c0 da ff ff ff"), b"\xc3"], (symbol, code)
    print("Comparison image has six ENOSYS stubs. No TCP success evidence.")


def query(expected, *constraints):
    solver = z.Solver()
    solver.set(timeout=10000)
    solver.add(*constraints)
    status = solver.check()
    assert status == expected, (status, constraints)


def check_streams():
    sources = []
    for name, expected in SOURCES.items():
        raw = (Path(__file__).resolve().parents[2] / "draft/examples" / name / "functions.json").read_bytes()
        assert hashlib.sha256(raw).hexdigest() == expected
        sources.append(json.loads(raw)[0]["canonicalBody"])
    echo, copy, tcp = sources
    message = ast.literal_eval(re.search(r"let message = (b.*?);", tcp)[1])
    n = len(message)
    assert n == 19 and message[-3:] == bytes([0, 255, 10])
    capacities = []
    for body in [echo, copy]:
        assert "&buffer[sent..count], count - sent" in body
        capacities.append(int(re.search(r"buffer = \[0_u8; (\d+)\]", body)[1]))
    assert capacities == [8192, 16384]
    assert re.findall(r"let mut (?:received|response) = \[0_u8; (\d+)\]", tcp) == [str(n)] * 2

    # An arbitrary byte of each successful send lies inside THIS read's
    # reported prefix. Retry leaves the range unchanged. No fairness premise.
    size, total, pos, step, i = z.Ints("size total pos step i")
    loop = z.And(z.Or(*[size == k for k in [*capacities, n]]), 0 <= pos, pos < total, total <= size)
    offset = z.And(0 <= i, i < total - pos)
    query(z.unsat, loop, offset, z.Or(pos + i < 0, pos + i >= total, pos + i >= size))
    next_pos = z.If(step == -4, pos, pos + step)
    progress = z.And(step > 0, step <= total - pos)
    query(
        z.unsat,
        loop,
        z.Or(step == -4, progress),
        z.Or(
            next_pos < pos,
            next_pos > total,
            next_pos >= 2**64,
            z.And(progress, total - next_pos >= total - pos),
        ),
    )
    query(z.sat, loop, total < size, i == total - pos, i < size - pos, pos + i >= total)
    query(z.sat, loop, step > total - pos, next_pos > size)

    # Induction for either TCP receive route at byte i. 'fresh' records
    # provenance for that byte from this route, not language initialization.
    # No requirement that the peer actually sends the expected payload.
    fresh = z.Bool("fresh")
    slot = z.And(0 <= i, i < n)
    invariant = z.And(slot, 0 <= pos, pos < n, fresh == (i < pos))
    query(z.unsat, slot, pos == 0, z.BoolVal(False) != (i < pos))
    wrote = z.And(i >= pos, i < pos + step)
    after = z.If(step == -4, fresh, z.Or(fresh, wrote))
    query(z.unsat, invariant, total == n, z.Or(step == -4, progress), after != (i < next_pos))
    query(z.unsat, invariant, total == n, progress, next_pos == n, z.Not(after))
    # A count without its store premise or a clobbered prefix breaks induction.
    query(z.sat, invariant, total == n, progress, next_pos == n, z.Not(fresh))
    query(z.sat, invariant, total == n, progress, next_pos == n, i < pos, z.Not(wrote))

    # On a path reaching stdout, both comparisons succeeded. Project an
    # arbitrary byte of the response and show that the slice cannot expose
    # stale tail data. The second write route uses message, not received.
    payload = z.Array("message", z.IntSort(), z.BitVecSort(8))
    response = z.Array("response", z.IntSort(), z.BitVecSort(8))
    assert "(server, client, &mut response)" in tcp and "&*bytes != message" in tcp
    assert "&response[sent..], slice::len(response) - sent" in tcp
    match = [payload[k] == v for k, v in enumerate(message)]
    equal = [response[k] == payload[k] for k in range(n)]
    query(z.unsat, *match, *equal, loop, total == n, offset, response[pos + i] != payload[pos + i])
    query(z.sat, *match, *equal[:-1], response[n - 1] != payload[n - 1])

    # getsockname can report the original length even on truncation.
    # Require a released, full store and exact native length before connect.
    available, reported = z.Ints("available reported")
    copied = z.If(available < reported, available, reported)
    query(z.unsat, available == 16, reported == 16, z.Or(copied != 16, reported > available))
    query(z.sat, available == 16, reported > 16, copied == 16, reported > available)
    # Exact conditional cleanup. Successive assignments of status = 1
    # cannot clear an earlier failure, even with later successful closes.
    assert "if server >= 0 && unsafe { close(server as U32) } < 0" in tcp
    assert "if client >= 0 && unsafe { close(client as U32) } < 0" in tcp
    assert "if unsafe { close(listener as U32) } < 0" in tcp
    client, server, exchanged = z.Bools("client server exchanged")
    sc, cc, lc = z.Ints("server_close client_close listener_close")
    status = z.If(exchanged, 0, 1)
    for live, word in [(server, sc), (client, cc), (True, lc)]:
        status = z.If(z.And(live, word < 0), 1, status)
    query(
        z.unsat,
        z.Implies(exchanged, server),
        z.Implies(server, client),
        (status == 0) != z.And(exchanged, sc >= 0, cc >= 0, lc >= 0),
    )
    print("8 stream and extent checks, 6 counterexample controls passed.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--image", type=Path)
    if not __debug__:
        parser.error("requires assertions")
    args = parser.parse_args()
    check_streams()
    if args.image:
        check_image(args.image.resolve())
