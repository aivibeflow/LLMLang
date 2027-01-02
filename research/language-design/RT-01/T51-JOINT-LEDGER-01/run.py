"""Replay one exact T51 finite ledger relation in Lean, TLC, Toolchain and SQLite."""

import argparse
from collections import Counter
from dataclasses import asdict
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import shutil
import sqlite3
import subprocess
from tempfile import TemporaryDirectory

from ledger import concrete, make, reader_visibility, reset
from model import CLIENTS, MOVES, decision, dot_graph, dot_state, enumerate_graph, safe, transition
from native import build, shutdown_suite_daemons, unpack

HERE = Path(__file__).resolve().parent
OUTCOMES = {"Posted": 0, "Insufficient": 1, "Full": 2}
CONFIGS = {
    "safety": "No error has been found",
    "progress": "No error has been found",
    "no-fairness": "Temporal properties were violated",
    "stale": "Invariant Safety is violated",
}


def digest(path):
    """Hash one immutable input file."""
    return sha256(path.read_bytes()).hexdigest()


def witness(text):
    """Read full TLC states for a liveness or safety counterexample."""
    places = re.split(r"^State (\d+): ([^\n]*)\n", text, flags=re.MULTILINE)
    rows = []
    for index in range(1, len(places), 3):
        _, label, block = places[index:index + 3]
        if label == "Stuttering":
            rows.append((label, None))
        else:
            data = "\n".join(line for line in block.splitlines() if line.startswith("/\\ "))
            rows.append((label, dot_state(data)))
    return rows


def verify_tlc(jar, root, name, expected):
    """Run a pinned configuration and split stable observations from process output."""
    work = root / name
    work.mkdir()
    for file in (HERE / "Ledger.tla", HERE / f"{name}.cfg"):
        shutil.copyfile(file, work / file.name)
    dump = ["-dump", "dot,actionlabels", "graph.dot"] if name == "safety" else []
    command = ["java", "-Xmx1500m", "-cp", str(jar), "tlc2.TLC", "-workers", "1", "-seed", "51",
               "-fp", "0", *dump, "-config", f"{name}.cfg", "-metadir", "model", "Ledger"]
    run = subprocess.run(command, cwd=work, capture_output=True, text=True, timeout=90, check=False)
    assert expected in run.stdout and (run.returncode == 0) == (name in ("safety", "progress")), run.stdout
    counts = re.findall(r"(\d+) states generated, (\d+) distinct states found, (\d+) states left on queue", run.stdout)
    assert counts, run.stdout
    return {"disposition": expected, "states": list(map(int, counts[-1])),
            "witness": witness(run.stdout) if name in ("no-fairness", "stale") else []}


def check_lean(lean, native):
    """Compare each exact native decision with Lean and a distinct executable oracle."""
    output = subprocess.check_output([str(lean), "-DwarningAsError=true", "--run", str(HERE / "Decision.lean")],
                                    text=True, timeout=30).splitlines()
    axioms, values = output[:5], output[5:]
    assert all("sorryAx" not in row and row.startswith("'T51.") for row in axioms), axioms
    numbers = [tuple(map(int, row.split(","))) for row in values]
    expected = list(product(range(6), range(6), MOVES))
    assert [row[:3] for row in numbers] == expected
    for a, b, delta, answer in numbers:
        label, first, second = decision(a, b, delta)
        assert 36 * OUTCOMES[label] + 6 * first + second == answer == native(a, b, delta), (a, b, delta, answer)
    return {"axioms": axioms, "decision_rows": numbers}


def action_actor(before, after):
    """Resolve the unique client with a changed phase from the full state edge."""
    clients = [index for index in range(2) if before.phase[index] != after.phase[index]]
    actor, = clients
    return actor


def compare_edges(graph, native):
    """Replay each exact finite edge through the SQL adapter and native decision."""
    db = make()
    counts = Counter()
    try:
        for before, action, after in graph:
            index = action_actor(before, after)
            reset(db, before)
            result = concrete(db, before, index, native)
            assert result == after, (action, before, result, after)
            family = action if action == "Read" else ("Retry" if after.rev == before.rev else after.ledger[-1][1])
            counts[family] += 1
    finally:
        db.close()
    return dict(sorted(counts.items()))


def check_negative(witnesses, native, work):
    """Replay the modeled stale fault, retry refusal and missing fairness witness."""
    liveness = witnesses["no-fairness"]["witness"]
    assert liveness[-1] == ("Stuttering", None)
    assert liveness[-2][1].phase == ("ready", "done"), liveness
    stale = [state for _, state in witnesses["stale"]["witness"]]
    db = make()
    try:
        for before, after in zip(stale, stale[1:]):
            index = action_actor(before, after)
            _, predicted = transition(before, index, stale=True)
            assert predicted == after
            reset(db, before)
            assert concrete(db, before, index, native, allow_stale=True) == after
        before, faulty = stale[-2:]
        try:
            safe(faulty)
        except AssertionError:
            pass
        else:
            raise AssertionError("the stale control preserved the serial receipt")
        assert sum(faulty.initial) == faulty.a + faulty.b
        reset(db, before)
        index = action_actor(before, faulty)
        corrected = concrete(db, before, index, native)
        assert corrected.rev == before.rev and corrected.ledger == before.ledger
        assert corrected.phase[index] == "pending"
        fresh_publish = next((left, action_actor(left, right)) for left, right in zip(stale, stale[1:])
                             if right.rev == left.rev + 1 and left.rev == 0)
        visibility = reader_visibility(work / "visible.sqlite", *fresh_publish, native)
    finally:
        db.close()
    return {"first_stale_refused": asdict(corrected), "fault_retains_balance_sum": True,
            "stutter_with_X_ready_and_Y_done": True, "wal_reader_visibility": visibility}


def main():
    """Compare all observations and preserve exact source and tool identity."""
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "lean", "tlc"):
        parser.add_argument(arg, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-joint-ledger-") as scratch:
        root = Path(scratch)
        cases = {name: verify_tlc(args.tlc, root, name, outcome) for name, outcome in CONFIGS.items()}
        states, graph, raw = dot_graph(root / "safety/graph.dot")
        independent_states, independent_graph = enumerate_graph()
        assert states == independent_states and graph == independent_graph
        for name in ("safety", "progress"):
            assert cases[name]["states"] == [raw + 2304, len(states), 0]
        try:
            native, subject = build(args.server, root / "toolchain")
            lean = check_lean(args.lean, native)
            replay = compare_edges(graph, native)
            controls = check_negative(cases, native, root)
        finally:
            shutdown_suite_daemons()
    for value in cases.values():
        value["witness"] = [(label, asdict(state) if state is not None else None) for label, state in value["witness"]]
    print(json.dumps({
        "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
        "tools_sha256": {name: digest(path) for name, path in vars(args).items()},
        "sources_sha256": {path.name: digest(path) for path in sorted(HERE.iterdir()) if path.is_file()
                           and path.name != "evidence.json"},
        "tlc_configuration": {"seed": 51, "workers": 1, "fingerprint_polynomial": 0},
        "tlc_results": cases, "exact_comparison": {"states": len(states), "edges": len(graph), "edge_rows": raw},
        "sql_and_native_replay": replay, "negative_controls": controls, "typed_subject": subject, "lean": lean,
    }, indent=2))


if __name__ == "__main__":
    main()
