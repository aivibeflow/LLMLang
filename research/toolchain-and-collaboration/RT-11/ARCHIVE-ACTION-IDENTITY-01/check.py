"""Replay ordinary compile actions under two explicitly provisioned C archives."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BASELINE = PROTOCOL["baseline"]
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
TESTS = "draft/build/server/tests"
PROVIDER = "archive_identity_provider"
CONSUMER = "archive_identity_consumer"
ARCHIVE = "libarchive_choice.a"
INPUTS = (-53, 0, 61)
SOURCE_ROWS = {"A": """int classify(int value) { return value < 0 ? 17 : 11; }
""",
               "B": """int classify(int value) { return value < 0 ? 17 : 29; }
"""}
BUILD_REQUEST = {"target": "linux-x86_64", "artifact_kind": "c_shared",
                 "runtime_profile": "auto", "optimize": True}


def command(arguments, **kwargs):
    """Bound each local subtool invocation."""
    return subprocess.check_output(arguments, timeout=30, **kwargs)


def hash_json(value):
    """Identify an exact experiment action encoding."""
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def identify(path):
    """Compute file identity before deleting a sequential artifact."""
    contents = path.read_bytes()
    return {"bytes": len(contents), "sha256": sha256(contents).hexdigest()}


def checked_inputs(root):
    """Bind the source tools and verification/build entry points to exact Git inputs."""
    tests = (f"{TESTS}/c_import_target.py", f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
             "draft/build/server/run_timing.py", "draft/build/server/mcp_client.py")
    observed = {}
    for path in (*tests, "draft/src/server/c_abi.rs", "draft/src/server/lib.rs",
                 "draft/src/server/native.rs"):
        raw = command(["git", "-C", root, "show", BASELINE + ":" + path])
        assert raw == (root / path).read_bytes()
        observed[path] = sha256(raw).hexdigest()
    assert not command(["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--",
                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    return observed


def author(client, reference):
    """Publish one ordinary foreign provider and one exact C-callable observer."""
    from c_import_target import EDITION, PLAIN, VERSION, binding, declaration
    from mcp_e2e import apply_request, local, scope

    provider = client.call("create_package", {"name": PROVIDER, "language_version": EDITION})
    changed = client.call("apply_change_set", apply_request(provider["workspace_id"], 0, "provider", [
        VERSION, PLAIN, declaration("classify", "classify", reference), *binding("classify", target=True),
    ]))
    provider_snapshot = client.call("commit_workspace", scope(changed))
    consumer = client.call("create_package", {"name": CONSUMER, "language_version": EDITION})
    body = json.loads((HERE / "bodies.json").read_text())["observer"]["canonicalBody"]
    changed = client.call("apply_change_set", apply_request(consumer["workspace_id"], 0, "consumer", [
        VERSION, PLAIN,
        {"op": "pin_dependency", "name": PROVIDER, "version": provider_snapshot["version"],
         "expected_version": None},
        {"op": "put_function", "id": "observer", "signature": "(value: I32) -> I32",
         "canonical_body": body, "provided_contract": local("plain")},
        *binding("observer", exported=True),
    ]))
    verified = client.call("verify_workspace", scope(changed))["report"]["report"]
    rows = [row for row in verified["primitive_boundaries"] if row["primitive"] == "c_import"]
    foreign, = rows
    assert foreign["status"] == "ASSUMED"
    consumer_snapshot = client.call("commit_workspace", scope(changed))
    return (provider_snapshot, consumer_snapshot), {"status": verified["status"], "foreign_assumption": foreign}


def import_exact(client, packages):
    """Check unchanged snapshot IDs before a clean-catalog build."""
    for package in packages:
        imported = client.call("import_package", {"path": package["package_path"]})
        assert imported["snapshot_id"] == package["snapshot_id"]
    return {**BUILD_REQUEST, "snapshot_id": packages[-1]["snapshot_id"]}


def independent_values(library):
    """Use a fresh independent C ABI observation process on the linked library."""
    code = """import ctypes, json, sys
f = ctypes.CDLL(sys.argv[1]).llmlang_c_observer
f.argtypes = (ctypes.c_int32,)
f.restype = ctypes.c_int32
print(json.dumps([f(int(value)) for value in sys.argv[2:]]))
"""
    return json.loads(command([sys.executable, "-B", "-c", code, library, *map(str, INPUTS)]))


def trace_rows(path):
    """Load ordinary compiler observations."""
    if not path.exists():
        return []
    return [json.loads(line) for line in path.read_text().splitlines()]


def observe(client, request, archive, catalog, trace, expected_positive, tool_ids):
    """Compare the actual archive boundary, complete delivered bytes and C outcomes."""
    before = len(trace_rows(trace))
    installed = catalog / "native-libraries" / request["target"] / ARCHIVE
    assert identify(archive) == identify(installed)
    result = client.call("build_package", request)
    assert result["snapshot_id"] == request["snapshot_id"]
    assert result["verification_status"] == "unchecked"
    assert not {"runtime_provider", "debug_artifact"} & result.keys()
    native_import, = result["native_imports"].values()
    assert native_import["library"] == "archive_choice" and native_import["symbol"] == "classify"
    compiled, = trace_rows(trace)[before:]
    output, header = Path(result["artifact"]), Path(result["header"])
    assert output.stat().st_size < 5 * 1024 * 1024
    assert "llmlang_c_observer" in header.read_text()
    values = independent_values(output)
    expected = [17 if value < 0 else expected_positive for value in INPUTS]
    assert values == expected
    complete = {"elf": identify(output), "header": identify(header)}
    output.unlink()
    header.unlink()
    action = {"request": request, "compiler": tool_ids["rustc"], "server": tool_ids["server"],
              "source": compiled["source"], "command": compiled["arguments"], "import": native_import}
    return {"input_archive": identify(installed), "compiler": compiled, "native_import": native_import,
            "output": complete, "values": values, "optimizer": request["optimize"],
            "verification": result["verification_status"], "projected_action_sha256": hash_json(action),
            "archive_bound_action_sha256": hash_json({**action, "installed_archive": identify(installed),
                                                   "staged_archives": compiled["linked_static_archives"]})}


def replay(server_executable, rustc, scratch, tool_ids):
    """Execute sequential ordinary requests while retaining one resulting library at a time."""
    from c_import_target import make_archive
    from mcp_e2e import server, shutdown_suite_daemons

    archives = {}
    for key, source in SOURCE_ROWS.items():
        directory = scratch / key
        directory.mkdir()
        archives[key] = make_archive(directory, "archive_choice", source, "-O2")
    unrelated = make_archive(scratch, "unrelated_action", "int extra(void) { return 101; }\n", "-O2")
    trace = scratch / "rustc.jsonl"
    wrapper = scratch / "rustc"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(HERE / "compile_trace.py")])
                       + ' "$@"\n')
    wrapper.chmod(0o700)
    environment = {"RUSTC": str(wrapper), "ARCHIVE_ACTION_TRACE": str(trace),
                   "ARCHIVE_ACTION_COMPILER": str(rustc)}
    warm, clean = scratch / "warm", scratch / "clean"
    rows = {}
    def observe_variant(client, request, variant, catalog):
        """Observe an explicitly selected provider under the same build request."""
        expected_positive = {"A": 11, "B": 29}[variant]
        return observe(client, request, archives[variant], catalog, trace, expected_positive, tool_ids)

    try:
        with patch.dict(os.environ, environment):
            with server(server_executable, warm) as client:
                snapshots, verification = author(client, archives["A"])
                request = {**BUILD_REQUEST, "snapshot_id": snapshots[-1]["snapshot_id"]}
                client.install_archives(archives["A"])
                rows["A_initial"] = observe_variant(client, request, "A", warm)
                rows["A_repeat"] = observe_variant(client, request, "A", warm)
                client.install_archives(unrelated)
                rows["A_unselected_archive"] = observe_variant(client, request, "A", warm)
                client.install_archives(archives["B"])
                rows["B_warm"] = observe_variant(client, request, "B", warm)
                client.install_archives(archives["A"])
                rows["A_restored"] = observe_variant(client, request, "A", warm)
                (warm / "native-libraries" / request["target"] / ARCHIVE).unlink()
                before = len(trace_rows(trace))
                failure = client.call("build_package", request, succeeds=False)
                assert failure["code"] == "BuildFailed"
                assert "missing C import archive " + ARCHIVE in failure["message"]
                assert before == len(trace_rows(trace)) and not any((warm / "artifacts").iterdir())
                rows["missing"] = {"code": failure["code"], "message": failure["message"],
                                   "compiler_started": False, "output_created": False}
            with server(server_executable, clean) as client:
                assert import_exact(client, snapshots) == request
                client.install_archives(archives["B"])
                rows["B_clean"] = observe_variant(client, request, "B", clean)
    finally:
        shutdown_suite_daemons()

    for label in ("A_repeat", "A_unselected_archive", "A_restored"):
        assert rows[label] == rows["A_initial"], label
    assert rows["B_warm"] == rows["B_clean"]
    a, b = rows["A_initial"], rows["B_warm"]
    assert a["native_import"] == b["native_import"]
    assert a["compiler"]["source"] == b["compiler"]["source"]
    assert a["input_archive"] != b["input_archive"]
    assert a["compiler"]["linked_static_archives"] != b["compiler"]["linked_static_archives"]
    assert a["output"]["elf"] != b["output"]["elf"] and a["output"]["header"] == b["output"]["header"]
    assert a["archive_bound_action_sha256"] != b["archive_bound_action_sha256"]
    assert len(trace_rows(trace)) == 6
    return {"request": request, "proof": verification, "rows": rows, "compiler_calls": len(trace_rows(trace)),
            "provider_snapshot": snapshots[0]["snapshot_id"],
            "unselected_archive": identify(unrelated), "input_c_sources": SOURCE_ROWS, "inputs": INPUTS,
            "projected_alias": a["projected_action_sha256"] == b["projected_action_sha256"]}


def main():
    """Check pin boundaries and emit the matched compile receipts."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "boogie", "z3"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    root = args.checkout
    dependencies = checked_inputs(root)
    tools = {name: identify(getattr(args, name)) for name in ("server", "rustc", "boogie", "z3")}
    assert tools["server"]["sha256"] == "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
    sys.path.insert(0, str(root / TESTS))
    with TemporaryDirectory(prefix="llmlang-archive-selected-") as temporary:
        with patch.dict(os.environ, {"BOOGIE": str(args.boogie), "Z3": str(args.z3)}):
            results = replay(args.server, args.rustc, Path(temporary), tools)
    versions = {"rustc": command([args.rustc, "--version"], text=True).strip(),
                "cc": command(["cc", "--version"], text=True).splitlines()[0],
                "ar": command(["ar", "--version"], text=True).splitlines()[0],
                "kernel": platform.release(), "python": platform.python_version()}
    print(json.dumps({"baseline": BASELINE, "source_digests": dependencies, "tools": tools,
                      "versions": versions, "protocol": identify(HERE / "protocol.json"),
                      "runner": identify(Path(__file__)), "trace_wrapper": identify(HERE / "compile_trace.py"),
                      "bodies": identify(HERE / "bodies.json"), **results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
