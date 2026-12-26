"""Independent expected wave ledger. Never import the binding or the service."""
import copy
import json
from pathlib import Path
import sys
from pin import provenance


def verify(rows, meta):
    if len(rows) != 4:
        raise ValueError("count")
    for i, row in enumerate(rows[:3]):
        if not row["entries"] or len(row["entries"]) != 2:
            raise ValueError("admissions")
        threads = [x[1] for x in row["entries"]]
        if any(type(t) != int or t <= 0 for t in threads) or (i < 2 and len(set(threads)) != 2):
            raise ValueError("threads")
    failed, active = [row["launch"][0] for row in rows[:2]]
    if any(type(pid) != int or pid <= 0 for pid in (failed, active)):
        raise ValueError("pid")

    def receipt(value, pid, status):
        fds = value[2]
        if len(set(fds)) != 2 or len(fds) != 2 or any(type(f) != int or f < 3 for f in fds):
            raise ValueError("pipes")
        return [pid, status, fds, [True, True]]

    for i, order in enumerate(("AB", "BA", "AB")):
        a, b = order
        g = (1, 2, 2)[i]
        entries = [[c, rows[i]["entries"][j][1], g, i < 2 and j == 0, i == 2]
                   for j, c in enumerate(order)]
        launch = ([failed, 1, ""], [active, 2, f"READY {active} 2"], None)[i]
        replies = [[c, f"{c} N {active} 2" if i else "EACTIVATE"] for c in (a, b)]
        cleanup = None if i else receipt(rows[0]["cleanup"], failed, 23)
        expected = dict(meta, wave=i+1, request=dict(order=order, fault=i == 0),
                        entries=entries, launch=launch, replies=replies,
                        cleanup=cleanup, bound=i > 0, alive=i > 0)
        if json.dumps(rows[i], sort_keys=True) != json.dumps(expected, sort_keys=True):
            raise ValueError(f"wave {i+1}")
    if rows[3] != dict(meta, shutdown=receipt(rows[3]["shutdown"], active, 0)):
        raise ValueError("shutdown")


def mutations(rows):
    yield "omit", rows[:-1]
    yield "duplicate", rows + rows[-1:]
    yield "order", [rows[1], rows[0]] + rows[2:]
    for label, path, value in [
        ("revision", [0, "revision"], "0"*40),
        ("client", [0, "entries", 1, 0], "A"),
        ("two-leaders", [1, "entries", 1, 3], True),
        ("early-ready", [1, "entries", 1, 4], True),
        ("false-success", [0, "replies", 1, 1], "OK"),
        ("leak", [0, "cleanup", 3, 0], False),
        ("stale-binding", [0, "bound"], True),
        ("old-generation", [1, "launch", 1], 1),
        ("warm-launch", [2, "launch"], rows[1]["launch"]),
        ("wrong-exit", [3, "shutdown", 1], 23),
    ]:
        changed = copy.deepcopy(rows)
        dest = changed
        for key in path[:-1]:
            dest = dest[key]
        dest[path[-1]] = value
        yield label, changed


if __name__ == "__main__":
    meta = provenance()
    rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]
    verify(rows, meta)
    print(json.dumps({"clean": "accepted"}), flush=True)
    missed = []
    for name, changed in mutations(rows):
        try:
            verify(changed, meta)
        except ValueError as exc:
            reason = str(exc)
        else:
            missed.append(name)
            reason = "accepted"
        print(json.dumps(dict(control=name, result=reason)), flush=True)
    if missed:
        raise SystemExit(str(missed))
