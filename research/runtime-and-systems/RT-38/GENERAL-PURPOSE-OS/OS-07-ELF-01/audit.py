"""Independent wire predictions and literal descriptor history for the frozen ELF."""

from copy import deepcopy
import json
from pathlib import Path
import struct
import sys

from pin import identify


class Reject(ValueError):
    pass


def eq(actual, expected, reason):
    if json.dumps(actual, sort_keys=True) != json.dumps(expected, sort_keys=True):
        raise Reject(reason)


RETURNS = [-2, 3, 4, 1, 1, 1, 1, 1, 2, -14, 2, 0, -9, 0, -9, 1, 0, 3, 0, -9]
DATA = 0x40300e
BUF = DATA + 160
CWD = 2**64 - 100
ARGS = [
    [257, CWD, 0x402007, 0, 0], [257, CWD, 0x402000, 0, 0], [32, 3, 0, 0, 0],
    [0, 3, BUF, 1, 0], [8, 4, 0, 1, 0], [17, 4, BUF+1, 1, 2],
    [8, 3, 0, 1, 0], [0, 4, BUF+2, 1, 0], [8, 3, 0, 1, 0],
    [0, 4, 0, 1, 0], [8, 3, 0, 1, 0], [17, 3, BUF+3, 1, 3],
    [1, 3, BUF, 1, 0], [3, 3, 0, 0, 0], [0, 3, BUF+4, 1, 0],
    [0, 4, BUF+5, 1, 0], [0, 4, BUF+6, 1, 0], [8, 4, 0, 1, 0],
    [3, 4, 0, 0, 0], [3, 4, 0, 0, 0], [1, 1, DATA, 168, 0],
    [1, 1, DATA+168, 8, 0], [60, 0, DATA+168, 8, 0]
]
PC = [0x401025 + 40*i for i in range(20)] + [0x40133d, 0x40135c, 0x40136d]
OFFSETS = [None, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3] + [None]*5


def check_service(r):
    eq(r["layout"], [[0x400000, 344, 4], [0x401000, 879, 5],
                     [0x402000, 14, 4], [DATA, 176, 6]], "layout")
    eq(r["pending"], [], "pending")
    eq(len(r["trace"]), 23, "calls")
    for i, (pc, args, result, files) in enumerate(r["trace"]):
        eq(pc, PC[i], "pc")
        eq(args, ARGS[i], "register")
        eq(result, (RETURNS + [168, 8, None])[i], "return")
        slots = [d for d, start, end in [(3, 1, 13), (4, 2, 18)] if start <= i < end]
        eq(files, [[d, OFFSETS[i]] for d in slots], "offset")


def check(rows, label, source, cfg):
    eq(len(rows), 9, "coverage")
    eq(rows[0], dict(source=source, label=label, wheel=cfg["wheel_digest"]), "source")
    for row, cmd in zip(rows[1:3], [
            ["/usr/bin/as", "--64", "client.s", "-o", "client.o"],
            ["/usr/bin/ld", "-static", "--build-id=none", "-z", "noexecstack",
             "-o", "client", "client.o"]]):
        eq(row, dict(command=cmd, code=0, out="", err=""), "build")
    eq(rows[3], dict(image=cfg["image"], size=9208, library=cfg["library_digest"]), "image")
    cost = 0
    for j, row in enumerate(rows[4:8]):
        arm = ("linux", "service")[(j + int(label == "clean")) % 2]
        specimen = ("414243", "51005a")[j//2]
        eq([row["arm"], row["specimen"]], [arm, specimen], "order")
        eq([row["image"], row["final"]], [cfg["image"]]*2, "image")
        eq([row["after"], row["remaining"]], [specimen, ["report"]], "store")
        if type(row["elapsed"]) is not int or row["elapsed"] <= 0:
            raise Reject("clock")
        cost += row["elapsed"]
        r = row["result"]
        eq([r["stderr"], r["exits"]], ["", [0]], "exit")
        record = bytes.fromhex(r["stdout"])
        eq(len(record), 176, "length")
        eq(list(struct.unpack("<20q", record[:160])), RETURNS, "wire")
        expected = ("4143427e7e437e7e", "515a007e7e5a7e7e")[j//2]
        eq(record[160:168].hex(), expected, "payload")
        eq(int.from_bytes(record[168:], "little", signed=True), 168, "write")
        if arm == "service":
            check_service(r)
    eq(rows[-1], {"cleanup": True}, "cleanup")
    return cost


def controls(rows, source, cfg):
    packet = bytes.fromhex(rows[4]["result"]["stdout"])

    def flip(i):
        buf = bytearray(packet)
        buf[i] ^= 1
        return buf.hex()

    trace = rows[5]["result"]["trace"]
    tests = [
        ("omit", "coverage", [4], None),
        ("duplicate", "order", [5], rows[4]),
        ("swap-content", "order", [4, "specimen"], "51005a"),
        ("stale", "source", [0, "source", "revision"], ""),
        ("tool", "build", [2, "code"], 1),
        ("changed-elf", "image", [5, "final"], ""),
        ("altered-input", "store", [4, "after"], ""),
        ("wrong-exit", "exit", [5, "result", "exits"], [1]),
        ("short", "length", [4, "result", "stdout"], packet[:-1].hex()),
        ("errno", "wire", [4, "result", "stdout"], flip(72)),
        ("read", "payload", [4, "result", "stdout"], flip(161)),
        ("write", "write", [4, "result", "stdout"], flip(168)),
        ("text", "layout", [5, "result", "layout", 1, 2], 7),
        ("missing-call", "calls", [5, "result", "trace"], trace[:-1]),
        ("instruction", "pc", [5, "result", "trace", 0, 0], 0),
        ("position", "register", [5, "result", "trace", 5, 1, 4], 1),
        ("verdict", "return", [5, "result", "trace", 14, 2], 1),
        ("separate", "offset", [5, "result", "trace", 3, 3, 1, 1], 0),
        ("advancing", "offset", [5, "result", "trace", 5, 3, 0, 1], 2),
        ("leak", "offset", [5, "result", "trace", 18, 3], [[4, 3]]),
        ("time", "clock", [4, "elapsed"], 0),
        ("cleanup", "cleanup", [-1, "cleanup"], False),
    ]
    for label, reason, path, replacement in tests:
        trial = deepcopy(rows)
        target = trial
        for key in path[:-1]:
            target = target[key]
        if label == "omit":
            trial.pop(4)
        else:
            target[path[-1]] = replacement
        try:
            check(trial, "first", source, cfg)
        except Reject as exc:
            if str(exc) != reason:
                raise
            print(json.dumps(dict(control=label, rejected=reason)), flush=True)
        else:
            raise ValueError(label)


if __name__ == "__main__":
    cfg, source = identify(sys.argv[1])
    first, clean = [list(map(json.loads, Path(path).read_bytes().splitlines())) for path in sys.argv[2:]]
    for label, data in (("first", first), ("clean", clean)):
        elapsed = check(data, label, source, cfg)
        print(json.dumps(dict(label=label, pairs=2, elapsed_ns=elapsed)), flush=True)
    controls(first, source, cfg)
