"""Replay exact public T11 observations through isolated SQLite crash and restart sequences."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T11 = HERE.parent / "T11-EXPIRY-COMPOSITION-01"
WORKER = HERE / "ledger.py"
MODULE = runpy.run_path(str(T11 / "run.py"))
EXIT = runpy.run_path(str(WORKER))["EXIT_FOR"]
POSITIONS = ("before_begin", "after_domain", "before_commit", "after_commit", "after_ack", "normal")
COMMITTED = {"after_commit", "after_ack", "normal"}
ACKNOWLEDGED = {"after_ack", "normal"}


def digest(raw):
    """Identify the exact archived domain observations and durability inputs."""
    return sha256(raw).hexdigest()


def frozen(value):
    """Compare model tuples and worker protocol arrays in one exact JSON representation."""
    return json.loads(json.dumps(value))


def snapshot(rows):
    """Project the observable committed state and a strictly ascending event history."""
    state = rows[-1] if rows else {"stock": (2, 0, 0, 0, 0, 0), "orders": (MODULE["EMPTY"], MODULE["EMPTY"]),
                                   "tick": 0, "deadlines": (None, None), "journal": ()}
    events = [(row["tick"], order) for row in rows for order in row["events"]]
    return frozen({**{key: state[key] for key in ("stock", "orders", "tick", "deadlines", "journal")},
                   "history": [(i, *event) for i, event in enumerate(events, 1)]})


def process(path, operation, payload=None, expected=0):
    """Run one genuinely separate SQLite worker and inspect its exit and acknowledgement."""
    input_ = b"" if payload is None else json.dumps(payload).encode()
    result = subprocess.run([sys.executable, "-B", WORKER, path, operation], input=input_, capture_output=True, timeout=15)
    assert result.returncode == expected and not result.stderr, (operation, result.returncode, result.stderr.decode())
    return json.loads(result.stdout) if result.stdout else None


def archived_histories():
    """Select explicit public expiry, rejected command, conflict, and input-horizon histories."""
    generated = T11 / "generated"
    inputs = json.loads(gzip.decompress((generated / "traces.json.gz").read_bytes()))
    raw = gzip.decompress((generated / "reference.ndjson.gz").read_bytes())
    receipt = json.loads((T11 / "evidence.json").read_text())
    assert digest(raw) == receipt["outcomes"]["reference"]["sha256"]
    observed = [json.loads(line) for line in raw.splitlines()]
    frozen_traces = [[(tick, key, tuple(command) if command is not None else None) for tick, key, command in trace] for trace in inputs]
    conflict = next(i for i, rows in enumerate(observed) if any(row["events"] and row["reply"] == [8, 0] for row in rows))
    horizon = next(i for i, rows in enumerate(observed) if any(1005 in row["deadlines"] for row in rows))
    chosen = {"single_retry": len(inputs) - 2, "equal_deadline": len(inputs) - 1,
              "expiry_before_conflict": conflict, "outside_horizon_deadline": horizon}
    return {label: (frozen_traces[index], observed[index]) for label, index in chosen.items()}


def inspect(path):
    """Reopen the database from a fresh process for every recovered observation."""
    return process(path, "read")


def recover(path, trace, facts, index, point):
    """Compare each stop with its committed prefix and replay through the restored state."""
    before = snapshot(facts[:index])
    target = facts[index]
    after = snapshot(facts[:index + 1])
    process(path, "init", before)
    alive = process(path, point, target, expected=EXIT.get(point, 0))
    prefix = index + int(point in COMMITTED)
    intended = after if point in COMMITTED else before
    observed = inspect(path)
    assert observed == intended and inspect(path) == intended, (point, index, observed, intended)
    emitted = after["history"][len(before["history"]):]
    assert alive == ({"reply": target["reply"], "events": emitted} if point in ACKNOWLEDGED else None)

    retry_trace = [*trace[:prefix], trace[index]]
    retry_expected = MODULE["oracle"](retry_trace)
    final = snapshot(retry_expected)
    outgoing = process(path, "retry", {"event": frozen(trace[index]), "desired": frozen(retry_expected[-1])})
    assert outgoing == {"reply": frozen(retry_expected[-1]["reply"]),
                        "events": final["history"][len(observed["history"]):]}
    assert inspect(path) == final and inspect(path) == final
    return {"position": point, "original_index": index, "exit": EXIT.get(point, 0), "committed_prefix": prefix,
            "recovered": observed, "acknowledged": alive, "retry": outgoing, "recovered_after_retry": final}


def negative(path, mode, facts):
    """Demonstrate observable divergence for early acknowledgement and split storage commits."""
    empty = snapshot([])
    process(path, "init", empty)
    ack = process(path, mode, facts[0], expected=EXIT[mode])
    recovered = inspect(path)
    after = snapshot(facts[:1])
    if mode == "ack_early":
        assert ack and recovered == empty and recovered != after
    else:
        assert ack is None and recovered == (empty | {"journal": after["journal"]})
        assert recovered != empty and recovered != after
    assert inspect(path) == recovered
    return {"mode": mode, "observed_acknowledgement": ack, "recovered": recovered,
            "before": empty, "fully_committed": after}


def main():
    """Run every supplied stop position against every prefix of the selected public observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    if args.generated:
        args.generated.mkdir()
    histories = archived_histories()
    report = {}
    with TemporaryDirectory(prefix="llmlang-t12-") as directory:
        root = Path(directory)
        for label, (trace, facts) in histories.items():
            assert frozen(MODULE["oracle"](trace)) == facts
            report[label] = [recover(root / f"{label}-{index}-{point}.sqlite", trace, facts, index, point)
                             for index in range(len(trace)) for point in POSITIONS]
        facts = histories["single_retry"][1]
        negatives = [negative(root / f"{mode}.sqlite", mode, facts) for mode in ("ack_early", "split_journal")]
    observed_counts = Counter(row["position"] for rows in report.values() for row in rows)
    assert observed_counts == {point: 21 for point in POSITIONS}
    data = (json.dumps(report, sort_keys=True, separators=(",", ":")) + "\n").encode()
    if args.generated:
        (args.generated / "recovery.json.gz").write_bytes(gzip.compress(data, mtime=0))
    with sqlite3.connect(":memory:") as sqlite:
        source_id, = sqlite.execute("SELECT sqlite_source_id()").fetchone()
    print(json.dumps({"python": platform.python_version(), "sqlite": sqlite3.sqlite_version, "sqlite_source_id": source_id,
                      "histories": {label: trace for label, (trace, _) in histories.items()}, "positions": observed_counts,
                      "observations_sha256": digest(data), "negative_controls": negatives,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), WORKER, T11 / "run.py", T11 / "evidence.json", T11 / "generated/traces.json.gz",
                          T11 / "generated/reference.ndjson.gz", ROOT / "agent-test-tasks/examples/T12-crash-recovery.md")},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
