"""Compare bounded capture policies on archived synthetic MCP diagnostics."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import sqlite3
import sys

HERE = Path(__file__).resolve().parent
ATTRIBUTION = HERE.parent / "MCP-ATTRIBUTION-01"
sys.path.insert(0, str(ATTRIBUTION))
from run import Binding, CAUSES, PRODUCER, checked_attribution, event, oracle, variants

POLICIES = {
    "metadata": 20,
    "redacted": 10,
}
ROLES = (*CAUSES, "terminal")
CODES = ("stale-revision", "schema-rejected")
MARKER = "fixture_private_free_text_6714"
LIMITS = (2, 4, 6)
CLOCKS = (0, 9, 10, 19, 20)


def store(db, attempt, policy, inputs, cap, guarded):
    """Save only integer role and verdict codes with optional allowlisted diagnostics."""
    ttl = POLICIES[policy]
    kept = 0
    for supplied, diagnostic in inputs:
        if supplied.role not in PRODUCER:
            continue
        if supplied != event(attempt, supplied.role, supplied.verdict):
            continue
        options = ("sealed",) if supplied.role == "terminal" else ("pass", "fail")
        if supplied.verdict not in options:
            continue
        slot = ROLES.index(supplied.role)
        if kept == cap:
            if guarded:
                db.execute("INSERT OR IGNORE INTO overflow VALUES (?, ?)", (slot, ttl))
            continue
        code = CODES.index(diagnostic) if policy == "redacted" and diagnostic in CODES else None
        db.execute("INSERT INTO captured VALUES (?, ?, ?, ?)", (slot, options.index(supplied.verdict), code, ttl))
        kept += 1


def recover(db, binding, clock):
    """Recover exact events and conservatively mark slots with omitted evidence."""
    events = []
    for slot, verdict in db.execute("SELECT slot, verdict FROM captured WHERE expiry > ?", (clock,)):
        role = ROLES[slot]
        values = ("sealed",) if role == "terminal" else ("pass", "fail")
        events.append(event(binding, role, values[verdict]))
    omitted = {ROLES[slot] for (slot,) in db.execute("SELECT DISTINCT slot FROM overflow WHERE expiry > ?", (clock,))}
    causes, unknown, unsealed = checked_attribution(binding, events)
    return (
        tuple(role for role in causes if role not in omitted),
        tuple(role for role in CAUSES if role in unknown or role in omitted),
        unsealed or "terminal" in omitted,
    )


def score(db, counts, current, expected, clock):
    """Track accuracy, unsupported positive attribution and incomplete coverage."""
    causes, unknown, unsealed = current
    counts["cases"] += 1
    counts["exact"] += current == expected
    counts["unsupported_causes"] += len(set(causes).difference(expected[0]))
    counts["missed_known_causes"] += len(set(expected[0]).difference(causes))
    counts["unknown_slots"] += len(unknown)
    counts["unsealed"] += unsealed
    counts["visible_reports"] += db.execute("SELECT count(*) FROM captured WHERE expiry > ?", (clock,)).fetchone()[0]
    counts["visible_codes"] += db.execute(
        "SELECT count(code) FROM captured WHERE expiry > ?", (clock,)
    ).fetchone()[0]


def audit(db):
    """Enumerate matched faults and delivery variants at each policy setting."""
    binding = Binding()
    stats = {}
    witness = None
    for flags in product((False, True), repeat=len(CAUSES)):
        inputs = tuple(event(binding, role, "fail" if failed else "pass")
                       for role, failed in zip(CAUSES, flags, strict=True))
        terminal = event(binding, "terminal", "sealed")
        for variant, history in variants(binding, (*inputs, terminal)).items():
            expected = oracle(flags, variant)
            for ordered in (history, history[::-1]):
                payloads = tuple((entry, CODES[index % len(CODES)] if index % 2 else MARKER)
                                 for index, entry in enumerate(ordered))
                for policy, cap, guarded in product(POLICIES, LIMITS, (False, True)):
                    db.execute("DELETE FROM captured")
                    db.execute("DELETE FROM overflow")
                    store(db, binding, policy, payloads, cap, guarded)
                    assert MARKER not in "\n".join(db.iterdump())
                    for clock in CLOCKS:
                        current = recover(db, binding, clock)
                        key = f"{policy}/{cap}/{clock}/{'guarded' if guarded else 'prefix'}"
                        counts = stats.setdefault(key, Counter())
                        score(db, counts, current, expected, clock)
                        if guarded:
                            assert set(current[0]).issubset(expected[0]), (key, variant, current, expected)
                        if clock >= POLICIES[policy]:
                            assert current == ((), CAUSES, True), current
                        if cap == 6 and clock < POLICIES[policy]:
                            assert current == expected, (key, variant, current, expected)
                        if witness is None and set(current[0]).difference(expected[0]):
                            witness = {"setting": key, "delivery_variant": variant, "fault_mask": flags,
                                       "expected": expected, "observed": current}
    assert witness is not None
    return stats, witness


def main():
    """Emit a deterministic ledger using a scratch SQLite database."""
    db = sqlite3.connect(":memory:")
    try:
        db.execute("CREATE TABLE captured(slot INTEGER, verdict INTEGER, code INTEGER, expiry INTEGER)")
        db.execute("CREATE TABLE overflow(slot INTEGER PRIMARY KEY, expiry INTEGER)")
        counts, witness = audit(db)
    finally:
        db.close()
    print(json.dumps({
        "python": sys.version.split()[0], "sqlite": sqlite3.sqlite_version,
        "source_sha256": {
            "run.py": sha256(Path(__file__).read_bytes()).hexdigest(),
            "MCP-ATTRIBUTION-01/run.py": sha256((ATTRIBUTION / "run.py").read_bytes()).hexdigest(),
        },
        "fault_masks": 16, "delivery_variants": 9, "arrival_orders": ["forward", "reverse"],
        "retention_ticks": POLICIES, "capture_limits": LIMITS, "observation_ticks": CLOCKS,
        "by_setting": counts, "first_unsupported_attribution": witness,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
