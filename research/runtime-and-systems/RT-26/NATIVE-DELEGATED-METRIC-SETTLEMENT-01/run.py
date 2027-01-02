"""Replay task migration, delegated work and a bounded provider budget settlement."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
TESTS = "draft/build/server/tests"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TOOLS = ("draft/build/server/atomic_builtins.py", "draft/build/server/mcp_client.py", "draft/build/server/run_timing.py",
         f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py", f"{TESTS}/associated_operations_target.py",
         f"{TESTS}/c_import_target.py")
BUILD_INPUTS = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml",
                "draft/build/server/Cargo.lock")


def sha(path):
    """Identify the exact consumed artifact or maintained code."""
    with path.open("rb") as file:
        return file_digest(file, "sha256").hexdigest()


def authorize_and_build(client, directory):
    """Use maintained authoring, verification and build for the normal movable program."""
    from associated_operations_target import function, publish_as
    from atomic_builtins import EDITION, publish
    from c_import_target import binding, make_archive
    from mcp_e2e import apply_request, local, scope

    archive = make_archive(directory, "metrics_provider", (HERE / "provider.c").read_text(), "-O2")
    builtin = publish(client.call, host_threads=True, movable_scope=True, blocking_offload=True, key="metrics-probe")
    workspace = client.call("create_package", {"name": "metrics_probe", "language_version": EDITION})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "plain", "rules": []},
                  {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None}]
    for name, signature, symbol, count in (
        ("event_c", "(phase: I32, task: I32, value: I32) -> I32", "metrics_event", 3),
        ("delegate_c", "(task: I32, invocation: I32) -> I32", "metrics_delegate", 2),
    ):
        operations.extend([
            {"op": "put_function", "id": name, "signature": signature, "provided_contract": local("plain"),
             "arch": "x86_64", "os": "linux", "c_import": {
                 "abi": "linux-x86_64-sysv", "linkage": "static_archive", "symbol": symbol,
                 "library": "metrics_provider", "signature": {"parameters": ["int"] * count, "result": "int"},
             }},
            *binding(name, target=True),
        ])
    operations.extend([
        function("event", "(phase: I32, task: I32, value: I32) -> I32",
                 "{ metrics_probe::event_c(phase, task, value) }"), *publish_as("event"),
        function("delegated", "(task: I32, invocation: I32) -> I64",
                 "{ metrics_probe::delegate_c(task, invocation) as I64 }"), *publish_as("delegated"),
    ])
    for name, definition in json.loads((HERE / "bodies.json").read_bytes()).items():
        operations.extend([function(name, definition["signature"], definition["canonical_body"]), *publish_as(name)])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "metrics", operations))
    verified = client.call("verify_workspace", scope(edited))["report"]["report"]
    assert verified["status"] == "ASSUMPTIONS_RECORDED"
    imported_symbols = {row["primitive_contract"]["declaration"]["symbol"] for row in verified["primitive_boundaries"]
                        if row["primitive"] == "c_import" and row["status"] == "ASSUMED"}
    assert imported_symbols == {"metrics_event", "metrics_delegate"}
    committed = client.call("commit_workspace", scope(edited))
    client.install_archives(archive)
    request = {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64", "optimize": True}
    built = client.call("build_package", request)
    assert built["snapshot_id"] == committed["snapshot_id"] and built["verification_status"] == "unchecked"
    assert {row["symbol"] for row in built["native_imports"].values()} == imported_symbols
    artifact = Path(built["artifact"])
    return artifact, {
        "builtin_snapshot": builtin["snapshot_id"], "built_snapshot": built["snapshot_id"],
        "committed_snapshot": committed["snapshot_id"], "verification_status": verified["status"],
        "build_verification_status": built["verification_status"], "assumed_symbols": sorted(imported_symbols),
        "body_ids": {name: edited["identities"][name] for name in ("worker", "run_case", "main", "delegated", "event", "scope_control", "peer")},
        "provider_archive_sha256": sha(archive), "native_sha256": sha(artifact),
        "native_bytes": artifact.stat().st_size,
    }


def independent(observed):
    """Reconstruct both byte outcomes and same-owner CPU attribution from observed brackets."""
    mode = observed["profile"]
    task, invocation = 100 * mode + 7, 100 * mode + 17
    assert observed["task"] == task and observed["invocation"] == invocation and observed["limit"] == 5
    requested_payload = b"ABCDEFG"[:mode]
    logical = len(requested_payload[:3])
    page_size = os.sysconf("SC_PAGESIZE")
    assert observed["logical_copied"] == logical
    assert observed["transport_dequeued"] == mode
    assert observed["truncated"] == int(logical != len(requested_payload))
    assert observed["payload_word"].to_bytes(logical, "little") == requested_payload[:logical]
    assert observed["page_size"] == page_size and observed["virtual_bytes"] == 3 * page_size
    assert observed["resident_before_pages"] == 0 and observed["resident_after_pages"] == 1
    assert observed["mapping_released"] == 1 and observed["read_calls"] == 1
    assert observed["settlement"] == [
        [-11, 3, 0, mode], [1, 3, 0, 0], [-13, 3, 0, 0],
        [0, 0, logical, 0], [-15, 0, logical, 0], [-12, 0, logical, 0],
    ]
    spans = observed["spans"]
    assert len(spans) == 4
    durations = {}
    for expected_phase, (phase, owner, call, tid, start, end) in enumerate(spans):
        assert (phase, owner, call) == (expected_phase, task, invocation)
        assert tid > 0 and 0 <= start < end
        durations[phase] = end - start
    origin, destination, blocking, resumed = (row[3] for row in spans)
    assert len({origin, destination, blocking}) == 3 and resumed == destination
    assert spans[1][-1] <= spans[3][-2]
    own = durations[0] + durations[1] + durations[3]
    delegated = durations[2]
    assert (observed["own_cpu_ns"], observed["delegate_cpu_ns"], observed["total_cpu_ns"]) == (
        own, delegated, own + delegated)
    return {"profile": mode, "task": task, "invocation": invocation, "worker_roles": ["origin", "destination",
            "blocking", "destination"], "logical_bytes": logical, "transport_bytes": mode,
            "virtual_bytes": 3 * page_size, "sampled_resident_bytes": page_size, "provider_calls": 1,
            "unused_hold_released": 3 - logical, "available_after_settlement": 5 - logical,
            "logical_overshoot_bytes": max(0, logical - 3),
            "dequeued_bytes_beyond_logical_cap": max(0, mode - 3)}


def main():
    """Pin the prepared Toolchain and run one exact local test process."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "scratch"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    protocol = json.loads((HERE / "protocol.json").read_bytes())
    assert sha(args.server) == SERVER_SHA256
    for pair in [(protocol["server_source"], protocol["baseline"], *BUILD_INPUTS),
                 (protocol["baseline"], "--", *TOOLS)]:
        assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", *pair])
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    with TemporaryDirectory(prefix="metrics-study-", dir=args.scratch) as directory:
        root = Path(directory)
        os.environ["TMPDIR"] = directory
        try:
            with server(args.server, root / "catalog") as client:
                artifact, build = authorize_and_build(client, root)
                program = subprocess.run([artifact], capture_output=True, timeout=12, check=False)
                assert program.returncode == 0 and not program.stderr, program
                control, *observations = [json.loads(line) for line in program.stdout.splitlines()]
                workers = control["workers"]
                assert len(workers) == len(set(workers)) == 2 and all(worker > 0 for worker in workers)
                scope_control = {key: value for key, value in control.items() if key != "workers"}
                assert scope_control == {"scope_control": True, "task": 1207, "invocation": 1217, "reserved": 3,
                                         "charged": 0, "read_calls": 0, "queued": 2}
                stable_control = scope_control | {"distinct_workers": True, "offload_result": "None"}
                assert [row["profile"] for row in observations] == [2, 7]
                stable = [independent(row) for row in observations]
                assert sum(path.stat().st_size for path in root.rglob("*") if path.is_file()) < 15 * 1024**2
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"study": protocol["id"], "baseline": protocol["baseline"], "server_sha256": SERVER_SHA256,
                      "host": platform.machine(), "python": platform.python_version(),
                      "inputs_sha256": {name: sha(HERE / name) for name in ("protocol.json", "run.py", "provider.c", "bodies.json")},
                      "tools_sha256": {name: sha(args.checkout / name) for name in TOOLS},
                      "native_tools_sha256": {name: sha(Path(which(name))) for name in ("cc", "ar", "rustc")},
                      "verification_tools_sha256": {name: sha(Path(os.environ[name])) for name in ("BOOGIE", "Z3")},
                      "build": build, "stable_scope_control": stable_control, "scope_control": control,
                      "stable": stable, "observations": observations}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
