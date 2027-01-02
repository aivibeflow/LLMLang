"""Exact wire and context census. Neither decoder nor verdicts live here."""

from itertools import product


def row(n):
    return "".join(f"{(1 if d == 2 else -1)*i} " for i in (1, 2, 3) if (d := n // 3 ** (i - 1) % 3)) + "0\n"


def cases():
    for a, b in product(range(27), repeat=2):
        q = ("p cnf 3 2\n" + row(a) + row(b)).encode()
        for h in ["1 2", "2 1"]:
            yield f"pair-{a}-{b}-{h[0]}", q, f"3 0 {h} 0\n".encode()
    q = b"p cnf 2 3\n1 -2 0\n2 0\n-1 0\n"
    start = b"4 1 0 1 2 0\n"
    for d, i, j in product(range(6), range(1, 6), range(1, 6)):
        erase = f"4 d {d} 0\n".encode() if d else b""
        yield f"derived-{d}-{i}-{j}", q, start + erase + f"5 0 {i} {j} 0\n".encode()
    for name, tail in {
        "unfinished": b"",
        "only-delete": b"4 d 2 0\n",
        "double-delete": b"4 d 2 2 0\n5 0 4 3 0\n",
        "stale-delete": b"4 d 2 0\n4 d 2 0\n5 0 4 3 0\n",
        "wrong-tag": b"3 d 2 0\n5 0 4 3 0\n",
        "multi-delete": b"4 d 1 2 0\n5 0 4 3 0\n",
    }.items():
        yield name, q, start + tail
    q = b"p cnf 1 2\n1 0\n-1 0\n"
    p = b"3 0 1 2 0\n"
    yield "unit", q, p
    yield "empty-query", b"p cnf 1 0\n", b"1 0 1 0\n"
    yield "empty-clause", b"p cnf 1 1\n0\n", b"2 0 1 0\n"
    for i in range(len(q)):
        yield f"qcut-{i}", q[:i], p
    for i in range(len(p)):
        yield f"pcut-{i}", q, p[:i]
    for i, x in enumerate([b"\xff", b"\x00", b" ", b"c x\n", b"4 0 1 2 0\n"]):
        yield f"proof-tail-{i}", q, p + x
        yield f"query-tail-{i}", q + x, p
    for i, x in enumerate(
        [
            b"3 0 1 2 4 0\n",
            b"3 0 3 0\n",
            b"4 0 1 2 0\n",
            b"3 0 0\n",
            b"3 0 1 2 0\r\n",
            b"03 0 1 2 0\n",
            b"3  0 1 2 0\n",
            b"3 0 1 0 2 0\n",
            b"3 1 0 -1 0\n4 0 1 2 0\n",
            b"3 2 0 1 2 0\n4 0 1 2 0\n",
            b"3 1 1 0 1 2 0\n4 0 1 2 0\n",
            b"3 0 1 2 0\n3 d 1 0\n",
            b"3 0 1 2 0\n4 1 0 1 0\n",
            b"3 0 1 2 0\x00\n",
            b"9" * 4000 + b" 0 1 2 0\n",
        ]
    ):
        yield f"bad-p-{i}", q, x
    for i, x in enumerate(
        [
            b"p cnf 3 1\n2 1 0\n",
            b"p cnf 1 1\n1 -1 0\n",
            b"p cnf 1 1\n2 0\n",
            q.replace(b"1 2", b"01 2"),
            q.replace(b"1 2", b"1 3"),
            q.replace(b"1 2", b"4 2"),
            q.replace(b"1 2", b"0 2"),
            q.replace(b"\n", b"\r\n"),
        ]
    ):
        yield f"bad-q-{i}", x, p
    for n in [32, 33]:
        yield f"rows-{n}", f"p cnf 1 {n}\n".encode() + b"1 0\n" * (
            n - 1
        ) + b"-1 0\n", f"{n+1} 0 1 {n} 0\n".encode()
    for n in [64, 65]:
        yield f"actions-{n}", q, (
            "".join(f"{j} 1 0 1 0\n" for j in range(3, n + 2)) + f"{n+2} 0 1 2 0\n"
        ).encode()
    for n in [1024, 1025]:
        yield f"query-bytes-{n}", q.ljust(n, b" "), p
    for n in [4096, 4097]:
        yield f"proof-bytes-{n}", q, b"3 0 1 2 " + b"1 " * 2043 + b"0\n" + b" " * (n - 4096)


def contexts():
    # Revision, scope, variables, premise, goal, polarity. Query asserts
    # the premise and the negation of the requested signed conclusion.
    for premise, goal, positive in product([1, -1, 2, -2], [1, -1, 2, -2], [0, 1]):
        ctx = (17, 5, 2, premise, goal, positive)
        neg = -goal if positive else goal
        q = f"p cnf 2 2\n{premise} 0\n{neg} 0\n".encode()
        for m in [-1, 0, 1, 2, 3, 4]:
            proof = b"3 0 1 2 0\n" if m < 0 else b""
            yield ctx, ctx, q, proof, m, "same"
        for i, v in enumerate([18, 6, 3, -premise, -goal, 1 - positive]):
            changed = list(ctx)
            changed[i] = v
            for m in [-1, 0, 1, 2, 3]:
                yield ctx, tuple(changed), q, b"3 0 1 2 0\n" if m < 0 else b"", m, f"changed-{i}"
        for m in [-1, 0, 1, 2, 3]:
            yield ctx, ctx, q.replace(b"2 2", b"3 2"), b"3 0 1 2 0\n" if m < 0 else b"", m, "query"
        yield ctx, ctx, q, b"3 0 1 3 0\n", -1, "wrong-proof"
        yield ctx, ctx, q, b"3 0 1 2 0\n", 0, "mixed"
