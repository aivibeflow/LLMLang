"""Compare four source profiles on one exact Git/SQLite publication interface."""

import argparse
from collections import Counter
from dataclasses import asdict
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE_DIR = ROOT / "research/language-design/RT-03/COMMON-RESOURCE-PROFILES-01"
sys.path.insert(0, str(SOURCE_DIR))
import check as resource

BASELINE = "c0e63a94ba8b80008e7ac6994ca7ef236c4bc177"
ROUTES = {"C1": resource.describe_pure, "C2": resource.imperative,
          "C3": resource.actor, "C4": resource.effectful}
SCENARIOS = ("fresh", "scalar_only", "reordered_effects", "stale_provider",
             "omitted_schedule", "revoked_generation", "stale_parent", "retry")
FIXED = "".join(resource.ORDERED)
PROVIDER = sha256(b"reference provider and scope 1").hexdigest()
REBOUND = sha256(b"reference provider and scope 2").hexdigest()
SCHEMA = """
CREATE TABLE policy (key TEXT PRIMARY KEY CHECK(key='publish'), generation INTEGER NOT NULL, active INTEGER NOT NULL);
CREATE TABLE selections (subject TEXT PRIMARY KEY, tree TEXT NOT NULL, generation INTEGER NOT NULL);
CREATE TABLE history (ordinal INTEGER PRIMARY KEY, subject TEXT NOT NULL, previous TEXT, tree TEXT NOT NULL,
                      generation INTEGER NOT NULL);
INSERT INTO policy VALUES ('publish', 1, 1);
"""


def encode(value):
    """Encode exact fixture values independently of Git or SQLite storage."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()


def digest(value):
    return sha256(encode(value)).hexdigest()


def git(repo, *arguments, body=None):
    """Use a disposable local Git object store with controlled configuration."""
    return subprocess.run(["git", "-C", str(repo), *arguments], input=body, capture_output=True,
                          check=True, timeout=15,
                          env={**os.environ, "LC_ALL": "C", "GIT_CONFIG_NOSYSTEM": "1",
                               "GIT_CONFIG_GLOBAL": "/dev/null"}).stdout


def archive(repo, evidence):
    """Write an immutable one-file tree and return its exact Git identity."""
    blob = git(repo, "hash-object", "-w", "--stdin", body=encode(evidence)).decode().strip()
    tree = git(repo, "mktree", body=f"100644 blob {blob}\tevidence.json\n".encode())
    return tree.decode().strip()


def load(repo, tree):
    """Read the selected tree through Git and reject malformed inventory."""
    line = git(repo, "ls-tree", "-z", tree)
    assert line.startswith(b"100644 blob ") and line.endswith(b"\tevidence.json\0")
    assert line.count(b"\0") == 1
    return json.loads(git(repo, "show", f"{tree}:evidence.json"))


def input_row(case):
    """Express the common state/resource source subject in a closed schema."""
    return {"initial": case.initial, "jobs": [asdict(job) for job in case.jobs],
            "target": case.target, "permitted": sorted(case.permitted)}


def observations(route, case):
    """Check the declared delivery scope against the independent source oracle."""
    scope = resource.ORDERS if route == "C3" else (resource.ORDERED,)
    seen = {}
    for order in scope:
        observed = ROUTES[route](case, order)
        resource.check_trace(case, order, observed)
        seen["".join(order)] = resource.encode_result(observed)
    return json.loads(encode(seen))


def envelope(route, case_id, observed, source, provider):
    """Bind source, input, provider, and ordered observations to one action."""
    return {"profile": route, "input": case_id, "source": source, "provider": provider,
            "projection": "ordered-effects-and-settlement", "schedules": observed,
            "action": digest([route, case_id, source, provider, sorted(observed)])}


def publish(db, repo, subject, expected, candidate, generation, parent):
    """Check exact authority, evidence, scope and parent within one transaction."""
    with db:
        db.execute("BEGIN IMMEDIATE")
        if db.execute("SELECT generation,active FROM policy WHERE key='publish'").fetchone() != (generation, 1):
            return "authority"
        actual = load(repo, candidate)
        for key in ("profile", "input", "source", "provider", "projection"):
            if actual.get(key) != expected[key]:
                return key
        if set(actual.get("schedules", {})) != set(expected["schedules"]):
            return "schedule-coverage"
        if actual.get("action") != expected["action"]:
            return "action"
        if actual["schedules"] != expected["schedules"]:
            return "trace"
        old = db.execute("SELECT tree FROM selections WHERE subject=?", (subject,)).fetchone()
        current = old[0] if old else None
        if current == candidate:
            return "already-selected"
        if parent != current:
            return "parent"
        db.execute("INSERT OR REPLACE INTO selections VALUES (?,?,?)", (subject, candidate, generation))
        db.execute("INSERT INTO history(subject,previous,tree,generation) VALUES (?,?,?,?)",
                   (subject, parent, candidate, generation))
        return "published"


def mutants(normal):
    """Construct separate single-field controls while preserving relevant values."""
    changed = json.loads(encode(normal))
    observed = changed["schedules"][FIXED]
    observed[1] = list(reversed(observed[1]))
    scalar = {**normal, "projection": "scalar", "schedules": {k: v[0] for k, v in normal["schedules"].items()}}
    return scalar, changed


def timeline(db, repo, route, case_id, observed, source):
    """Check independent prior state, scope, artifact and authorization outcomes."""
    normal = envelope(route, case_id, observed, source, PROVIDER)
    rebound = envelope(route, case_id, observed, source, REBOUND)
    one_order = envelope(route, case_id, {FIXED: observed[FIXED]}, source, PROVIDER)
    scalar, reordered = mutants(normal)
    candidate = archive(repo, normal)
    new = archive(repo, rebound)
    scoped_attempts = {
        "fresh": (normal, candidate, 1, None),
        "scalar_only": (normal, archive(repo, scalar), 1, candidate),
        "reordered_effects": (normal, archive(repo, reordered), 1, candidate),
        "stale_provider": (rebound, candidate, 1, candidate),
        "omitted_schedule": (normal, archive(repo, one_order), 1, candidate),
        "revoked_generation": (rebound, new, 1, candidate),
        "stale_parent": (rebound, new, 2, None),
        "retry": (rebound, new, 2, candidate),
    }
    expect_statuses = {
        "fresh": "published", "scalar_only": "projection", "reordered_effects": "trace",
        "stale_provider": "provider", "omitted_schedule": "schedule-coverage" if route == "C3" else "already-selected",
        "revoked_generation": "authority", "stale_parent": "parent", "retry": "published",
    }
    subject = f"{route}/{case_id}"
    outcomes = {}
    for name in SCENARIOS:
        if name == "revoked_generation":
            with db:
                db.execute("UPDATE policy SET generation=2, active=0")
        if name == "stale_parent":
            with db:
                db.execute("UPDATE policy SET active=1")
        before = db.execute("SELECT tree FROM selections WHERE subject=?", (subject,)).fetchone()
        result = publish(db, repo, subject, *scoped_attempts[name])
        assert result == expect_statuses[name], (route, name, result)
        after = db.execute("SELECT tree FROM selections WHERE subject=?", (subject,)).fetchone()
        assert (after != before) == (result == "published")
        outcomes[name] = result
    entries = db.execute("SELECT previous,tree,generation FROM history WHERE subject=? ORDER BY ordinal",
                         (subject,)).fetchall()
    assert entries == [(None, candidate, 1), (candidate, new, 2)]
    assert load(repo, candidate)["provider"] == PROVIDER and load(repo, new)["provider"] == REBOUND
    with db:
        db.execute("UPDATE policy SET generation=1, active=1")
    return {"outcomes": outcomes, "publication_history": entries, "declared_schedules": sorted(observed)}


def run(root):
    """Compare all four profiles and eight scenarios on one fixed input corpus."""
    source = sha256((SOURCE_DIR / "check.py").read_bytes()).hexdigest()
    repo = root / "archive"
    repo.mkdir()
    git(repo, "init", "-q", "--bare", "--object-format=sha1")
    db = sqlite3.connect(root / "selection.sqlite")
    assert db.execute("PRAGMA journal_mode = WAL").fetchone() == ("wal",)
    db.executescript(SCHEMA)
    results = {}
    for initial, a, b, target, permitted in product(
        (0, 2), ((-2, False), (1, True)), ((2, False), (-1, True)), "ab", ("ab", "b")
    ):
        case = resource.Input(initial, (resource.Job(*a), resource.Job(*b)), target, frozenset(permitted))
        inputs = input_row(case)
        case_id = digest(inputs)
        candidates = {route: observations(route, case) for route in ROUTES}
        fixed = candidates["C1"][FIXED]
        assert all(candidate[FIXED] == fixed for candidate in candidates.values())
        outcomes = {route: timeline(db, repo, route, case_id, observed, source)
                    for route, observed in candidates.items()}
        results[case_id] = {
            "input": inputs, "models": outcomes, "ordered_observation_sha256": digest(fixed),
            "actor_observation_sha256": digest(candidates["C3"]),
            "actor_distinct_trace_count": len({digest(row) for row in candidates["C3"].values()}),
            "actor_distinct_balance_count": len({row[0] for row in candidates["C3"].values()}),
        }
    db.close()
    git(repo, "fsck", "--no-progress", "--full")
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    args = parser.parse_args()
    with TemporaryDirectory(dir=args.scratch, prefix="llmlang-profile-audit-") as root:
        results = run(Path(root))
    counts = Counter(status for case in results.values() for row in case["models"].values()
                     for status in row["outcomes"].values())
    print(json.dumps({
        "schema": "llmlang-profile-publication-audit/1", "baseline": BASELINE,
        "sources": {path.name: sha256(path.read_bytes()).hexdigest() for path in (Path(__file__), SOURCE_DIR / "check.py")},
        "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
        "git": resource.git("--version"), "kernel": platform.release(), "cases": len(results),
        "profiles": list(ROUTES), "counts": counts, "results": results,
    }, indent=2))


if __name__ == "__main__":
    main()
