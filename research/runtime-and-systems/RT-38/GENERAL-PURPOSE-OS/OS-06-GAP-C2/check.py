"""Independent fixed transcripts. No imports from the service or supervisor."""
from copy import deepcopy
import json
from pathlib import Path
import sys
from pin import provenance


class Rejected(Exception):
    pass


def need(ok, reason):
    if not ok:
        raise Rejected(reason)


def exact(x, y):
    return json.dumps(x, sort_keys=True) == json.dumps(y, sort_keys=True)


def audit(rows, meta):
    roster = ("before", "gap", "cached", "published", "blocked")
    need(len(rows) == len(roster), "count")
    last = -1
    summary = []
    for cut, row in zip(roster, rows):
        need(type(row) is dict and type(row.get("events")) is list, "shape")
        need(exact({k: v for k, v in row.items() if k != "events"},
                   dict(meta, cut=cut)), "identity")
        events = row["events"]
        for e in events:
            need(type(e) is list and len(e) >= 2 and type(e[0]) is int
                 and e[0] >= 0 and e[0] >= last, "clock")
            last = e[0]
        pos = 0

        def take(*fields):
            nonlocal pos
            need(pos < len(events) and exact(events[pos][1:], fields), fields[0])
            pos += 1
            return events[pos-1][0]

        def start(role):
            need(pos < len(events) and len(events[pos]) == 4, "start shape")
            pid = events[pos][3]
            need(type(pid) is int and pid > 0, "pid")
            take("start", role, pid)
            return pid

        a = start(cut)
        take("send", a, "ADD 1 K7")
        take("receive", a, "ADD 1 K7\n")
        t = take("trigger")
        take("send", a, "GO")
        if cut == "blocked":
            take("receive", a, "BUSY\n")
            armed = take("armed")
            d = take("decision", "deadline")
            need(d - armed >= 100_000_000, "premature")
            take("terminate", a)
            take("settled", a, -15, "", [True, True])
        else:
            if cut == "published":
                take("receive", a, "ACK K7\n")
            take("receive", a, "")
            d = take("decision", "eof")
            take("settled", a, 41, "", [True, True])
        b = start("replacement")
        take("receive", b, "READY 2\n")
        take("send", b, "ADD 1 K7")
        take("receive", b, "STALE K7\n")
        if cut == "published":
            take("outcome", "CONFIRMED")
            retries = 0
        else:
            take("send", b, "RESOLVE 2 K7")
            take("receive", b, "AMBIGUOUS K7\n")
            take("outcome", "AMBIGUOUS K7")
            take("limit", 1)
            retries = 1
        take("send", b, "ADD 2 B8")
        r = take("receive", b, "ACK B8\n")
        take("settled", b, 0, "", [True, True])
        take("writer", True)
        ledger = "B8@2\n" if cut == "before" else "K7@1\nB8@2\n"
        take("effects", ledger)
        take("metrics", d-t, r-d, retries)
        take("reader", True)
        need(pos == len(events), "trailing")
        summary.append(dict(cut=cut, detection_ns=d-t, restoration_ns=r-d,
                            effects=ledger.splitlines(), retries=retries))
    return summary


def controls(rows):
    yield "omission", rows[:-1]
    yield "duplicate", rows + rows[:1]
    yield "swap", rows[::-1]
    for key in ("revision", "sha256"):
        bad = deepcopy(rows)
        bad[0][key] = "wrong"
        yield key, bad
    for name, i, tag, n, field, value in [
        ("original", 0, "send", 0, 3, "ADD 1 Q7"),
        ("false ack", 1, "receive", 1, 3, "ACK K7\n"),
        ("exit", 2, "settled", 0, 3, 0),
        ("lost reply", 3, "receive", 1, 3, ""),
        ("stale admission", 1, "receive", 3, 3, "ACK K7\n"),
        ("wrong generation", 1, "send", 2, 3, "ADD 2 K7"),
        ("verdict", 1, "outcome", 0, 2, "CONFIRMED"),
        ("limit", 0, "limit", 0, 2, 2),
        ("fresh reply", 1, "receive", -1, 3, "READY 2\n"),
        ("duplicate effect", 1, "effects", 0, 2, "K7@1\nK7@2\nB8@2\n"),
        ("missing effect", 1, "effects", 0, 2, "B8@2\n"),
        ("false restoration", 4, "effects", 0, 2, "K7@1\n"),
        ("detection", 1, "metrics", 0, 2, -1),
        ("restoration", 4, "metrics", 0, 3, -1),
        ("clock", 1, "trigger", 0, 0, -1),
        ("signal target", 4, "terminate", 0, 2, -1),
        ("pipe", 2, "settled", 1, 5, [False, True]),
        ("writer", 1, "writer", 0, 2, False),
        ("reader", 3, "reader", 0, 2, False),
    ]:
        bad = deepcopy(rows)
        [e for e in bad[i]["events"] if e[1] == tag][n][field] = value
        yield name, bad
    bad = deepcopy(rows)
    events = bad[4]["events"]
    next(e for e in events if e[1] == "decision")[0] = next(
        e[0] for e in events if e[1] == "armed")
    yield "premature", bad
    bad = deepcopy(rows)
    events = bad[1]["events"]
    i = next(i for i, e in enumerate(events) if e[1] == "limit")
    events.insert(i, deepcopy(events[i-3]))
    events[i][0] = events[i+1][0]
    yield "excess request", bad


if __name__ == "__main__":
    meta = provenance()
    rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]
    print(json.dumps({"accepted": audit(rows, meta)}), flush=True)
    count = 0
    for name, altered in controls(rows):
        try:
            audit(altered, meta)
        except Rejected as exc:
            print(json.dumps({"rejected": name, "reason": str(exc)}), flush=True)
            count += 1
        else:
            raise SystemExit("accepted mutation " + name)
    need(count == 26, "control count")
