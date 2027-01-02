"""Independent tabulated cut ledger with an exact ordered pipe transcript."""
import json
from pathlib import Path
import sys
from pin import provenance

OPS = ["01:A", "02:B", "03:C"]
QUERIES = ["03:C", "03:X"]
PAIR = "01:A\n02:B\n"
FULL = PAIR + "03:C\n"
INTENT = "P 01:A\nC 01:A\nP 02:B\nC 02:B\nP 03:C\n"
GAP = (2, True, "AMBIGUOUS", "AMBIGUOUS", 2)
SETTLED = (3, False, "RETAINED", "CONFLICT", 3)
HANDOFF = (2, False, "APPLIED", "CONFLICT", 3)
ROSTER = {
    "journal": [GAP, GAP, SETTLED],
    "standby": [GAP, GAP, GAP],
    "migration": [HANDOFF, SETTLED, SETTLED],
}


class Mismatch(Exception):
    pass


def expected(meta, policy, i, old, new):
    cut = ("before", "after", "replied")[i]
    task = dict(cut=cut, requests=OPS)
    effects = FULL if i else PAIR
    log = (INTENT + ("C 03:C\n" if i == 2 else "")) if policy == "journal" else ""
    status = 0 if policy == "migration" else 41+i
    ready = [["start", "successor", new], ["out", new, ["ready", new]]]
    source = [["start", "source", old], ["in", old, task]]
    events = source if policy == "journal" else ready + source
    for n in range(1, 4 if i == 2 else 3):
        events.append(["out", old, ["ack", OPS[n-1], n]])
        if policy == "standby" and n <= 2:
            delta = ["replicate", OPS[n-1]]
            events.extend([["out", old, delta], ["in", new, delta],
                           ["out", new, ["staged", OPS[:n]]], ["in", old, "staged"]])
    if policy == "migration":
        state = OPS if i else OPS[:2]
        msg = ["transfer", state]
        events.extend([["out", old, msg], ["in", new, msg],
                       ["out", new, ["staged", state]], ["in", old, "staged"]])
    events.append(["exit", old, status, [effects, log]])
    if policy == "journal":
        events.extend(ready)
    count, pending, exact, conflict, final = ROSTER[policy][i]
    events.extend([["in", new, ["promote", QUERIES]], ["out", new, ["restored", count, pending]],
                   ["out", new, ["result", "03:C", exact, final]],
                   ["out", new, ["result", "03:X", conflict, final]],
                   ["exit", new, 0, [FULL if exact == "APPLIED" else effects, log]]])
    return dict(meta, policy=policy, task=task, queries=QUERIES, trace=events)


def verify(rows, meta):
    if len(rows) != 9:
        raise Mismatch("length")
    for n, row in enumerate(rows):
        policy = tuple(ROSTER)[n//3]
        if not isinstance(row, dict) or not isinstance(row.get("trace"), list):
            raise Mismatch("shape")
        pids = {}
        for event in row["trace"]:
            if not isinstance(event, list) or len(event) < 3:
                raise Mismatch("shape")
            if event[0] == "start":
                if event[1] not in ("source", "successor") or type(event[2]) != int or event[2] <= 0:
                    raise Mismatch("identity")
                pids[event[1]] = event[2]
        if len(pids) != 2 or (policy != "journal" and len(set(pids.values())) != 2):
            raise Mismatch("identity")
        want = expected(meta, policy, n%3, pids["source"], pids["successor"])
        if json.dumps(row, sort_keys=True) != json.dumps(want, sort_keys=True):
            raise Mismatch(f"case {n+1}")


def mutations(rows):
    from copy import deepcopy
    yield "omit", rows[:-1], "length"
    yield "duplicate", rows + rows[:1], "length"
    yield "order", [rows[1], rows[0]] + rows[2:], "case 1"
    for name, n, path, value in [
        ("revision", 1, ["revision"], "0"*40),
        ("policy", 2, ["policy"], "migration"),
        ("lost-effect", 2, ["trace", 4, 3, 0], PAIR),
        ("false-commit", 1, ["trace", 4, 3, 1], INTENT+"C 03:C\n"),
        ("lost-ack", 3, ["trace", 4, 2, 1], "02:B"),
        ("stale-replica", 4, ["trace", 7, 2, 1], []),
        ("false-success", 6, ["trace", -3, 2, 2], "RETAINED"),
        ("wrong-payload", 7, ["queries", 1], "03:Y"),
        ("duplicate-append", 7, ["trace", -1, 3, 0], FULL+"03:C\n"),
        ("lost-transfer", 8, ["trace", 6, 2, 1], OPS[:2]),
        ("wrong-restoration", 9, ["trace", -4, 2, 1], 2),
        ("wrong-exit", 9, ["trace", -1, 2], 43),
    ]:
        changed = deepcopy(rows)
        dest = changed[n-1]
        for key in path[:-1]:
            dest = dest[key]
        dest[path[-1]] = value
        yield name, changed, f"case {n}"


if __name__ == "__main__":
    meta = provenance()
    records = list(map(json.loads, Path(sys.argv[1]).read_text().splitlines()))
    verify(records, meta)
    print(json.dumps(dict(clean="accepted", cases=9)), flush=True)
    checks = []
    for name, changed, required in mutations(records):
        try:
            verify(changed, meta)
        except Mismatch as exc:
            reason = str(exc)
        else:
            reason = "accepted"
        checks.append(reason == required)
        print(json.dumps(dict(control=name, result=reason, required=required)), flush=True)
    if len(checks) != 15 or not all(checks):
        raise SystemExit("control failure")
