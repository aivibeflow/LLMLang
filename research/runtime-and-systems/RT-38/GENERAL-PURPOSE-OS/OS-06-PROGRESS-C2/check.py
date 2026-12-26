"""Reconstruct the three transcripts without importing worker or supervisor."""
import json
import sys
from copy import deepcopy
from pathlib import Path
from pin import provenance


class Rejected(Exception):
    pass


def require(value, why):
    if not value:
        raise Rejected(why)


def exact(a, b):
    return json.dumps(a, sort_keys=True) == json.dumps(b, sort_keys=True)


def audit(rows, meta):
    require(len(rows) == 3, "count")
    summaries = []
    previous = -1
    for row, mode in zip(rows, ("complete", "exit", "stall")):
        require(isinstance(row, dict) and "events" in row, "shape")
        require(exact({k: v for k, v in row.items() if k != "events"},
                      dict(meta, mode=mode)), "identity")
        events = row["events"]
        require(type(events) is list, "sequence")
        for e in events:
            require(type(e) is list and len(e) >= 2 and type(e[0]) is int
                    and e[0] >= 0 and e[0] >= previous, "clock")
            previous = e[0]
        pos = 0

        def take(*expected):
            nonlocal pos
            require(pos < len(events) and exact(events[pos][1:], expected), expected[0])
            pos += 1
            return events[pos-1][0]

        def opening(g, role):
            require(pos < len(events) and len(events[pos]) == 5, "start shape")
            pid = events[pos][-1]
            require(type(pid) is int and pid > 0, "pid")
            take("start", g, role, pid)
            take("receive", f"READY {g}")
            take("send", "07:K")
            take("receive", f"PROPOSE {g} 07:K")
            return pid

        pid = opening(1, mode)
        t0 = take("trigger")
        take("send", "GO")
        if mode == "stall":
            take("send", "PING")
            take("receive", "PONG 1 0")
        watch = take("watch")
        if mode == "complete":
            take("receive", "DONE 1 07:K")
            decision = take("decision", "done")
        elif mode == "exit":
            take("receive", "")
            decision = take("decision", "eof")
        else:
            decision = take("decision", "deadline")
            require(decision - watch >= 50_000_000, "early deadline")
            take("send", "PING")
            take("receive", "PONG 1 0")
            take("terminate", pid)
        recovery = mode != "complete"
        if recovery:
            take("settled", pid, -15 if mode == "stall" else 0, "", [True, True])
            take("advance", 2)
            take("broker", "PROPOSE 1 07:K", 2, "STALE", "")
            pid = opening(2, "complete")
            take("send", "GO")
            take("receive", "DONE 2 07:K")
            applied = take("broker", "PROPOSE 2 07:K", 2, "APPLIED", "2 07:K\n")
        else:
            applied = take("broker", "PROPOSE 1 07:K", 1, "APPLIED", "1 07:K\n")
        take("settled", pid, 0, "", [True, True])
        take("final", "2 07:K\n" if recovery else "1 07:K\n")
        take("metrics", decision-t0, decision-watch, applied-decision, int(recovery))
        take("closed", True)
        require(pos == len(events), "trailing")
        summaries.append(dict(mode=mode, watch_ns=decision-watch,
                              detection_ns=decision-t0 if recovery else None,
                              restoration_ns=applied-decision if recovery else None,
                              normal_commit_ns=applied-t0 if not recovery else None))
    return summaries


def controls(rows):
    yield "missing", rows[:-1]
    yield "duplicate", rows + rows[:1]
    yield "swapped", rows[::-1]
    changed = deepcopy(rows)
    changed[0]["revision"] = "wrong"
    yield "revision", changed
    changed = deepcopy(rows)
    stall = changed[2]["events"]
    armed = next(e[0] for e in stall if e[1] == "watch")
    next(e for e in stall if e[1] == "decision")[0] = armed
    yield "early deadline", changed
    for name, tag, index, value in [
        ("operation", "send", 2, "08:K"),
        ("clock", "trigger", 0, -1),
        ("heartbeat", "receive", 2, "PONG 1 1"),
        ("generation", "advance", 2, 1),
        ("verdict", "broker", 4, "APPLIED"),
        ("early effect", "broker", 5, "1 07:K\n"),
        ("duplicate effect", "final", 2, "2 07:K\n2 07:K\n"),
        ("exit", "settled", 3, 0),
        ("pipe", "settled", 5, [True, False]),
        ("detection", "metrics", 2, -1),
        ("restoration", "metrics", 4, -1),
        ("retry", "metrics", 5, 2),
        ("descriptor", "closed", 2, False),
    ]:
        changed = deepcopy(rows)
        target = next(e for e in changed[2]["events"] if e[1] == tag
                      and (tag != "receive" or e[2].startswith("PONG")))
        target[index] = value
        yield name, changed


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
            raise SystemExit(f"accepted mutation {name}")
    require(count == 18, "control count")
