"""Reconcile observed descriptors with independently specified lifetime intervals."""

import errno
import hashlib
import json
import sys
from copy import deepcopy
from pathlib import Path

from pin import pinned

# Successful objects and their inclusive post-step charge intervals.
INTERVALS = {
    "central": {"A1": (2, 7), "A2": (5, 9), "A4": (9, 11)},
    "delegated": {"A1": (2, 7), "B1": (6, 10), "A4": (9, 11)},
}


def require(condition, label):
    if not condition:
        raise ValueError(label)


def same(actual, expected, label):
    require(json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True), label)


def identity(probe):
    require(len(probe) == 5 and all(type(v) is int for v in probe[:4]), "stat fields")
    require(probe[0] >= 0 and probe[1] >= 0 and probe[2] > 0, "object identity")
    return probe[:3]


def probe(subject, data):
    return subject + [len(data), hashlib.sha256(data).hexdigest()]


def check_attempt(row, cases, source, policy, fault, stop):
    trace = cases["trace"]
    if stop:
        trace = trace[:next(i for i, (action, _) in enumerate(trace, 1) if action == stop)]
    require(len(row["steps"]) == len(trace), "step count")
    intervals = INTERVALS[policy]
    objects = {}
    expected = []
    size = cases["bytes"]
    for index, ((action, key), observed) in enumerate(zip(trace, row["steps"]), 1):
        evidence = {}
        if action == "partial" or (action == "create" and key in intervals):
            subject = identity(observed[3]["opened"])
            objects[key] = subject
            evidence["opened"] = probe(subject, b"")
            if action == "partial":
                result = "failed"
                evidence["errno"] = errno.EINVAL
                if fault != "rollback-leak":
                    evidence["closed"] = [subject[0], errno.EBADF]
            else:
                result = "created"
                evidence.update(fresh=probe(subject, bytes(size)), written=size)
        elif action == "create":
            result = "quota"
        elif action == "borrow":
            result = "borrowed"
            alias = identity(observed[4]["live"]["A1/lease"])
            same(alias[1:], objects["A1"][1:], "alias object")
            objects["A1/lease"] = alias
        elif action == "close" and key not in intervals:
            result = "absent"
        else:
            result = {"close": "closed", "settle": "settled", "cancel": "cancelled"}[action]
            name = "A1/lease" if action == "settle" else key
            if not (fault == "alias-leak" and action == "settle"):
                evidence["closed"] = [objects[name][0], errno.EBADF]

        active = sorted(k for k, (first, last) in intervals.items() if first <= index <= last)
        names = [k for k in active if k != "A1" or index < 4]
        if 3 <= index <= 7 or (fault == "alias-leak" and index == 8):
            names.append("A1/lease")
        if fault == "rollback-leak":
            names.append("A0")
        if fault == "early-credit" and index == 4:
            active.remove("A1")

        require(len({objects[n][0] for n in names}) == len(names), "live descriptor collision")
        require(len({tuple(objects[n][1:]) for n in names}) == len({n[:2] for n in names}),
                "distinct live objects")
        live = {}
        for name in names:
            data = b"" if name == "A0" else bytes(map(ord, name[:2])) * (size // 2)
            live[name] = probe(objects[name], data)
        free = {"root": 2 - len(active)}
        if policy == "delegated":
            for owner in "AB":
                free[owner] = 1 - sum(k.startswith(owner) for k in active)
        expected.append([action, key, result, evidence, dict(free=free, charged=active, live=live)])

    cleanup = {name: [objects[name][0], errno.EBADF] for name in names}
    same(row, dict(source=source, policy=policy, fault=fault, steps=expected, cleanup=cleanup),
         f"{policy} {fault} trace")
    outstanding = set(n[:2] for n in names) - set(active)
    same(sorted(outstanding), {None: [], "rollback-leak": ["A0"], "early-credit": ["A1"],
                               "alias-leak": ["A1"]}[fault], "uncredited live object")
    return dict(policy=policy, fault=fault, outcomes=[step[2] for step in expected],
                uncharged=sorted(outstanding), cleanup=sorted(cleanup))


def verify(rows, cases, source):
    roster = [(policy, None, None) for policy in INTERVALS]
    roster.extend((policy, fault, stop) for fault, stop in cases["controls"] for policy in INTERVALS)
    require(len(rows) == len(roster), "roster length")
    return [check_attempt(row, cases, source, *entry) for row, entry in zip(rows, roster)]


def controls(rows, cases, source):
    edits = {"omit": rows[:-1], "duplicate": rows + rows[:1],
             "order": [rows[1], rows[0], *rows[2:]]}
    for name in ("stale", "credit", "alias", "contents", "close", "result", "cleanup"):
        edits[name] = deepcopy(rows)
    edits["stale"][0]["source"]["sha256"]["cases.json"] = "0" * 64
    edits["credit"][0]["steps"][3][4]["free"]["root"] += 1
    edits["alias"][0]["steps"][2][4]["live"]["A1/lease"][2] += 1
    edits["contents"][0]["steps"][3][4]["live"]["A1/lease"][4] = "0" * 64
    edits["close"][0]["steps"][0][3]["closed"][1] = 0
    edits["result"][0]["steps"][5][2] = "created"
    edits["cleanup"][2]["cleanup"].clear()
    for name, sample in edits.items():
        try:
            verify(sample, cases, source)
        except ValueError:
            continue
        raise ValueError(f"accepted mutation {name}")
    return list(edits)


def unique_keys(pairs):
    require(len(dict(pairs)) == len(pairs), "duplicate JSON key")
    return dict(pairs)


if __name__ == "__main__":
    fixture, provenance = pinned()
    attempts = [json.loads(line, object_pairs_hook=unique_keys)
                for line in Path(sys.argv[2]).read_text().splitlines()]
    summary = verify(attempts, fixture, provenance)
    rejected = controls(attempts, fixture, provenance)
    print(json.dumps(dict(source=provenance, attempts=summary, rejected=rejected), sort_keys=True))
