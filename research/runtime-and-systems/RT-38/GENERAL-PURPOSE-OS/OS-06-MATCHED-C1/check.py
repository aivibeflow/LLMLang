"""Literal request ledger and reconstruction from endpoint captures only."""
from copy import deepcopy
import json
from pathlib import Path
import struct
import sys
from pin import provenance


class Rejected(Exception):
    pass


def need(ok, reason):
    if not ok:
        raise Rejected(reason)


def same(a, b):
    return json.dumps(a, sort_keys=True) == json.dumps(b, sort_keys=True)


POLICIES = {"cold": 0, "rebuild": 3, "checkpoint": 1,
            "journal": 3, "replica": 2, "migration": 3}
REQUESTS = {"counter": ["2", "5", "11"], "tty": ["AX", "bravo", "Z9!"]}


def check(row, meta, unit, policy):
    need(type(row) is dict and type(row.get("events")) is list, "shape")
    need(same({k: v for k, v in row.items() if k != "events"},
              dict(meta, unit=unit, policy=policy)), "identity")
    events = row["events"]
    need(all(type(e) is list and len(e) >= 2 for e in events), "event")
    pos = 0

    def take(*fields):
        nonlocal pos
        need(pos < len(events) and same(events[pos], fields), fields[0])
        pos += 1
        return events[pos-1]

    def start(role, kind, grants):
        need(pos < len(events) and len(events[pos]) == 5, "start shape")
        pid = events[pos][3]
        need(type(pid) is int and pid > 0, "pid")
        take("start", role, kind, pid, grants)
        return pid

    def reply(pid, line):
        take("from", pid, line + "\n")

    def finish(pid, code):
        take("exit", pid, code, "", [True, True])

    def state(n):
        return '{"unit":"' + unit + '","value":' + str(n) + '}'

    if unit == "counter":
        take("counter", "00"*8)
        totals = [2, 7, 18]
    else:
        take("tty", True, True, False)
        totals = [3, 9, 13]
    old = start("source", policy, 2 if policy in ("checkpoint", "journal") else 1)
    if policy == "replica":
        new = start("target", policy, 0)
        need(new != old, "overlap")
    history, captured, recovery = [0], b"", b""
    for key, payload in enumerate(REQUESTS[unit], 1):
        take("to", old, f"OP {key} {payload}")
        expected = totals[key-1]
        delta = expected - history[-1]
        if policy == "replica":
            update = f"DELTA {key} {delta}"
            reply(old, update)
            if key < 3:
                take("to", new, update)
                reply(new, f"STORED {key}")
            else:
                take("withheld", update)
        reply(old, f"ACK {key} {expected}")
        if unit == "counter":
            record = take("counter", struct.pack("<Q", expected).hex())
            captured = bytes.fromhex(record[1])
            history.append(struct.unpack("<Q", captured)[0])
        else:
            record = take("peer", (payload + "\n").encode().hex())
            captured += bytes.fromhex(record[1])
            history.append(len(captured))
        if policy == "checkpoint":
            recovery = b"v1:2" if unit == "counter" else b"v1:3"
        if policy == "journal":
            recovery += f"{key}+{delta}\n".encode()
        take("store", recovery.hex())

    if policy == "migration":
        snapshot = f"v1:{history[-1]}"
        take("to", old, "QUIESCE")
        reply(old, snapshot)
        rejected = start("target", "strict", 0)
        need(rejected != old, "overlap")
        take("to", rejected, "IMPORT " + snapshot)
        reply(rejected, "INCOMPATIBLE")
        finish(rejected, 65)
        take("to", old, "RESUME")
        reply(old, f"ACTIVE {history[-1]}")
        take("to", old, "QUIESCE")
        reply(old, snapshot)
        new = start("target", policy, 0)
        need(new != old, "overlap")
        take("to", new, "IMPORT " + state(history[-1]))
        reply(new, "STAGED")
        take("to", old, "RETIRE")
        reply(old, "RETIRED")
        finish(old, 0)
    else:
        take("to", old, "CRASH")
        finish(old, 41)
    take("boundary", captured.hex())
    if policy not in ("migration", "replica"):
        new = start("target", policy, int(policy != "cold"))
    keep = POLICIES[policy]
    retained = history[keep]
    take("to", new, "PUBLISH")
    reply(new, "ACTIVE " + state(retained))
    take("to", new, "QUOTE 7")
    reply(new, f"NEXT {retained+7}")
    take("to", new, "END")
    finish(new, 0)
    take("final", captured.hex(), recovery.hex())
    if unit == "tty":
        take("extra", False)
    take("closed", [True] * (2 if unit == "counter" else 4))
    need(pos == len(events), "trailing")
    return dict(unit=unit, policy=policy, retained=retained, rollback=history[-1]-retained,
                prefix=keep, missing_operations=3-keep)


def audit(rows, meta):
    roster = [(u, p) for u in REQUESTS for p in POLICIES]
    need(len(rows) == len(roster), "count")
    return [check(row, meta, u, p) for row, (u, p) in zip(rows, roster)]


def controls(rows):
    yield "missing", rows[:-1]
    yield "duplicate", rows + rows[:1]
    yield "reorder", rows[::-1]
    for field in ("revision", "sha256", "unit", "policy"):
        bad = deepcopy(rows)
        bad[0][field] = "other"
        yield field, bad
    for name, i, tag, n, field, value in [
        ("counter", 0, "counter", -1, 1, "00"*8),
        ("device", 6, "tty", 0, 1, False),
        ("translation", 6, "tty", 0, 3, True),
        ("payload", 7, "to", 0, 2, "OP 1 AY"),
        ("same size corruption", 7, "peer", 0, 1, "41590a"),
        ("extra output", 7, "extra", 0, 1, True),
        ("wrong grants", 0, "start", 1, 4, 1),
        ("ack", 1, "from", 2, 2, "ACK 3 17\n"),
        ("checkpoint", 2, "store", -1, 1, ""),
        ("journal", 9, "store", 1, 1, ""),
        ("replica", 4, "withheld", 0, 1, "DELTA 3 1"),
        ("admission", 5, "from", 4, 2, "STAGED\n"),
        ("incompatible status", 11, "exit", 0, 2, 0),
        ("resume", 11, "from", 5, 2, "ACTIVE 0\n"),
        ("exit", 0, "exit", 0, 2, 0),
        ("verdict", 8, "from", -2, 2, 'ACTIVE {"unit":"tty","value":13}\n'),
        ("query", 3, "from", -1, 2, "NEXT 0\n"),
        ("authority", 7, "boundary", 0, 1, ""),
        ("late effect", 10, "final", 0, 1, ""),
        ("unread", 5, "exit", -1, 3, "extra"),
        ("pipe", 2, "exit", -1, 4, [False, True]),
        ("closure", 6, "closed", 0, 1, [True]),
    ]:
        bad = deepcopy(rows)
        [event for event in bad[i]["events"] if event[0] == tag][n][field] = value
        yield name, bad


if __name__ == "__main__":
    meta = provenance()
    rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]
    print(json.dumps({"accepted": audit(rows, meta)}), flush=True)
    count = 0
    for name, altered in controls(rows):
        try:
            audit(altered, meta)
        except Rejected as error:
            print(json.dumps({"rejected": name, "reason": str(error)}), flush=True)
            count += 1
        else:
            raise SystemExit("accepted mutation " + name)
    need(count == 29, "control count")
