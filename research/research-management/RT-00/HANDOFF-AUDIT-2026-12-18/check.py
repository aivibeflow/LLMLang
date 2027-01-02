#!/usr/bin/env python3
"""Validate the eight handoff bindings and rerun selected evidence on the pin."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

MAIN = "9176a0144c43833b77511af6c1c71bdcea6d6797"
AUDIT = "research/quality-audit"
MANIFEST = f"{AUDIT}/2026-11-23-claim-cohort2.json"
HANDOFF = f"{AUDIT}/2026-11-23-independent-review-handoff.md"
PROOF = f"{AUDIT}/2026-11-23-pinned-lean-proof-observations.json"
ORACLES = f"{AUDIT}/2026-11-23-orthogonal-oracle-results.json"
ORACLE_CODE = ".github/scripts/test_research_orthogonal_oracles.py"
RT04 = "research/PROTOTYPES/RT-04-01"
GRAPH = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
CASES = {
    "identity_focused": (GRAPH, ["-m", "unittest", "-v",
                                 "tests.test_identity_lifecycle", "tests.test_semantic_graph"]),
    "conjunction_benchmark": (RT04, ["benchmark_rt03_predicate_paths.py"]),
    "json": (RT04, ["-m", "unittest", "-v", "test_schema_evolution_model"]),
    "fairness": (RT04, ["-m", "unittest", "-v", "test_scheduler_fairness_model"]),
    "merge": (GRAPH, ["-m", "unittest", "-v", "tests.test_rt24_merge_tree_gate"]),
    "orthogonal_oracles": (".", ["oracle.py"]),
}


def read(revision, path):
    return subprocess.check_output(["git", "show", f"{revision}:{path}"])


def oid(data):
    return hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest()


def bindings(manifest):
    revision = manifest["baseline_commit"]
    handoff = read(MAIN, HANDOFF)
    identifiers = re.findall(rb"(?m)^\| `(Q285-C2-\d+-\d+)` \|.*\*\*Pending\*\*", handoff)
    assert len(set(identifiers)) == len(identifiers) == 8
    assert b"**completed records:** `0/8`" in handoff
    by_id = {item["id"]: (report, item) for report in manifest["reports"] for item in report["claims"]}
    records = []
    for ident in identifiers:
        report, claim = by_id[ident.decode()]
        body = read(revision, report["report_path"])
        source = read(revision, report["reference_path"])
        assert oid(body) == report["report_blob"] and oid(source) == report["reference_blob"]
        lines = body.decode().splitlines()
        record = {field: report[field] for field in ("report_path", "report_blob",
                  "reference_path", "reference_blob")}
        records.append({
            "id": claim["id"], **record,
            "claim_excerpt": "\n".join(lines[claim["report_line_start"] - 1:claim["report_line_end"]]),
            "boundary_excerpt": "\n".join(lines[claim["boundary_line_start"] - 1:claim["boundary_line_end"]]),
        })
    proof = json.loads(read(MAIN, PROOF))
    src = read(revision, proof["source_path"])
    assert proof["source_git_commit"] == revision
    assert oid(src) == proof["source_git_blob"]
    assert hashlib.sha256(src).hexdigest() == proof["source_sha256"]
    assert "sorry" not in src.decode() and "theorem rewrite_preserves (input : Int) (expr : Expr s)" in src.decode()
    past = read(revision, "docs/adr/014-git-semantic-merge.md").decode()
    present = read(MAIN, "draft/adr/014-git-semantic-merge.md").decode()
    assert "**Status:** Proposed" in past and "**Status:** Accepted" in present
    oracles = json.loads(read(MAIN, ORACLES))
    assert oracles["baseline_commit"] == revision
    for path, expected in oracles["archived_source_blobs"].items():
        assert oid(read(revision, path)) == expected
    assert oid(read(MAIN, ORACLE_CODE)) == oracles["oracle_source_blob"]
    sqlite_case = next(row for row in records if row["id"] == "Q285-C2-09-2")
    source_id, = re.findall(r"2026-05-05 10:34:17 [a-f0-9]{64}", sqlite_case["claim_excerpt"])
    runner = read(revision, f"{RT04}/run_native_probes.py").decode()
    assert source_id in runner and "future reproduction baseline" in sqlite_case["claim_excerpt"]
    assert "source_id == EXPECTED_DURABLE_PYTHON_SQLITE_SOURCE_ID" in runner
    assert "version == HISTORICAL_PYTHON_SQLITE_VERSION" in runner
    return {"baseline": revision, "handoff_blob": oid(handoff), "claims": records,
            "prospective_sqlite_source_id": source_id,
            "historical_lean": {"source_blob": proof["source_git_blob"],
                                "printed_axioms": proof["printed_axioms"], "receipt": proof["run_url"]},
            "adr014": {"archived": "proposed", "at_main_pin": "accepted"},
            "oracle_blob": oracles["oracle_source_blob"]}


def replay(revision):
    with TemporaryDirectory(prefix="rt00-handoff-") as directory:
        root = Path(directory)
        archive = root / "input.tar"
        with archive.open("wb") as stream:
            subprocess.run(["git", "archive", revision], stdout=stream, check=True)
        subprocess.run(["tar", "-xf", str(archive), "-C", str(root)], check=True)
        (root / "oracle.py").write_bytes(read(MAIN, ORACLE_CODE))
        environment = {**os.environ, "PYTHONHASHSEED": "1",
                       "LLMLANG_ORACLE_MODEL_DIR": str(root / RT04)}
        results = {}
        for case, (path, arguments) in CASES.items():
            run = subprocess.run([sys.executable, "-B", *arguments], cwd=root / path,
                                 capture_output=True, text=True, env=environment, timeout=150)
            results[case] = {"cwd": path, "args": arguments, "status": run.returncode,
                             "stdout": run.stdout, "stderr": run.stderr}
        return {"baseline": revision, "python": platform.python_version(),
                "platform": platform.platform(),
                "git": subprocess.check_output(["git", "--version"], text=True).strip(),
                "cases": results}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--replay", action="store_true")
    args = parser.parse_args()
    manifest = json.loads(read(MAIN, MANIFEST))
    result = replay(manifest["baseline_commit"]) if args.replay else bindings(manifest)
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
