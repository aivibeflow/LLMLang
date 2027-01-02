"""Reference store and schedule ledger. No runner, server or client imports."""
from copy import deepcopy
import json
from pathlib import Path
import struct
import sys
from pin import provenance


class Reject(Exception):
    pass


def require(value, label):
    if not value:
        raise Reject(label)


def same(a, b):
    return json.dumps(a, sort_keys=True) == json.dumps(b, sort_keys=True)


# Accepted request IDs, reason for loss of service, disposition of each request.
PLAN = {
    "normal": ("01", None, (1, 1)),
    "early": ("01", None, (1, 1)),
    "late": ("01", None, (1, 1)),
    "purge": ("01", "LOST", (-5, -5)),
    "revoke": ("01", "REVOKED", (-5, -5)),
    "failed": ("01", "RESTORE_FAILED", (-5, -5)),
    "cancel": ("01", None, (-125, 1)),
    "full": ("0", None, (1, -11)),
    "reverse": ("01", None, (1, 1)),
    "repeat": ("01", "EXHAUSTED", (-5, -5)),
}
STORE = {1: bytes([65, 66, 67]), 2: bytes([88, 89, 90])}
IMAGE = "6a6391b6c50705b5d1cdcb6d2c319577253fa1fe02fd638ebe7da7672a0a24d1"


def check(row, meta, mode, case):
    require(type(row) is dict and type(row.get("events")) is list, "shape")
    require(same({k: v for k, v in row.items() if k != "events"},
                 dict(meta, mode=mode, case=case, elf=IMAGE)), "identity")
    events = row["events"]
    last = -1
    for e in events:
        require(type(e) is list and len(e) >= 2 and type(e[0]) is int
                and e[0] >= 0 and e[0] >= last, "clock")
        last = e[0]
    pos, live = 0, {}

    def identifier(index):
        require(pos < len(events) and len(events[pos]) > index, "identifier shape")
        n = events[pos][index]
        require(type(n) is int and n > 0, "identifier")
        return n

    def take(*fields):
        nonlocal pos
        require(pos < len(events) and same(events[pos][1:], fields), fields[0])
        pos += 1

    def start(name):
        pid = identifier(3)
        require(pid not in live.values() and name not in live, "active pid")
        live[name] = pid
        take("start", name, pid)

    def end(name, code=0):
        take("exit", name, live.pop(name), code, "", [True, True])

    old = identifier(3)
    take("bind", 1, old)
    start(0)
    start(1)
    accepted, reason, codes = PLAN[case]
    ids = [int(k) for k in accepted]
    offsets = (0, 2)
    order = (1, 0) if case == "reverse" else (0, 1)
    command = ["open", "cloud/report", 0]
    alias = 4 if mode == "elf" else 3

    def item(i):
        return ["q"+str(i), 10+i, 1, "R", offsets[i], 1]

    def datum(i):
        return STORE[1][offsets[i]:offsets[i]+1]

    def outcome(i):
        return [codes[i], datum(i).decode() if codes[i] == 1 else ""]

    def binary(i):
        buf = b"A" + (datum(i) if codes[i] == 1 else b"\0")
        buf += (b"\0" if reason else b"B") + b"\0" + STORE[2] + b"\0"
        return (buf + struct.pack("<11q", 3, 4, 1, codes[i], -5 if reason else 1,
                                  0, -9, 0, 3, 3, 0)).hex()

    barrier = struct.pack("<8sqqq", b"A", 3, 4, 1).hex()
    if mode == "linux":
        for i in (0, 1):
            take("barrier", i, barrier)
    else:
        for i in (0, 1):
            take("open", i, command, 3, 10+i, 1, old, 0)
            if mode == "elf":
                take("dup", i, 3, 4, old)
            take("read", i, ["read", 3, 1], 0, [1, "A"])
            take("submit", i, ["pread", alias, 1, offsets[i]], item(i), 1)
        frames = set()
        for i in ids:
            frame = identifier(3)
            require(frame not in frames, "frame alias")
            frames.add(frame)
            take("lease", i, frame)
        if case == "full":
            take("refused", 1, "FULL")
        start("g41")
        for i in ids:
            take("server", ["queued", 41, item(i)[0]])
    new = identifier(3)
    require(old != new, "rebind")
    take("bind", 2, new)
    if mode == "linux":
        for i in (0, 1):
            take("stdout", i, binary(i))
            end(i)
    else:
        def published(i, gen):
            packet = ["reply", gen, *item(i), datum(i).hex()]
            take("publish", i, packet, datum(i).hex())
            return packet

        gen = 41
        if reason or case in ("early", "late"):
            if case == "late":
                delayed = published(0, 41)
            end("g41", 41)
            gen = 42
            if case == "failed":
                take("restore", 2)
            take("route", 42, "-" if case == "revoke" else "R",
                 None if case == "repeat" else reason, 0 if case == "purge" else 3)
            if case in ("early", "late", "repeat"):
                start("g42")
                take("server", ["queued", 42, "q0"])
                take("server", ["queued", 42, "q1"])
                if case == "late":
                    take("drop", 0, "STALE", delayed)
                if case == "repeat":
                    end("g42", 41)
                    take("limit", 1)
            if reason:
                for i in ids:
                    take("error", i, reason)
        if case == "cancel":
            take("cancel", 0)
            take("drop", 0, "CANCELLED", published(0, 41))
        for i in order:
            if codes[i] == 1:
                take("accept", i, published(i, gen))
        if not reason:
            end("g"+str(gen))
        for i in ids:
            take("release", item(i)[0], True)
        for i in order:
            take("settle" if i in ids else "refusal", i, outcome(i), 1)
        for i in order:
            follow = [-5, ""] if reason else [1, "B"]
            take("read", i, ["read", alias, 1], 1, follow)
            take("close", i, 3, True)
            if mode == "elf":
                take("read", i, ["read", 3, 1], None, [-9, ""])
                take("close", i, 4, True)
            take("open", i, command, 3, 20+i, 2, new, 0)
            take("read", i, ["read", 3, 3], 0, [3, "XYZ"])
            take("close", i, 3, True)
            result = [barrier, binary(i)] if mode == "elf" else [
                [1, "A"], outcome(i), follow, [3, "XYZ"]]
            take("done", i, result, 0)
            end(i)
        take("balance", 0, 0, 0, 0)
    take("store", "" if case == "purge" else STORE[1].hex(), STORE[2].hex())
    take("cleanup", True, 0, 0)
    require(pos == len(events) and not live, "trailing")


def audit(rows, meta):
    roster = [(m, c) for m in ("native", "elf") for c in PLAN] + [("linux", "normal")]
    require(len(rows) == len(roster), "count")
    for row, (mode, case) in zip(rows, roster):
        check(row, meta, mode, case)


def mutations(rows):
    yield "missing", rows[:-1]
    yield "duplicate", rows + rows[:1]
    yield "swap", rows[::-1]
    for field in ("revision", "sha256", "elf", "mode", "case"):
        bad = deepcopy(rows)
        bad[0][field] = "wrong"
        yield field, bad
    for name, i, tag, field, value in [
        ("clock", 0, "start", 0, -1),
        ("object", 0, "open", 5, 20),
        ("version", 0, "open", 6, 2),
        ("write right", 10, "open", 8, 2),
        ("offset", 10, "submit", 3, ["pread", 4, 1, 2]),
        ("request", 1, "server", 2, ["queued", 41, "q1"]),
        ("byte", 0, "publish", 4, "58"),
        ("position", 1, "settle", 4, 2),
        ("loss", 3, "error", 3, "REVOKED"),
        ("revocation", 4, "route", 3, "R"),
        ("restore", 5, "restore", 2, 0),
        ("errno", 15, "settle", 3, [1, "X"]),
        ("stale", 2, "drop", 1, "accept"),
        ("cancel", 6, "drop", 3, "STALE"),
        ("queue", 7, "refusal", 1, "settle"),
        ("order", 8, "accept", 2, 0),
        ("limit", 9, "limit", 2, 2),
        ("settlement", 11, "done", 4, 1),
        ("frame", 12, "release", 3, False),
        ("exit", 13, "exit", 4, 0),
        ("descriptor", 0, "close", 4, False),
        ("balance", 19, "balance", 2, 1),
        ("cleanup", 20, "cleanup", 2, False),
        ("binary", 20, "stdout", 3, ""),
        ("subject", 20, "store", 3, "414243"),
    ]:
        bad = deepcopy(rows)
        next(e for e in bad[i]["events"] if e[1] == tag)[field] = value
        yield name, bad
    bad = deepcopy(rows)
    events = bad[0]["events"]
    i = next(i for i, e in enumerate(events) if e[1] == "settle")
    events.insert(i, deepcopy(events[i]))
    yield "double settlement", bad


if __name__ == "__main__":
    meta = provenance()
    rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]
    audit(rows, meta)
    print(json.dumps({"accepted": len(rows)}), flush=True)
    n = 0
    for name, altered in mutations(rows):
        try:
            audit(altered, meta)
        except Reject as exc:
            print(json.dumps({"rejected": name, "reason": str(exc)}), flush=True)
            n += 1
        else:
            raise SystemExit("accepted mutation " + name)
    require(n == 34, "control count")
