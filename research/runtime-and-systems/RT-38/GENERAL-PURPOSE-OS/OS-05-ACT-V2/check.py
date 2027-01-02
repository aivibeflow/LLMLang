"""Independent expected wave ledger. Never import the binding or the service."""
import copy
from hashlib import sha256
import json
from pathlib import Path
import sys
from pin import provenance


class Rejection(Exception):
    """Only a deliberate ledger mismatch is a control rejection."""


def vector(x, size):
    return type(x) is list and len(x) == size


def valid_receipt(x):
    if not vector(x, 4):
        return False
    pid, status, fds, flags = x
    return (type(pid) is int and pid > 0 and type(status) is int
            and vector(fds, 2) and all(type(fd) is int and fd >= 3 for fd in fds)
            and fds[0] != fds[1] and vector(flags, 2)
            and all(type(flag) is bool for flag in flags))


def verify(rows, meta):
    if len(rows) != 4:
        raise Rejection("count")
    if any(type(row) is not dict for row in rows):
        raise Rejection("record")
    for n, row in enumerate(rows[:3], 1):
        if type(row.get("wave")) is not int or row["wave"] != n:
            raise Rejection("wave-order")
    if "wave" in rows[3]:
        raise Rejection("wave-order")
    if not valid_receipt(rows[0].get("cleanup")):
        raise Rejection("cleanup-shape")
    if not valid_receipt(rows[3].get("shutdown")):
        raise Rejection("shutdown-shape")
    for i, row in enumerate(rows[:3]):
        if i < 2 and not vector(row.get("launch"), 3):
            raise Rejection("launch-shape")
        if not vector(row.get("entries"), 2) or any(not vector(x, 5) for x in row["entries"]):
            raise Rejection("admissions")
        threads = [x[1] for x in row["entries"]]
        if any(type(t) != int or t <= 0 for t in threads) or (i < 2 and len(set(threads)) != 2):
            raise Rejection("threads")
    failed, active = [row["launch"][0] for row in rows[:2]]
    if any(type(pid) != int or pid <= 0 for pid in (failed, active)):
        raise Rejection("pid")

    def receipt(value, pid, status):
        fds = value[2]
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
            raise Rejection(f"wave {i+1}")
    final = dict(meta, shutdown=receipt(rows[3]["shutdown"], active, 0))
    if json.dumps(rows[3], sort_keys=True) != json.dumps(final, sort_keys=True):
        raise Rejection("shutdown")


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
    missing = copy.deepcopy(rows)
    del missing[0]["cleanup"]
    yield "missing-cleanup", missing


EXPECTED = {
    "omit": "count", "duplicate": "count", "order": "wave-order",
    "revision": "wave 1", "client": "wave 1", "two-leaders": "wave 2",
    "early-ready": "wave 2", "false-success": "wave 1", "leak": "wave 1",
    "stale-binding": "wave 1", "old-generation": "wave 2",
    "warm-launch": "wave 3", "wrong-exit": "shutdown",
    "missing-cleanup": "cleanup-shape",
}


def main():
    checker = provenance()
    if sys.argv[1:] == ["archive"]:
        mode = "archive"
        old = Path("../OS-05-ACT-C1")
        data = (old / "raw/attempts.jsonl").read_bytes()
        if sha256(data).hexdigest() != "30bad8ba45d2f8c4b0a7bad3ee273ba30743b1a5c5fe4a0cfb6223793b683db2":
            raise SystemExit("Archived subject mismatch")
        pins = {name: sha256((old / name).read_bytes()).hexdigest() for name in checker["sha256"]}
        meta = dict(revision="0627bb50de5e39eb856ea42f6c7add599d95adb6", sha256=pins,
                    uid=1000, kernel="6.18.64", python="3.12.16")
    elif len(sys.argv) == 3 and sys.argv[1] == "fresh":
        mode = "fresh"
        data = Path(sys.argv[2]).read_bytes()
        meta = checker
    else:
        raise SystemExit("Use archive or fresh PATH")
    rows = [json.loads(line) for line in data.splitlines()]
    verify(rows, meta)
    print(json.dumps(dict(mode=mode, checker=checker, subject=meta["revision"],
                          digest=sha256(data).hexdigest(), clean="accepted")), flush=True)
    results = []
    for name, changed in mutations(rows):
        try:
            verify(changed, meta)
        except Rejection as exc:
            reason = str(exc)
        else:
            reason = "accepted"
        results.append((name, reason))
        print(json.dumps(dict(control=name, result=reason)), flush=True)
    if results != list(EXPECTED.items()):
        raise SystemExit("Unexpected control roster or reason")


if __name__ == "__main__":
    main()
