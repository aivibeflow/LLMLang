"""Compare cold and primed native builds after editing a shipped syscall example."""

import argparse
import json
import os
from pathlib import Path
import platform
from random import Random
import shutil
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "NATIVE-BUILD-REPLAY-01"))
from run import DRAFT, apply_request, digest, local, scope, server, shutdown_suite_daemons, stage
from mcp_e2e import read_object

EXAMPLE = DRAFT / "examples/0009-syscall-hello-world"
PROVIDER = DRAFT / "packages/syscalls"
BUILTIN = DRAFT / "packages/builtin"
BASELINE = "75dbc5799c6b82d2e81448c49f9605ce4f098fde"
SEED = 413
CASES = ("greeting", "unused-dependency-member")


def edit(client, work, case):
    """Create a normal versioned revision with an exact prior binding or dependency pin."""
    args = [{"op": "set_version", "version": "2", "expected_version": work["version"]}]
    depot = None
    if case == "greeting":
        main, = json.loads((EXAMPLE / "functions.json").read_text())
        binding, = json.loads((EXAMPLE / "bindings.json").read_text())
        body = main["canonicalBody"].replace("Hello, world!", "Hello, LLMLang!")
        assert body != main["canonicalBody"]
        uri = f"llmlang://workspace/{work['workspace_id']}/object/functions/{main['implHash']}"
        args.extend((
            {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
             "canonical_body": body, "provided_contract": main["providedContractHash"]},
            {"op": "bind", "interface": binding["interfaceHash"], "implementation": local("main"),
             "expected_implementation": main["implHash"]},
            {"op": "remove_object", "table": "functions", "identity": main["implHash"],
             "expected_hash": read_object(client, uri)["content_hash"]},
        ))
    else:
        dependency = client.call("import_package", {"path": str(PROVIDER)})
        opened = client.call("open_workspace", {"snapshot_id": dependency["snapshot_id"]})
        changed = client.call("apply_change_set", apply_request(opened["workspace_id"], opened["revision"], case, [
            {"op": "put_constant", "id": "unused", "name": "syscalls.RESEARCH_UNUSED", "type": "I64", "value": "12"},
            {"op": "set_version", "version": "40", "expected_version": opened["version"]},
        ]))
        revision = client.call("commit_workspace", scope(changed))
        depot = {key: revision[key] for key in ("version", "snapshot_id")}
        depot["constant"] = changed["identities"]["unused"]
        pin = {"op": "pin_dependency", "name": "syscalls", "version": revision["version"], "expected_version": "39"}
        invalid = pin | {"expected_version": "38"}
        refused = client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], "stale", [invalid]),
                              succeeds=False)
        assert refused["code"] == "Conflict", refused
        depot["stale_pin"] = refused["code"]
        args.append(pin)
    changed = client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], case, args))
    return changed, depot


def observe(artifact, greeting):
    """Check the exact emitted bytes and the failure branch against Linux /dev/full."""
    success = subprocess.run([artifact], capture_output=True, timeout=10)
    assert (success.returncode, success.stdout, success.stderr) == (0, greeting, b""), success
    with open("/dev/full", "wb") as full:
        failure = subprocess.run([artifact], stdout=full, stderr=subprocess.PIPE, timeout=10)
    assert (failure.returncode, failure.stderr) == (1, b""), failure
    return {"stdout": success.stdout.decode(), "exit": success.returncode, "full_exit": failure.returncode}


def build_args(snapshot):
    """Pin the native target and optimization policy."""
    return {"snapshot_id": snapshot, "target": "linux-x86_64", "optimize": False}


def arm(binary, root, case, primed):
    """Start a fresh catalog and time only verify, commit and native build of the edit."""
    journal = root.with_suffix(".jsonl")
    journal.touch()
    with patch.dict(os.environ, {"LLMLANG_TIMING_JOURNAL": str(journal)}):
        with server(binary, root) as client:
            for input_path in (BUILTIN, PROVIDER, EXAMPLE):
                base = client.call("import_package", {"path": str(input_path)})
            workspace = client.call("open_workspace", {"snapshot_id": base["snapshot_id"]})
            if primed:
                original = client.call("verify_workspace", scope(workspace))
                assert original["report"]["ok"]
                original = client.call("build_package", build_args(base["snapshot_id"]))
                observe(original["artifact"], b"Hello, world!\n")
            edit_start = perf_counter_ns()
            changed, depot = edit(client, workspace, case)
            edit_ns = perf_counter_ns() - edit_start
            verified, verification = stage(client.call, journal, "verify_workspace", scope(changed))
            report = verified["report"]
            assert report["ok"] and report["report"]["status"] == "ASSUMPTIONS_RECORDED", report
            published, publication = stage(client.call, journal, "commit_workspace", scope(changed))
            output, native = stage(client.call, journal, "build_package", build_args(published["snapshot_id"]))
            expected = b"Hello, LLMLang!\n" if case == "greeting" else b"Hello, world!\n"
            observations = observe(output["artifact"], expected)
            package = Path(published["package_path"])
            manifest = json.loads((package / "manifest.json").read_text())
            assert manifest["dependencies"]["syscalls"] == ("39" if case == "greeting" else "40"), manifest
            tables = {name: digest(package / name) for name in ("functions.json", "bindings.json", "manifest.json")}
    return {"edit_ns": edit_ns, "verify": verification, "commit": publication, "native": native,
            "verification_status": report["report"]["status"], "snapshot": published["snapshot_id"],
            "dependency": depot, "registered_dependencies": manifest["dependencies"], "inputs": tables,
            "artifact_sha256": digest(output["artifact"]), "observations": observations}


def main():
    """Measure paired histories and retain exact observations plus normalized summaries."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    parser.add_argument("--repetitions", type=int, default=5)
    options = parser.parse_args()
    rng = Random(SEED)
    rows = []
    raw = Path(shutil.which(os.environ.get("RUSTC", "rustc"))).resolve()
    wrapper = HERE.parent / "NATIVE-BUILD-REPLAY-01/rustc_remap.py"
    environment = {"RUSTC": str(wrapper), "LLMLANG_RESEARCH_REAL_RUSTC": str(raw)}
    with patch.dict(os.environ, environment), TemporaryDirectory(prefix="llmlang-shipped-native-") as directory:
        for trial in range(options.repetitions):
            cases = list(CASES)
            rng.shuffle(cases)
            for case in cases:
                routes = ["fresh", "primed"]
                rng.shuffle(routes)
                cells = {}
                for route in routes:
                    try:
                        root = Path(directory) / f"{trial}-{case}-{route}"
                        cells[route] = arm(options.server, root, case, route == "primed")
                    finally:
                        shutdown_suite_daemons()
                for field in ("verification_status", "registered_dependencies", "inputs", "observations"):
                    assert cells["fresh"][field] == cells["primed"][field], (case, field)
                rows.append({"trial": trial, "case": case, "routes": routes, "cells": cells})
                print(f"trial {trial + 1}: {case}", file=sys.stderr, flush=True)
    summary = {}
    for case in CASES:
        pairs = [row["cells"] for row in rows if row["case"] == case]
        summary[case] = {
            operation: median(pair["fresh"][operation]["ns"] / pair["primed"][operation]["ns"] for pair in pairs)
            for operation in ("verify", "commit", "native")
        }
    print(json.dumps({"baseline": BASELINE, "seed": SEED, "server_sha256": digest(options.server),
        "rustc_sha256": digest(raw), "wrapper_sha256": digest(wrapper), "run_sha256": digest(__file__),
        "python": platform.python_version(), "kernel": platform.release(), "affinity": sorted(os.sched_getaffinity(0)),
        "source_files": {str(p.relative_to(DRAFT.parent)): digest(p)
                         for package in (BUILTIN, PROVIDER, EXAMPLE) for p in sorted(package.glob("*.json"))},
        "pairs": rows, "median_fresh_over_primed": summary}, indent=2))


if __name__ == "__main__":
    main()
