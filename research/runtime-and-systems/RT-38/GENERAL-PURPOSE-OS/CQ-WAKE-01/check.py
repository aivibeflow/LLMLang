"""Literal schedules plus an independent ticket ledger. No host imports."""

import json
import sys
from copy import deepcopy
from pathlib import Path

from pin import inputs


class Reject(ValueError):
    pass


def same(actual, expected, reason):
    if json.dumps(actual, sort_keys=True) != json.dumps(expected, sort_keys=True):
        raise Reject(reason)


# Empty inspection always precedes these steps. B requires kernel evidence.
A = ["arm", 0, 1]
C = ["checked", 0, 1]
SPEC = [
    ("gap", 2, [["publish", 2, 0], ["arm", 2, 1], ["checked", 2, 1]], 2, []),
    ("armed", 4, [A, ["publish", 4, 1], ["signal", 4], ["checked", 4, 1]], 4, []),
    ("pending", 7, [A, C, ["publish", 7, 1]] + [["signal", 7]]*3, 0, [[[1], 3, 7]]),
    ("sleep", 100, [A, C, "B", ["publish", 100, 1], ["signal", 100]], 0, [[[1], 1, 100]]),
    ("stale", 3, [A, C, ["signal", 0], ["rearmed", 0, 1], "B",
                  ["publish", 3, 1], ["signal", 3]], 0, [[[1], 1, 0], [[1], 1, 3]]),
    ("omit-recheck", 2, [["publish", 2, 0], ["arm", 2, 1], ["checked", 2, 1]],
     None, [[[], -11, 2]]),
]


def ledger(data, source):
    same(len(data), 7, "coverage")
    same(data[0], source, "source")
    for i, (name, n, steps, seen, waits) in enumerate(SPEC, 1):
        row = data[i]
        same(sorted(row), sorted("epoch mode accepted trace result exit final remaining".split()), "shape")
        same([row["epoch"], row["mode"]], [i, name], "order")
        same(row["exit"], 0, "child")
        ids = list(range((i << 8)+1, (i << 8)+n+1))
        same(row["accepted"], ids, "admission")
        steps = [["empty", 0, 0]] + steps
        same(len(row["trace"]), len(steps), "schedule")
        for actual, expected in zip(row["trace"], steps):
            if expected == "B":
                if actual not in (["blocked", ["S", 7, 1, "S"]], ["blocked", ["S", 271, 1, "S"]]):
                    raise Reject("sleep")
                same(actual, ["blocked", ["S", int(actual[1][1]), 1, "S"]], "sleep")
            else:
                same(actual, expected, "schedule")
        r = row["result"]
        same(sorted(r), sorted("empty seen waits tail slots delivered again residual".split()), "shape")
        same([r["empty"], r["seen"], r["again"]], [0, seen, 0 if i == 5 else None], "inspection")
        same(r["waits"], waits, "wait")
        same(r["residual"], [1 if i == 2 else -11, -11], "pending")
        slots = ids[::-1] + [0]*(128-n)
        same([r["tail"], r["slots"]], [n, slots], "queue")
        same(r["delivered"], [] if i == 6 else ids[::-1], "delivery")
        same(row["final"], [2 if i == 6 else 0, 0, 0, 0], "cursor")
        same(row["remaining"], slots if i == 6 else [0]*128, "storage")


def controls(data, source):
    mutations = [
        ("omit", "coverage", [6], None),
        ("duplicate", "order", [3], data[2]),
        ("revision", "source", [0, "revision"], ""),
        ("crash", "child", [1, "exit"], 1),
        ("short", "admission", [4, "accepted", 99], 0),
        ("early", "schedule", [4, "trace", 4, 1], 99),
        ("runnable", "sleep", [4, "trace", 3, 1, 0], "R"),
        ("socket", "sleep", [5, "trace", 5, 1, 1], 45),
        ("skip", "inspection", [1, "result", "seen"], None),
        ("merged", "wait", [3, "result", "waits", 0, 1], 1),
        ("lost", "wait", [4, "result", "waits"], [[[], -11, 100]]),
        ("stale", "wait", [5, "result", "waits", 0, 2], 3),
        ("leftover", "pending", [2, "result", "residual", 1], 1),
        ("unused", "queue", [4, "result", "slots", 127], 1),
        ("double", "delivery", [4, "result", "delivered", 1], 1124),
        ("rescue", "cursor", [6, "final", 0], 0),
        ("dirty", "storage", [1, "remaining", 0], 1),
    ]
    for label, reason, path, replacement in mutations:
        trial = deepcopy(data)
        target = trial
        for key in path[:-1]:
            target = target[key]
        if label == "omit":
            trial.pop()
        else:
            target[path[-1]] = replacement
        try:
            ledger(trial, source)
        except Reject as exc:
            if str(exc) != reason:
                raise
            print(json.dumps(dict(control=label, rejected=reason)), flush=True)
        else:
            raise ValueError(label)


if __name__ == "__main__":
    _, source = inputs()
    data = list(map(json.loads, Path(sys.argv[2]).read_bytes().splitlines()))
    ledger(data, source)
    print(json.dumps(dict(source=source, positive=5, live_negative=1)), flush=True)
    controls(data, source)
