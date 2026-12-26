"""Independent post-step accounting from frozen object and descriptor intervals."""

import errno
import hashlib
import json


class Rejection(Exception):
    """Only an explicit evidence mismatch may produce a rejection receipt."""


def require(condition, reason):
    if not condition:
        raise Rejection(reason)


def equal(actual, expected, reason):
    require(json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True), reason)


def fields(value, names, reason):
    require(type(value) is dict and set(value) == set(names), reason)


def identity(value):
    require(type(value) is list and len(value) == 5, "probe-shape")
    fd, device, inode, length, digest = value
    require(all(type(n) is int for n in (fd, device, inode, length)), "probe-shape")
    require(fd >= 0 and device >= 0 and inode > 0 and length >= 0, "probe-range")
    require(type(digest) is str and len(digest) == 64, "probe-shape")
    return fd, device, inode


def probe(subject, data):
    return [*subject, len(data), hashlib.sha256(data).hexdigest()]


# Inclusive post-step lifetimes, derived from the original protocol.
CHARGES = {
    "central": {"A1": (2, 7), "A2": (5, 9), "A4": (9, 11)},
    "delegated": {"A1": (2, 7), "B1": (6, 10), "A4": (9, 11)},
}
ROSTER = [
    (policy, fault, length)
    for fault, length in ((None, 12), ("rollback-leak", 1), ("early-credit", 4), ("alias-leak", 8))
    for policy in CHARGES
]


def validate_roster(rows, source):
    require(type(rows) is list and len(rows) == len(ROSTER), "count")
    for row, (policy, fault, length) in zip(rows, ROSTER):
        fields(row, ("source", "policy", "fault", "steps", "cleanup"), "row-shape")
        require(row["policy"] == policy, "policy")
        require(row["fault"] == fault, "fault")
        equal(row["source"], source, "source")
        require(type(row["steps"]) is list and len(row["steps"]) == length, "step-count")
        require(type(row["cleanup"]) is dict, "cleanup-shape")


def check_row(row, trace):
    policy, fault = row["policy"], row["fault"]
    intervals = CHARGES[policy]
    subjects = {}
    for i, step in enumerate(row["steps"], 1):
        require(type(step) is list and len(step) == 5, "step-shape")
        action, key, result, evidence, state = step
        equal([action, key], trace[i - 1], "operation")
        fields(state, ("live", "charged", "free"), "state-shape")
        require(type(state["live"]) is dict, "live-shape")

        if action == "partial":
            expected = "failed"
        elif action == "create":
            expected = "created" if key in intervals else "quota"
        elif action == "close":
            expected = "closed" if key in intervals else "absent"
        else:
            expected = {"borrow": "borrowed", "cancel": "cancelled", "settle": "settled"}[action]
        require(result == expected, "result")

        closing = expected in ("failed", "closed", "cancelled", "settled")
        closing &= not (fault == "rollback-leak" and action == "partial")
        closing &= not (fault == "alias-leak" and action == "settle")
        names = {"created": {"opened", "fresh", "written"}, "failed": {"opened", "errno"}}
        required = names.get(expected, set())
        if closing:
            required.add("closed")
        fields(evidence, required, "evidence-shape")
        if "opened" in required:
            subjects[key] = identity(evidence["opened"])
            equal(evidence["opened"], probe(subjects[key], b""), "opening")
        if expected == "created":
            equal(evidence["fresh"], probe(subjects[key], bytes(4096)), "fresh")
            equal(evidence["written"], 4096, "write")
        if expected == "failed":
            equal(evidence["errno"], errno.EINVAL, "failure")
        if closing:
            target = "A1/lease" if action == "settle" else key
            equal(evidence["closed"], [subjects[target][0], errno.EBADF], "close")

        charged = {k for k, (start, end) in intervals.items() if start <= i <= end}
        live = charged.copy()
        if i >= 4:
            live.discard("A1")
        if 3 <= i <= 7 or (i == 8 and fault == "alias-leak"):
            live.add("A1/lease")
        if fault == "rollback-leak":
            live.add("A0")
        if fault == "early-credit" and i == 4:
            charged.remove("A1")
        fields(state["live"], live, "live-set")
        if i == 3:
            alias = identity(state["live"]["A1/lease"])
            require(alias[1:] == subjects["A1"][1:], "alias")
            subjects["A1/lease"] = alias
        require(len({subjects[k][0] for k in live}) == len(live), "fd-collision")
        objects = {name.split("/")[0] for name in live}
        require(len({subjects[k][1:] for k in live}) == len(objects), "object-collision")
        for name in sorted(live):
            marker = name.split("/")[0].encode("ascii")
            data = b"" if name == "A0" else marker * 2048
            equal(state["live"][name], probe(subjects[name], data), "contents")

        free = {"root": 2 - len(charged)}
        if policy == "delegated":
            for owner in ("A", "B"):
                free[owner] = 1 - sum(k.startswith(owner) for k in charged)
        equal(state["free"], free, "credit")
        equal(state["charged"], sorted(charged), "charges")

    equal(row["cleanup"], {k: [subjects[k][0], errno.EBADF] for k in live}, "cleanup")
    expected_gap = {None: [], "rollback-leak": ["A0"], "early-credit": ["A1"], "alias-leak": ["A1"]}
    equal(sorted(objects - charged), expected_gap[fault], "gap")
    return {"policy": policy, "fault": fault, "steps": len(row["steps"]),
            "uncharged": sorted(objects - charged), "cleanup": sorted(live)}


def verify(rows, source, trace):
    validate_roster(rows, source)
    return [check_row(row, trace) for row in rows]
