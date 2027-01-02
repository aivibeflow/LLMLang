#!/usr/bin/env python3
"""Audit eight publication snapshots and optionally rerun their executable slices."""

import argparse
from datetime import datetime, timezone
import hashlib
from importlib import metadata
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import uuid

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
LEDGER = "research/quality-audit/2026-11-23-publication-provenance.json"
RT04 = "research/PROTOTYPES/RT-04-01"
GRAPH = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"

# Selection follows the repository's historic CI matrix. Scenario 133 adds
# the generator and native differential run from its publication snapshot.
COMMANDS = {
    "scenario-98": (RT04, ["-m", "unittest", "-v",
        "test_rt03_path_model.RT03IndependentPathModelTests."
        "test_exhaustive_ast_condition_valuations_cover_every_structural_path"]),
    "scenario-103": (RT04, ["-m", "unittest", "-v", "test_rt03_bounded_solver_worker"]),
    "scenario-118": (RT04, ["-m", "unittest", "-v", "test_rt04_atomic_execution"]),
    "scenario-133": (RT04, ["rt04_rust_owned_probe.py"]),
    "rt-11": (GRAPH, ["-m", "src.binding_build_benchmark", "--cc", "/usr/bin/cc"]),
    "scenario-29": (GRAPH, ["-m", "unittest", "-v", "tests.test_logos_runner"]),
}


def git(*arguments):
    return subprocess.check_output(["git", *arguments])


def identity(revision, path):
    raw = git("show", f"{revision}:{path}")
    hashed = hashlib.sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest()
    oid = git("rev-parse", f"{revision}:{path}").decode().strip()
    assert hashed == oid
    return oid


def audit(record):
    introduction = record["introduction"]
    assert git("rev-parse", f"{introduction}^{{tree}}").decode().strip() == record["intro_tree"]
    assert identity(introduction, record["report"]) == record["intro_report_blob"]
    for source in record["sources"]:
        assert identity(record["snapshot"], source["path"]) == source["blob"]
    return {
        "id": record["id"],
        "published_report": record["report"],
        "publication_commit": introduction,
        "publication_tree": record["intro_tree"],
        "publication_blob": record["intro_report_blob"],
        "selected_source_commit": record["snapshot"],
        "verified_sources": record["sources"],
        "original_execution_snapshot_verified": record["original_execution_snapshot_verified"],
    }


def replay(record, parent, rustc):
    case = record["id"]
    if case not in COMMANDS:
        return {"id": case, "disposition": "source-only review"}
    cwd, arguments = COMMANDS[case]
    if case == "scenario-133":
        if not rustc:
            return {"id": case, "disposition": "missing rustc 1.85.1"}
        arguments = [*arguments, "--rustc", rustc]
    root = parent / case
    root.mkdir()
    archive = parent / f"{case}.tar"
    with archive.open("wb") as stream:
        subprocess.run(["git", "archive", record["selected_source_commit"]],
                       stdout=stream, check=True)
    subprocess.run(["tar", "-xf", str(archive), "-C", str(root)], check=True)
    observation = subprocess.run([sys.executable, "-B", *arguments], cwd=root / cwd,
                                 text=True, capture_output=True, timeout=300)
    return {
        "id": case,
        "source_commit": record["selected_source_commit"],
        "cwd": cwd,
        "arguments": ["python", "-B", *arguments],
        "returncode": observation.returncode,
        "stdout": observation.stdout,
        "stderr": observation.stderr,
    }


def version_if_installed(package):
    try:
        return metadata.version(package)
    except metadata.PackageNotFoundError:
        return None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--replay", action="store_true")
    parser.add_argument("--rustc")
    parser.add_argument("--case", action="append", choices=COMMANDS)
    args = parser.parse_args()
    manifest = json.loads(git("show", f"{BASELINE}:{LEDGER}"))
    records = [audit(record) for record in manifest["reports"]]
    result = {"baseline": BASELINE, "manifest_blob": identity(BASELINE, LEDGER),
              "publication_checks": records}
    if args.replay:
        rustc = args.rustc or ("rustc" if shutil.which("rustc") else None)
        result.update({
            "run_id": str(uuid.uuid4()),
            "started_utc": datetime.now(timezone.utc).isoformat(),
            "environment": {
                "python": platform.python_version(),
                "platform": platform.platform(),
                "git": git("--version").decode().strip(),
                "cc": subprocess.check_output(["/usr/bin/cc", "--version"], text=True).strip(),
                "rustc": subprocess.check_output([rustc, "-vV"], text=True).strip() if rustc else None,
                "python_hash_seed": os.environ.get("PYTHONHASHSEED"),
                "solver_packages": {name: version_if_installed(name) for name in ("mpmath", "sympy")},
            },
        })
        with TemporaryDirectory(prefix="rt00-historical-") as directory:
            result["replays"] = [replay(record, Path(directory), rustc) for record in records
                                 if not args.case or record["id"] in args.case]
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
