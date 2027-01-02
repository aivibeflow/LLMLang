"""Independent prefix ledger and preregistered notification expectations."""

import json
import sys
from copy import deepcopy
from pathlib import Path

from pin import pinned

# Only S, R, W and V consume entries. These are fixture predictions.
NETWORK = {
    "carry": "set bypass empty consume retry empty block wake validated",
    "late-direct": "bypass empty block wake retry empty block wake validated",
    "late-pending": "bypass empty set consume retry empty block wake validated",
    "coalesced": "bypass empty set merge consume validated",
    "rearm-gap": "bypass empty block wake retry silent bypass",
    "quiet": "bypass silent empty block wake validated",
}
PHASE = {
    "arm": "armed", "block": "blocked", "wake": "inspect", "consume": "inspect",
    "bypass": "ready", "validated": "ready", "retry": "idle", "drain": "idle",
}


def expected_events(name, tokens, fault):
    predictions = iter(NETWORK[name].split())
    fixed = {"B": "begin", "A": "arm", "P": "publish", "D": "drain"}
    events = []
    for token in tokens:
        if token[0] in "SRWV":
            event = next(predictions)
        elif token[0] == "C":
            event = "ignore" if token == "C7" else "request"
        else:
            event = fixed[token[0]]
        events.append(event)
    if next(predictions, None) is not None:
        raise ValueError("unused prediction")
    if fault == "trust-bit":
        events[tokens.index("V"):] = ["false terminal"]
    elif fault == "match-id-only":
        events[tokens.index("C7"):] = ["wrong cancellation"]
    elif fault == "release-at-cancel":
        events[tokens.index("C8"):] = ["early reuse"]
    elif fault == "clear-before-wait":
        events[tokens.index("W"):] = ["block", "missed wake"]
    elif fault == "omit-recheck":
        events[-2:] = ["empty", "block", "missed wake"]
    return events


def ledger(request, tokens, events):
    # Derive ownership from admission, publication and drain positions.
    generation = 8 if "B8" in tokens else 7
    active = tokens[tokens.index(f"B{generation}"):]
    published = f"P{generation}" in active
    drained = "D" in active
    cancelled = "C8" in active and "P8" not in active[:active.index("C8")]
    first = [7, "ok", request["length"]]
    current = [generation, "cancelled" if cancelled else "ok",
               0 if cancelled else request["length"]]
    terminals = [first] if "D" in tokens else []
    if generation == 8 and drained:
        terminals.append(current)
    if events[-1] == "false terminal":
        terminals.append(first)

    # A sticky bit survives generation changes. Direct wakes bypass it.
    last_bit = next((e for e in reversed(events) if e in ("set", "consume")), None)
    pending = last_bit == "set"
    if "merge" in events and "block" in events:
        pending = False  # The clear-before-wait control discarded this bit.
    phase = next((PHASE[e] for e in reversed(events) if e in PHASE), "idle")
    return {
        "request": request, "generation": generation,
        "lease": not drained and events[-1] != "early reuse",
        "reader": not published,
        "cancelled": "C8" in active or events[-1] == "wrong cancellation",
        "slot": current if published and not drained else None,
        "armed": phase in ("armed", "blocked"), "pending": pending,
        "phase": phase, "terminals": terminals,
    }


def reference(cases, source):
    roster = [(name, None, "ok") for name in NETWORK] + cases["controls"]
    if list(NETWORK) != [name for name, _ in cases["schedules"]]:
        raise ValueError("schedule roster")
    rows = []
    for name, fault, verdict in roster:
        tokens = dict(cases["schedules"])[name].split()
        events = expected_events(name, tokens, fault)
        if fault == "omit-recheck":
            tokens = tokens[:-1] + ["W", "V"]
        trace = []
        for i, event in enumerate(events, 1):
            state = ledger(cases["request"], tokens[:i], events[:i])
            trace.append([tokens[i - 1], event, state])
        rows.append(dict(source=source, name=name, fault=fault, trace=trace, verdict=verdict))
    return rows


def compare(rows, expected):
    if len(rows) != len(expected):
        raise ValueError("attempt count")
    for i, (row, target) in enumerate(zip(rows, expected)):
        if json.dumps(row, sort_keys=True) != json.dumps(target, sort_keys=True):
            raise ValueError(f"attempt {i + 1} differs from the registered ledger")


def controls(rows, expected):
    mutations = {
        "omit": rows[1:], "duplicate": [rows[0], *rows],
        "reorder": [rows[1], rows[0], *rows[2:]],
        "stale": deepcopy(rows), "generation": deepcopy(rows),
        "verdict": deepcopy(rows), "bit": deepcopy(rows),
    }
    mutations["stale"][0]["source"]["sha256"]["cases.json"] = "0" * 64
    mutations["generation"][0]["trace"][-1][2]["terminals"][-1][0] = 7
    mutations["verdict"][0]["verdict"] = "missed wake"
    mutations["bit"][0]["trace"][6][2]["pending"] = False
    for name, changed in mutations.items():
        try:
            compare(changed, expected)
        except ValueError:
            continue
        raise ValueError(f"undetected change {name}")
    return list(mutations)


def unique_keys(pairs):
    if len(dict(pairs)) != len(pairs):
        raise ValueError("duplicate JSON key")
    return dict(pairs)


if __name__ == "__main__":
    fixture, provenance = pinned()
    attempts = [json.loads(line, object_pairs_hook=unique_keys)
                for line in Path(sys.argv[2]).read_text().splitlines()]
    oracle = reference(fixture, provenance)
    compare(attempts, oracle)
    rejected = controls(attempts, oracle)
    counts = {}
    for row in attempts[:len(NETWORK)]:
        events = [step[1] for step in row["trace"]]
        counts[row["name"]] = {key: events.count(key)
                               for key in ("set", "merge", "wake", "consume", "retry", "drain")}
    print(json.dumps({"source": provenance, "counts": counts, "rejected": rejected,
                      "faults": {r["fault"]: r["verdict"] for r in attempts if r["fault"]}},
                     sort_keys=True))
