#!/usr/bin/env python3
"""Measure fresh and previously used LLMLang server routes on exact inputs."""

import argparse
import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
from random import Random
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "draft" / "build" / "server" / "tests"))
from mcp_e2e import DRAFT, apply_request, local, scope, server, shutdown_suite_daemons, stop_suite_daemon

SOURCE = "1e8a41d298b7e4a1d50a118007d559d8570b8b7e"
SEED = 2189
EXAMPLE = "0009-syscall-hello-world"
SCENARIOS = {
    "hello": ("cold", "warm"),
    "scalar-2": ("cold", "warm", "body", "contract"),
    "scalar-12": ("cold", "warm", "body", "contract"),
}


def digest(path):
    return sha256(Path(path).read_bytes()).hexdigest()


def stage(call, journal, operation, args):
    before = journal.stat().st_size
    start = perf_counter_ns()
    result = call(operation, args)
    elapsed = perf_counter_ns() - start
    with journal.open("r") as source:
        source.seek(before)
        traces = [{key: row[key] for key in ("category", "step", "elapsed_ns", "status")}
                  for row in map(json.loads, source)]
    assert all(row["status"] == "passed" for row in traces), traces
    return result, {"ns": elapsed, "server": traces, "counters": result.get("cache_stats")}


def hello_workspace(client):
    """Create the source view from the checked-in, versioned package inputs."""
    for path in (DRAFT / "packages" / "builtin", DRAFT / "packages" / "syscalls",
                 DRAFT / "examples" / EXAMPLE):
        imported = client.call("import_package", {"path": str(path)})
    opened = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    return opened, imported["snapshot_id"]


def scalar_workspace(client, count, scenario):
    """Author exported, bounded scalar functions and one changed input variant."""
    w = client.call("create_package", {"name": "researchscalar", "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for i in range(count):
        name = f"f{i}"
        body = f"{{ return value + {i + 1}; }}" if scenario != "body" or i else "{ return 1 + value; }"
        public_bound = 9 if scenario == "contract" else 10
        contract = [{"kind": "requires", "predicate": "0 <= value <= 10"},
                    {"kind": "ensures", "predicate": "value + 1 <= result <= value + 12"}]
        operations.extend((
            {"op": "put_contract", "id": f"{name}_body", "rules": contract},
            {"op": "put_contract", "id": f"{name}_public", "rules": [
                {"kind": "requires", "predicate": f"0 <= value <= {public_bound}"},
                contract[1],
            ]},
            {"op": "put_function", "id": name, "signature": "(value: I64) -> I64",
             "canonical_body": body, "provided_contract": local(f"{name}_body")},
            {"op": "put_interface", "id": f"{name}_api", "name": f"researchscalar.{name}",
             "public_contract": local(f"{name}_public")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
            {"op": "put_export", "interface": local(f"{name}_api"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_{name}"}},
        ))
    edited = client.call("apply_change_set", apply_request(w["workspace_id"], 0, scenario, operations))
    return edited, None


def observe(artifact, count, scenario):
    """Exercise the shipped executable or the separate C-callable library."""
    if count == 0:
        process = subprocess.run([artifact], capture_output=True, timeout=10)
        assert (process.returncode, process.stdout, process.stderr) == (0, b"Hello, world!\n", b"")
        return [process.returncode, process.stdout.decode(), process.stderr.decode()]
    library = ctypes.CDLL(artifact)
    results = []
    for i in range(count):
        function = getattr(library, f"llmlang_c_f{i}")
        function.argtypes = (ctypes.c_int64,)
        function.restype = ctypes.c_int64
        bound = 9 if scenario == "contract" else 10
        values = [function(value) for value in range(bound + 1)]
        assert values == list(range(i + 1, i + bound + 2)), (i, scenario, values)
        results.append(values)
    return results


def pipeline(client, journal, count, scenario):
    """Measure verification, publication if needed, and native build separately."""
    setup = perf_counter_ns()
    workspace, snapshot = (scalar_workspace(client, count, scenario) if count
                           else hello_workspace(client))
    elapsed_setup = perf_counter_ns() - setup
    result, verification = stage(client.call, journal, "verify_workspace", scope(workspace))
    assert result["report"]["ok"], result
    summary = result["report"]["report"]
    publication = None
    tables = {}
    if snapshot is None:
        committed, publication = stage(client.call, journal, "commit_workspace", scope(workspace))
        snapshot = committed["snapshot_id"]
        export_path = Path(committed["package_path"])
        tables = {path.name: digest(path) for path in sorted(export_path.glob("*.json"))}
        assert "functions.json" in tables, tables
    request = {"snapshot_id": snapshot, "target": "linux-x86_64", "optimize": False}
    if count:
        request["artifact_kind"] = "c_shared"
    built, build = stage(client.call, journal, "build_package", request)
    executable = Path(built["artifact"])
    outcomes = observe(str(executable), count, scenario)
    return {"setup_ns": elapsed_setup, "verify": verification, "publish": publication, "build": build,
            "snapshot": snapshot, "table_digests": tables, "bytes": executable.stat().st_size, "artifact_sha256": digest(executable),
            "verification": summary["status"], "exports": built["exports"], "observations": outcomes}


def trial(binary, root, count, scenario, route):
    """Use an isolated daemon and optionally populate its prior-revision caches."""
    root.mkdir()
    journal = root / "timings.jsonl"
    journal.touch()
    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(journal)):
        try:
            with server(binary, root / "state") as client:
                if route == "history" and scenario != "cold":
                    # Retain cache state while starting the measured operation
                    # in a fresh workspace. Shared proof keys can still match.
                    if count:
                        primed = scalar_workspace(client, count, "cold")
                        assert client.call("verify_workspace", scope(primed[0]))["report"]["ok"]
                    else:
                        pipeline(client, journal, count, "cold")
                return pipeline(client, journal, count, scenario)
        finally:
            stop_suite_daemon(root / "state")


def identify(command, argument):
    """Record both the executable digest and its reported version."""
    path = Path(shutil.which(os.environ.get(command, command.lower()))).resolve()
    result = subprocess.run([path, argument], capture_output=True, text=True, timeout=10)
    return {"sha256": digest(path), "version": (result.stdout + result.stderr).strip()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda p: Path(p).resolve())
    parser.add_argument("--trials", type=int, default=5)
    parser.add_argument("--only", choices=SCENARIOS)
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    args = parser.parse_args()
    random = Random(SEED)
    pairs = []
    with TemporaryDirectory(dir=args.scratch, prefix="llmlang-rebuild-") as work:
        try:
            for repetition in range(args.trials):
                scenarios = [(workload, stage) for workload, stages in SCENARIOS.items()
                             if args.only in (None, workload) for stage in stages]
                random.shuffle(scenarios)
                for workload, scenario in scenarios:
                    count = 0 if workload == "hello" else int(workload.split("-")[-1])
                    routes = ["fresh", "history"]
                    random.shuffle(routes)
                    rows = {}
                    for route in routes:
                        root = Path(work) / f"{repetition}-{workload}-{scenario}-{route}"
                        rows[route] = trial(args.server, root, count, scenario, route)
                    for key in ("verification", "exports", "observations"):
                        assert rows["fresh"][key] == rows["history"][key], (workload, scenario, key, rows)
                    left, right = (rows[route]["table_digests"] for route in ("fresh", "history"))
                    differences = sorted(name for name in left.keys() | right.keys() if left.get(name) != right.get(name))
                    assert set(differences) <= {"package.json", "verification_runs.json", "verification_runs.index.json"}, differences
                    if not count:
                        assert rows["fresh"]["snapshot"] == rows["history"]["snapshot"]
                    pairs.append({"trial": repetition, "workload": workload, "scenario": scenario,
                                  "route_order": routes, "different_package_tables": differences, "results": rows})
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "schema": "llmlang-native-build-replay/1", "revision": SOURCE, "seed": SEED,
        "runner_sha256": digest(__file__), "python": platform.python_version(),
        "machine": platform.machine(), "kernel": platform.release(),
        "affinity": sorted(os.sched_getaffinity(0)), "server_sha256": digest(args.server),
        "tools": {"rustc": identify("RUSTC", "--version"), "z3": identify("Z3", "--version"),
                  "boogie": identify("BOOGIE", "/version")},
        "pairs": pairs,
    }, indent=2))


if __name__ == "__main__":
    main()
