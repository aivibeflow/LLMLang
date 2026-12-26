"""Reconstruct each prefix from event positions, independently of replay."""

import json
import sys
from copy import deepcopy
from pathlib import Path

from provenance import inputs


class Mismatch(ValueError):
    pass


def unique_object(pairs):
    result = dict(pairs)
    if len(result) != len(pairs):
        raise Mismatch("duplicate JSON key")
    return result


def ledger(operation, positions, arm, fault, prefix):
    """Evaluate facts at a prefix length. Positions are one-based."""
    publish = positions["P"]
    signal = positions["S"]
    wait = positions["W"]
    recheck = positions["R"]
    cancel = positions.get("C", float("inf"))
    bypass = publish < recheck and fault != "skip-recheck"
    armed_at_signal = positions["A"] < signal and not (bypass and recheck < signal)
    emits = fault != "drop-signal" and (arm == "always" or armed_at_signal)
    sent = emits and signal <= prefix
    direct = sent and not bypass and wait < signal
    consumed = sent and not bypass and signal < wait <= prefix
    skipped = bypass and recheck <= prefix

    wait_state = "idle"
    if skipped:
        wait_state = "bypass"
    elif wait <= prefix:
        wait_state = "completed" if sent else "blocked"

    attempted = positions["D"] <= prefix
    missed = attempted and wait_state == "blocked"
    drained = attempted and not missed
    requested = cancel <= prefix
    early = fault == "release-on-request" and requested
    overwritten = fault == "overwrite-reply" and requested
    duplicate = fault == "settle-twice" and requested

    cancelled = cancel < publish or overwritten
    record = {
        "operation": operation, "transport": "OK",
        "status": "cancelled" if cancelled else "success",
        "bytes": 0 if cancelled else operation["length"],
    }
    violation = ""
    if missed:
        violation = "missed wake"
    elif early:
        violation = "premature reuse"
    elif overwritten:
        violation = "wrong disposition"
    elif duplicate:
        violation = "duplicate terminal"

    return {
        "operation": operation,
        "server_read": prefix < publish,
        "leased": not (drained or early),
        "reserved": not drained,
        "slot": record if publish <= prefix and not drained else None,
        "cancelled": requested,
        "armed": positions["A"] <= prefix and not (skipped or consumed or direct),
        "pending": sent and not (direct or consumed),
        "wait": wait_state,
        "signals": int(sent),
        "wakes": int(direct),
        "terminals": [record] * (int(drained) + int(duplicate)),
        "violation": violation,
    }


def reference(cases, source):
    schedules = dict(cases["schedules"])
    roster = [(arm, name, None) for arm in cases["arms"] for name in schedules]
    roster.extend(("armed", name, fault) for name, fault in cases["faults"])
    expected = []
    for arm, name, fault in roster:
        tokens = schedules[name].split()
        positions = {token: i for i, token in enumerate(tokens, 1)}
        states = [
            ledger(cases["operation"], positions, arm, fault, i)
            for i in range(len(tokens) + 1)
        ]
        trace = [
            {"token": token, "before": states[i], "after": states[i + 1]}
            for i, token in enumerate(tokens)
        ]
        expected.append({
            "source": source, "arm": arm, "schedule": name, "fault": fault,
            "trace": trace, "verdict": states[-1]["violation"] or "ok",
        })
    return expected


def compare(rows, expected):
    if len(rows) != len(expected):
        raise Mismatch("attempt count")
    for index, (actual, target) in enumerate(zip(rows, expected)):
        # JSON equality here distinguishes false from 0 and 1.0 from 1.
        for key in target:
            if key not in actual or json.dumps(actual[key], sort_keys=True) != json.dumps(
                target[key], sort_keys=True
            ):
                raise Mismatch(f"attempt {index + 1}, field {key}")
        if actual.keys() != target.keys():
            raise Mismatch(f"extra fields at attempt {index + 1}")


def controls(rows, expected):
    def require_rejection(name, changed):
        try:
            compare(changed, expected)
        except Mismatch:
            return name
        raise ValueError(f"undetected evidence change {name}")

    rejected = [
        require_rejection("deletion", rows[:-1]),
        require_rejection("duplication", [rows[0], *rows]),
        require_rejection("order", [rows[1], rows[0], *rows[2:]]),
    ]
    stale = deepcopy(rows)
    stale[0]["source"]["sha256"]["cases.json"] = "0" * 64
    rejected.append(require_rejection("stale hash", stale))
    swapped = deepcopy(rows)
    swapped[0]["trace"][0]["before"]["operation"]["id"] += 1
    rejected.append(require_rejection("operation", swapped))
    flipped = deepcopy(rows)
    flipped[0]["verdict"] = "missed wake"
    rejected.append(require_rejection("verdict", flipped))
    return rejected


def summarize(rows, rejected):
    totals = {"always": 0, "armed": 0}
    pairs = {}
    faults = {}
    for row in rows:
        if row["fault"]:
            faults[row["fault"]] = row["verdict"]
            continue
        last = row["trace"][-1]["after"]
        arm = row["arm"]
        totals[arm] += last["signals"]
        pairs.setdefault(row["schedule"], {})[arm] = last["signals"]
    if len(pairs) != 6 or len(faults) != 5 or "ok" in faults.values():
        raise Mismatch("incomplete controls")
    saving = totals["armed"] < totals["always"] and all(
        pair["armed"] <= pair["always"] for pair in pairs.values()
    )
    return {
        "attempts": len(rows), "faults": faults, "rejected_changes": rejected,
        "signals": totals, "pairs": pairs, "saving": saving,
        "implementation": rows[0]["source"]["implementation"],
    }


if __name__ == "__main__":
    fixture, provenance = inputs(sys.argv[1])
    attempts = [
        json.loads(line, object_pairs_hook=unique_object)
        for line in Path(sys.argv[2]).read_text().splitlines()
    ]
    oracle = reference(fixture, provenance)
    compare(attempts, oracle)
    summary = summarize(attempts, controls(attempts, oracle))
    print(json.dumps(summary, sort_keys=True))
    if not summary["saving"]:
        sys.exit(1)
