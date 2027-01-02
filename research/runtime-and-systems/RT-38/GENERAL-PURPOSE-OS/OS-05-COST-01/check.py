"""Independent flat binding graph, route ledger and raw interval accounting."""

import json
import sys
from copy import deepcopy
from pathlib import Path

from pin import inputs


class Reject(ValueError):
    pass


def need(ok, why):
    if not ok:
        raise Reject(why)


def same(x, y, why):
    need(json.dumps(x, sort_keys=True) == json.dumps(y, sort_keys=True), why)


ORDERS = ("C0 D0 D1 C1", "D0 C1 C0 D1", "C1 D1 D0 C0", "D1 C0 C1 D0")
NAMES = ("/data/report", "/bin/interpreter", "/svc/socket", "/hosts/local/archive")
GRAPH = {
    "A": ("left", ("stock", "custom", "custom", "stock", "stock"),
          ("direct", "direct", "filtered", "filtered", "direct"), "archive"),
    "B": ("right", ("stock",)*5, ("direct",)*5, "archive")
}
PAYLOAD = dict(left="ABC", right="XYZ", direct="direct", filtered="filtered",
               stock="stock", custom="custom", archive="local-archive")


def roster():
    for g in range(5):
        if g:
            yield "update", ["bind", g, [GRAPH["A"][1][g], GRAPH["A"][2][g], g != 4]]
        for j in range(16):
            root = "A" if j % 8 < 4 else "B"
            phase = "warm" if j >= 8 or (g and root == "B") else ("invalid" if g else "cold")
            yield phase, ["resolve", root, g if root == "A" else 0, "member", "r", NAMES[j % 4]]
        yield "guest", ["resolve", "A", g, "guest", "r", NAMES[0]]
        yield "guest", ["resolve", "A", g, "guest", "r", NAMES[0]]
        yield "rights", ["resolve", "A", g, "member", "w", NAMES[0]]


def route(mode, req, known):
    central = mode.startswith("C")
    if req[0] == "bind":
        removed = {k for k in known if k[0] == "A"}
        known.difference_update(removed)
        reply = ["bound", req[1]]
        return False, len(removed), [("V" if central else "A", req, reply)], reply
    _, root, gen, user, rights, path = req
    k = (root, path, gen, rights, user)
    hit = k in known
    first = "V" if central else root
    if rights == "w" or (user == "guest" and gen == 4):
        denial = ["deny", "EACCES"]
        return False, 0, [(first, req, denial)], denial
    column = NAMES.index(path)
    node = GRAPH[root][column]
    target = node[gen] if isinstance(node, tuple) else node
    leaf = ["report", "interpreter", "socket", "archive"][column]
    hops = []
    if not hit:
        if not central and column == 3:
            hops.append((root, req, ["selector", "local/archive"]))
            hops.append(("selector", ["select", root, gen, user, rights, "local/archive"], [target, leaf]))
        else:
            hops.append((first, req, [target, leaf]))
        if mode.endswith("1"):
            known.add(k)
    hops.append((target, ["open", root, gen, user, rights, leaf], ["opened", target]))
    return hit, 0, hops, [target, 0, PAYLOAD[target]]


def interval(start, stop, prior):
    need(type(start) is int and type(stop) is int and 0 < prior <= start < stop, "clock")
    return stop


def activate(event, role, live, prior):
    need(len(event) == 6, "activation")
    pid = event[2]
    need(type(pid) is int and pid > 0 and pid not in live.values(), "pid")
    same(event[:4], ["start", role, pid, [role, pid]], "activation")
    live[role] = pid
    return interval(*event[-2:], prior)


def audit(rows, source, label):
    same(len(rows), 1618, "coverage")
    same(rows[0], dict(source=source, run=label), "source")
    same(rows[-1], dict(removed=True), "cleanup")
    cursor, prior = 1, 1
    totals = []
    for b, order in enumerate(ORDERS):
        for mode in order.split():
            header = rows[cursor]
            same([header["block"], header["mode"]], [b, mode], "arm")
            initial = (["V"] if mode[0] == "C" else ["A", "B", "selector"])
            initial += ["left", "right", "stock", "custom"]
            live, known, counts = {}, set(), {}
            same(len(header["setup"]), len(initial), "setup")
            for event, role in zip(header["setup"], initial):
                prior = activate(event, role, live, prior)
            cursor += 1
            for index, (phase, req) in enumerate(roster()):
                row = rows[cursor]
                cursor += 1
                same(sorted(row), sorted("index request hit evicted log result begin end ns".split()), "shape")
                same(row["index"], index, "order")
                same(row["request"], req, "request")
                hit, evictions, hops, result = route(mode, req, known)
                same(row["hit"], hit, "cache")
                same(row["evicted"], evictions, "invalidate")
                same(row["result"], result, "result")
                stop = interval(row["begin"], row["end"], prior)
                same(row["ns"], stop-row["begin"], "elapsed")
                prior = row["begin"]
                log = iter(row["log"])
                starts = 0
                for role, question, answer in hops:
                    if role not in live:
                        need(role in ("direct", "filtered", "archive"), "activation")
                        prior = activate(next(log, []), role, live, prior)
                        starts += 1
                    event = next(log, [])
                    need(len(event) == 7, "rpc")
                    same(event[:5], ["rpc", role, live[role], question, answer], "route")
                    prior = interval(*event[-2:], prior)
                need(prior <= stop, "clock")
                need(list(log) == [], "extra")
                prior = stop
                total = counts.setdefault(phase, [0]*5)
                for j, n in enumerate([1, int(hit), starts, 2*len(hops)+starts, row["ns"]]):
                    total[j] += n
            same(len(live), len(initial)+3, "activation")
            same(rows[cursor], dict(exits=[[r, pid, 0] for r, pid in live.items()]), "cleanup")
            cursor += 1
            totals.append(dict(run=label, block=b, mode=mode, costs=counts))
    same(cursor, len(rows)-1, "coverage")
    return totals


def controls(rows, source):
    mutations = [
        ("omit", "coverage", [2], None),
        ("duplicate", "order", [3], rows[2]),
        ("stale", "source", [0, "source", "revision"], ""),
        ("wrong-run", "source", [0, "run"], "clean"),
        ("arm", "arm", [1, "mode"], "D0"),
        ("root", "request", [2, "request", 1], "B"),
        ("wrong-result", "result", [2, "result", 2], "XYZ"),
        ("activation", "activation", [4, "log", 1, 3, 0], "filtered"),
        ("worker", "route", [10, "log", 1, 2], 0),
        ("host", "route", [106, "log", 1, 4, 0], "direct"),
        ("rights", "result", [20, "result"], ["left", 0, "ABC"]),
        ("credential", "cache", [220, "hit"], True),
        ("eviction", "invalidate", [223, "evicted"], 0),
        ("old-generation", "route", [225, "log", 0, 4, 0], "stock"),
        ("warm", "cache", [212, "hit"], False),
        ("revocation", "result", [300, "result"], ["left", 0, "ABC"]),
        ("cost", "elapsed", [2, "ns"], 0),
        ("clock", "clock", [2, "log", 0, 5], 0),
        ("extra", "extra", [2, "log"], rows[2]["log"] + [rows[2]["log"][0]]),
        ("exit", "cleanup", [101, "exits", 0, 2], 1),
    ]
    for label, why, path, value in mutations:
        trial = deepcopy(rows[:max(3, path[0]+1)]) + rows[max(3, path[0]+1):]
        dest = trial
        for part in path[:-1]:
            dest = dest[part]
        if label == "omit":
            trial.pop(2)
        else:
            dest[path[-1]] = value
        try:
            audit(trial, source, "first")
        except Reject as exc:
            if str(exc) != why:
                raise
            print(json.dumps(dict(control=label, rejected=why)), flush=True)
        else:
            raise ValueError(label)


if __name__ == "__main__":
    _, source = inputs()
    first, clean = [list(map(json.loads, Path(p).read_bytes().splitlines())) for p in sys.argv[2:]]
    for label, data in (("first", first), ("clean", clean)):
        for row in audit(data, source, label):
            print(json.dumps(row), flush=True)
    need(first[-3]["end"] < clean[1]["setup"][0][-2], "run-order")
    controls(first, source)
