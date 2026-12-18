"""Verify pinned handoff sources and run selected technical checks."""
from hashlib import sha256
import io
import json
from pathlib import Path
import os
import platform
import re
import sqlite3
import subprocess
import sys
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MANIFEST = "research/quality-audit/2026-11-23-claim-cohort2.json"
BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
IDS = {f"Q285-C2-{suffix}" for suffix in ("01-1", "02-1", "03-2", "04-2", "05-2", "06-1", "09-2", "11-1")}
GRAPH = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
RT04 = "research/PROTOTYPES/RT-04-01"

CONTROLS = """
import json
from schema_evolution_model import Config, DecodeError, decode_v2
from scheduler_fairness_model import Action, State, replay_cycle, weak_fair_cycle, strong_fair_cycle

rows = []
fields = {"absent": b'{"count":1}', "explicit_false": b'{"count":1,"enabled":false}',
          "null": b'{"count":1,"enabled":null}',
          "duplicate": b'{"count":1,"enabled":true,"enabled":false}'}
truth = {"absent": (False, True), "explicit_false": (False, False),
         "null": ("refused", "refused"), "duplicate": (False, False)}
for name, wire in fields.items():
    for default in (False, True):
        value = decode_v2(wire, enabled_default=default)
        got = value.enabled if isinstance(value, Config) else "refused"
        assert got == truth[name][default], (wire, default, got)
        rows.append({"input": wire.decode(), "case": name, "default": default, "result": got})

cycles = {
    "continuous": (True, False, [Action.RUN_A], (False, False)),
    "intermittent": (False, True, [Action.ENABLE_B, Action.RUN_A, Action.DISABLE_B], (True, False)),
    "never-enabled": (False, True, [Action.RUN_A], (True, True)),
}
evidence = {}
for name, (initial, intermittent, steps, outcomes) in cycles.items():
    sequence = replay_cycle(State(initial), tuple(steps), intermittent=intermittent)
    got = (weak_fair_cycle(sequence), strong_fair_cycle(sequence))
    assert got == outcomes and sum(s.b_runs for s in sequence) == 0
    evidence[name] = {"enabled": [s.b_enabled for s in sequence], "weak_fair": got[0], "strong_fair": got[1]}
print(json.dumps({"schema_controls": rows, "fairness_controls": evidence}))
"""


def git(*command):
    return subprocess.check_output(["git", *command], cwd=ROOT, timeout=90)


def identities(cohort):
    sources = {}
    revision = cohort["baseline_commit"]
    for row in cohort["reports"]:
        ids = IDS & {claim["id"] for claim in row["claims"]}
        if not ids:
            continue
        for source in ("report", "reference"):
            path = row[f"{source}_path"]
            expected = row[f"{source}_blob"]
            actual = git("rev-parse", f"{revision}:{path}").decode().strip()
            if expected != actual:
                raise ValueError(f"handoff source differs: {path}")
        for claim in ids:
            sources[claim] = row
    if sources.keys() != IDS:
        raise ValueError("incomplete handoff sample")
    return sources


def checked(command, cwd, archive):
    result = subprocess.run(command, cwd=cwd, env=os.environ | {"LC_ALL": "C", "PYTHONHASHSEED": "1"},
                            capture_output=True, text=True, check=True, timeout=180)
    return {"command": [str(arg).replace(str(archive), "<archive>") for arg in command],
            "cwd": cwd.relative_to(archive).as_posix(), "exit": result.returncode,
            "stdout": result.stdout.replace(str(archive), "<archive>"),
            "stderr": result.stderr.replace(str(archive), "<archive>")}


def main(lean, output):
    cohort = json.loads(git("show", f"{BASE}:{MANIFEST}"))
    sources = identities(cohort)
    revision = cohort["baseline_commit"]
    with tempfile.TemporaryDirectory(prefix="handoff-", dir=output.parent) as path:
        root = Path(path)
        with tarfile.open(fileobj=io.BytesIO(git("archive", revision, GRAPH, RT04))) as archive:
            archive.extractall(root, filter="data")
        proof = sources["Q285-C2-01-1"]["reference_path"]
        version = checked([lean, "--version"], root, root)["stdout"].strip()
        if "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9" not in version:
            raise ValueError("required Lean 4.36.0 commit differs")
        runs = {
            "rewrite": checked([lean, proof], root, root),
            "lifecycle-selected": checked(["python3", "-B", "-m", "unittest", "-v",
                                           "tests.test_identity_lifecycle", "tests.test_semantic_graph"],
                                          root / GRAPH, root),
            "wire-and-fairness-models": checked(["python3", "-B", "-m", "unittest", "-v",
                                                 "test_schema_evolution_model", "test_scheduler_fairness_model"],
                                                root / RT04, root),
            "merge": checked(["python3", "-B", "-m", "unittest", "-v", "tests.test_rt24_merge_tree_gate"],
                             root / GRAPH, root),
        }
        extra = root / RT04 / "review_controls.py"
        extra.write_text(CONTROLS, encoding="utf-8")
        controls = checked(["python3", "-B", extra], root / RT04, root)
        if "sorryAx" in runs["rewrite"]["stdout"] or "warning" in runs["rewrite"]["stderr"]:
            raise ValueError("unexpected assumptions in the Lean replay")
    for run in runs.values():
        match = re.search(r"^Ran (\d+) tests? in ", run["stderr"], re.MULTILINE)
        if match:
            run["tests"] = int(match[1])
    with sqlite3.connect(":memory:") as conn:
        build, = conn.execute("select sqlite_source_id()").fetchone()
    filtered = {id: {key: sources[id][key] for key in ("report_path", "report_blob", "reference_path", "reference_blob")}
                for id in sorted(IDS)}
    result = {"baseline": revision, "handoff_input_at_plan_baseline": BASE, "inputs": filtered,
              "platform": platform.platform(), "python": platform.python_version(),
              "git": git("--version").decode().strip(), "lean": version,
              "lean_sha256": sha256(lean.read_bytes()).hexdigest(), "local_sqlite_source_id": build,
              "environment": {"LC_ALL": "C", "PYTHONHASHSEED": "1"}, "case_timeout_seconds": 180,
              "runs": runs, "controls": json.loads(controls["stdout"])}
    # Commands use tool names in the ledger. The hash and version above bind
    # the locally supplied Lean binary independently from its install path.
    for run in runs.values():
        run["command"] = [("lean" if arg == str(lean) else arg) for arg in run["command"]]
    output.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve())
