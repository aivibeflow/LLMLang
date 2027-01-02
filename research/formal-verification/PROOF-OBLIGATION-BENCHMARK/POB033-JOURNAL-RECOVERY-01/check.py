"""Verify historical POB-033 rows and check bounded fixture correspondence by observation."""

import argparse
import ast
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
REVISION = PROTOCOL["source_revision"]
BENCHMARK = str(HERE.parent.relative_to(ROOT))
EXPECTED = {
    # After update: persisted relative value, journal present, exit, reply status and relative value.
    # After all explicitly invoked recovery operations: persisted relative value.
    "ordinary_success": (1, False, 0, ("committed", 1), 1),
    "ordinary_failure": (0, False, 2, ("failed", 0), 0),
    "missing_journal_admission": (0, False, 3, ("journal-unavailable", 0), 0),
    "ignore_undo_control": (1, False, 2, ("failed", 1), 1),
    "return_only_control": (1, True, 2, ("failed", 0), 0),
    "before_prepare": (0, False, 70, None, 0),
    "after_prepare": (0, True, 71, None, 0),
    "after_tentative": (1, True, 72, None, 0),
    "after_commit": (1, False, 73, None, 1),
    "after_recovery_write": (1, True, 72, None, 0),
}


def pinned(name):
    """Read exact archived benchmark inputs without relying on current checkout contents."""
    return subprocess.check_output(["git", "-C", str(ROOT), "show", f"{REVISION}:{BENCHMARK}/{name}"])


def historical():
    """Read the archived rollback function and compare against a separately defined truth table."""
    case_bytes = pinned("cases/POB-033.json")
    source = pinned("composed_oracles.py")
    case = json.loads(case_bytes)
    assert case["id"] == PROTOCOL["case_id"]
    assert case["obligations"][1]["dependencies"] == ["O1"]
    oracle, = [node for node in ast.parse(source).body if isinstance(node, ast.FunctionDef) and node.name == "rollback"]
    namespace = {"product": product}
    exec(compile(ast.Module(body=[oracle], type_ignores=[]), "pinned-composed-oracles.py", "exec"), namespace)
    scope = PROTOCOL["historical_inputs"]
    names = [row["id"] for row in case["variants"]]
    assert names == scope["variants"]
    rows = {}
    for variant in names:
        actual = list(namespace["rollback"](variant))
        predicted = [
            ([journal, prior, failed], journal, journal, not failed or (journal and variant != "mutation"))
            for journal, prior, failed in product(scope["journal_available"], scope["old_values"],
                                                   scope["fail_before_commit"])
        ]
        assert actual == predicted
        admitted = [row for row in actual if row[1]]
        contradicted = [row[0] for row in admitted if not (row[2] and row[3])]
        inferred = "disproven" if contradicted else "bounded_pass"
        assert next(row["expected"] for row in case["variants"] if row["id"] == variant) == inferred
        rows[variant] = {"actual": actual, "admitted": len(admitted),
                         "outside_assumption": len(actual) - len(admitted),
                         "admitted_disagreements": contradicted, "classification": inferred}
    return {"case_sha256": sha256(case_bytes).hexdigest(), "oracle_sha256": sha256(source).hexdigest(),
            "all_variant_inputs": sum(len(entry["actual"]) for entry in rows.values()),
            "all_admitted_inputs": sum(entry["admitted"] for entry in rows.values()), "variants": rows}


def launch(root, command, operand):
    """Run only the controlled worker process in one disposable directory."""
    process = subprocess.run([sys.executable, "-B", str(HERE / "journal.py"), command, str(root), str(operand)],
                             timeout=5, capture_output=True)
    assert not process.stderr, (command, operand, process.stderr)
    return {"code": process.returncode, "reply": json.loads(process.stdout) if process.stdout else None}


def read_state(root):
    """Independently read current file bytes, exact undo contents and persisted inventory."""
    files = {entry.name: entry.read_bytes() for entry in root.iterdir()}
    assert files.keys() in ({"state.json"}, {"state.json", "undo.json"}), files
    return {"state": json.loads(files["state.json"]), "undo": json.loads(files.get("undo.json", b"null")),
            "file_sha256": {name: sha256(data).hexdigest() for name, data in sorted(files.items())}}


def expect(observed, value, undo=None):
    """Compare durable fixture content against an independently prescribed state."""
    record = {"value": value}
    assert observed["state"] == record and observed["undo"] == undo

    def digest(obj):
        return sha256((json.dumps(obj, sort_keys=True, separators=(",", ":")) + "\n").encode()).hexdigest()

    hashes = {"state.json": digest(record)}
    if undo is not None:
        hashes["undo.json"] = digest(undo)
    assert observed["file_sha256"] == hashes


def observed_processes(scratch):
    """Run every value/scenario and validate the process boundaries and fresh recovery bytes."""
    scope = PROTOCOL["local_fixture"]
    scenarios = scope["normal_and_negative_paths"] + scope["exit_cuts"]
    assert set(EXPECTED) == set(scenarios)
    counts = Counter()
    observations = []
    for old, name in product(scope["values"], scenarios):
        with TemporaryDirectory(prefix="journal-history-", dir=scratch) as directory:
            root = Path(directory)
            assert launch(root, "init", old) == {"code": 0, "reply": None}
            initial = read_state(root)
            expect(initial, old)
            requested = "after_tentative" if name == "after_recovery_write" else name
            worker = launch(root, "update", requested)
            diff, remains, status, reply, recovered_offset = EXPECTED[name]
            expected_reply = {"status": reply[0], "returned_value": old + reply[1]} if reply else None
            assert worker == {"code": status, "reply": expected_reply}, (old, name, worker)
            counts["abrupt_worker_exits"] += 70 <= status <= 73
            retained_undo = {"prior": old, "tentative": old + 1}
            after_update = read_state(root)
            expect(after_update, old + diff, retained_undo if remains else None)
            if name == "after_recovery_write":
                stopped = launch(root, "recover", "after_recovery_write")
                assert stopped == {"code": 74, "reply": None}
                after_stopped_recovery = read_state(root)
                expect(after_stopped_recovery, old, retained_undo)
                counts["abrupt_recovery_exits"] += 1
            else:
                after_stopped_recovery = None
            results = []
            for _ in range(2):
                result = launch(root, "recover", "none")
                assert result == {"code": 0, "reply": {"status": "recovered", "returned_value": old + recovered_offset}}
                view = read_state(root)
                expect(view, old + recovered_offset)
                results.append({"process": result, "files": view})
                counts["completed_fresh_recoveries"] += 1
            assert results[0] == results[1]
            counts["ignored_undo_stays_changed"] += name == "ignore_undo_control" and recovered_offset == 1
            counts["returned_old_with_tentative_state"] += (
                name == "return_only_control" and expected_reply["returned_value"] == old and diff == 1
            )
            observations.append({"old": old, "scenario": name, "initial_files": initial, "update": worker,
                                 "after_update": after_update, "after_stopped_recovery": after_stopped_recovery,
                                 "recoveries": results})
    return {"observation_count": len(observations), "counts": dict(counts), "observations": observations}


def main():
    """Generate one deterministic receipt for both historical and local process evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", default="/tmp", type=Path)
    options = parser.parse_args()
    assert platform.python_version() == "3.12.14" and sys.platform == "linux"
    print(json.dumps({
        "source_revision": REVISION, "historical": historical(), "local": observed_processes(options.scratch),
        "python": platform.python_version(), "kernel_release": platform.release(),
        "filesystem": subprocess.check_output(["stat", "-f", "-c", "%T", str(options.scratch)], text=True).strip(),
        "journal_worker_sha256": sha256((HERE / "journal.py").read_bytes()).hexdigest(),
        "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
        "observed_maintained_proof_routing_cases": 0,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
