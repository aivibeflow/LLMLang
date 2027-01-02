"""Independent literal delivery and terminal-state ledger."""
import json
import sys
from copy import deepcopy
from pathlib import Path
from pin import provenance


# Policy, loss sequence, expected resource actions, caller result, eventfd read.
EXPECTED = [
    ("refuse", "reply", ["WROTE"], "AMBIGUOUS NO_REPLAY 0", 1),
    ("refuse", "request", [None], "AMBIGUOUS NO_REPLAY 0", "EAGAIN"),
    ("keyed", "reply,pass", ["WROTE", "CACHED"], "CONFIRMED 1", 1),
    ("keyed", "request,pass", [None, "WROTE"], "CONFIRMED 1", 1),
    ("keyed", "reply,reply", ["WROTE", "CACHED"], "AMBIGUOUS EXHAUSTED 1", 1),
    ("blind", "reply,pass", ["WROTE", "WROTE"], "CONFIRMED 1", 2),
]


class Rejected(Exception):
    pass


def require(ok, reason):
    if not ok:
        raise Rejected(reason)


def audit(rows, meta):
    require(len(rows) == 6, "count")
    for row, (policy, cuts, actions, result, value) in zip(rows, EXPECTED):
        require(type(row) is dict and type(row.get("trace")) is list, "shape")
        events = row["trace"]
        require(len(events) >= 2 and all(type(e) is list and len(e) == 3
                                        and type(e[2]) is int and e[2] > 0
                                        for e in events[:2]), "process shape")
        s, c = events[0][2], events[1][2]
        require(s != c, "same pid")
        expected = [["start", "service", s], ["start", "client", c], ["to", c, "ADD K7 1"]]
        for i, action in enumerate(actions):
            cut = cuts.split(",")[i]
            expected.extend([["from", c, "ADD K7 1\n"], ["cut", cut]])
            if action:
                expected.extend([["to", s, "ADD K7 1"], ["from", s, action + " ACK K7\n"]])
            expected.append(["to", c, "ACK K7" if cut == "pass" else "UNKNOWN"])
        expected.extend([["from", c, "RESULT " + result + "\n"],
                         ["settled", c, 0, "", [True, True]],
                         ["settled", s, 0, "", [True, True]],
                         ["counter", value, "EAGAIN"], ["closed", True]])
        predicted = dict(meta, policy=policy, cuts=cuts, trace=expected)
        require(json.dumps(row, sort_keys=True) == json.dumps(predicted, sort_keys=True),
                "ledger " + policy + " " + cuts)


def mutations(rows):
    yield "omit", rows[:-1]
    yield "duplicate", rows + rows[:1]
    yield "reorder", rows[::-1]
    bad = deepcopy(rows)
    bad[0]["revision"] = "stale"
    yield "revision", bad
    bad = deepcopy(rows)
    bad[0]["sha256"]["worker.py"] = "other"
    yield "subject", bad
    for name, case, tag, occurrence, field, replacement in [
        ("request", 0, "to", 0, 2, "ADD Z9 1"),
        ("cut", 0, "cut", 0, 1, "pass"),
        ("retry key", 2, "from", 2, 2, "ADD Z9 1\n"),
        ("cache", 2, "from", 3, 2, "WROTE ACK K7\n"),
        ("reply", 4, "to", -1, 2, "ACK K7"),
        ("verdict", 4, "from", -1, 2, "RESULT CONFIRMED 1\n"),
        ("budget", 4, "from", -1, 2, "RESULT AMBIGUOUS EXHAUSTED 2\n"),
        ("lost effect", 0, "counter", 0, 1, "EAGAIN"),
        ("extra effect", 4, "counter", 0, 1, 2),
        ("masked duplicate", 5, "counter", 0, 1, 1),
        ("residue", 1, "counter", 0, 2, 1),
        ("exit", 1, "settled", 0, 2, 1),
        ("pipe", 2, "settled", 1, 4, [True, False]),
        ("unread", 3, "settled", 0, 3, "ADD K7 1\n"),
        ("fd", 5, "closed", 0, 1, False),
    ]:
        bad = deepcopy(rows)
        event = [e for e in bad[case]["trace"] if e[0] == tag][occurrence]
        event[field] = replacement
        yield name, bad
    bad = deepcopy(rows)
    trace = bad[4]["trace"]
    trace.insert(-5, ["from", trace[1][2], "ADD K7 1\n"])
    yield "third call", bad


if __name__ == "__main__":
    meta = provenance()
    rows = [json.loads(line) for line in Path(sys.argv[1]).read_text().splitlines()]
    audit(rows, meta)
    print(json.dumps({"accepted": len(rows)}), flush=True)
    count = 0
    for name, altered in mutations(rows):
        try:
            audit(altered, meta)
        except Rejected as error:
            print(json.dumps({"rejected": name, "reason": str(error)}), flush=True)
            count += 1
        else:
            raise SystemExit("accepted mutation " + name)
    require(count == 21, "control count")
