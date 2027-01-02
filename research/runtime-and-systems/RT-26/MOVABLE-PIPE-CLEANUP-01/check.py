"""Build the ordinary scoped-native package and capture the private pipe histories."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
TESTS = "draft/build/server/tests"
PINS = ("draft/build/server/atomic_builtins.py", "draft/build/server/mcp_client.py",
        "draft/build/server/run_timing.py", f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
        f"{TESTS}/associated_operations_target.py", f"{TESTS}/c_import_target.py")
RECORD = "pipe_owner.Writer"
SYMBOL = "movable_pipe_witness"


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def author(client, scratch):
    from associated_operations_target import PLAIN, borrow, function, publish_as, version
    from atomic_builtins import EDITION, publish
    from c_import_target import binding, make_archive
    from mcp_e2e import apply_request, local, read_object, scope

    archive = make_archive(scratch, "movable_pipe", (HERE / "provider.c").read_text(), "-O2")
    builtin = publish(client.call, host_threads=True, movable_scope=True, key="movable-pipe-cleanup")
    workspace = client.call("create_package", {"name": "pipe_owner", "language_version": EDITION})
    operations = [
        version("1"), PLAIN,
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "put_structure", "id": "writer", "name": RECORD, "parents": [],
         "fields": [{"name": "fd", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
        {"op": "bind_structure", "name": RECORD, "structure": local("writer"), "expected_structure": None},
        {"op": "put_function", "id": "witness_c", "signature": "(code: I32, value: I32) -> I32",
         "provided_contract": local("plain"), "arch": "x86_64", "os": "linux",
         "c_import": {"abi": "linux-x86_64-sysv", "linkage": "static_archive",
                      "symbol": SYMBOL, "library": "movable_pipe",
                      "signature": {"parameters": ["int", "int"], "result": "int"}}},
        *binding("witness_c", target=True),
    ]
    bodies = json.loads((HERE / "bodies.json").read_text())
    for key, fixture in bodies.items():
        signature = fixture["signature"]
        if key == "dispose":
            signature = f"safe (self: {borrow(f'Structure<{RECORD}>', 'exclusive')}) -> Unit"
        operations.extend([
            function(key, signature, fixture["canonicalBody"]),
            *publish_as(key, f"{RECORD}.dispose" if key == "dispose" else None),
        ])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "publish-case", operations))
    verification = client.call("verify_workspace", scope(edited))
    report = verification["report"]["report"]
    assert verification["report"]["ok"] and report["status"] == "ASSUMPTIONS_RECORDED", verification
    assert [row["primitive_contract"]["declaration"]["symbol"] for row in report["primitive_boundaries"]
            if row["status"] == "ASSUMED" and row["primitive"] == "c_import"] == [SYMBOL]
    committed = client.call("commit_workspace", scope(edited))
    snapshot = committed["snapshot_id"]
    ids = edited["identities"]
    details = {}
    for name, fixture in bodies.items():
        uri = f"llmlang://snapshot/{snapshot}/object/functions/{ids[name]}"
        node = read_object(client, uri)
        original = fixture["canonicalBody"].replace("record::pipe_owner::Writer", f"Record_{ids['writer']}")
        assert "".join(node["row"]["canonical_body"].split()) == "".join(original.split()), (name, node["row"])
        details[name] = {"implementation": ids[name], "canonicalBody": node["row"]["canonical_body"]}
    return builtin, committed, archive, {"snapshot": snapshot, "builtin_snapshot": builtin["snapshot_id"],
                                         "verify_status": report["status"], "functions": details,
                                         "writer": ids["writer"], "archive_sha256": digest(archive)}


def run_matrix(client, snapshot):
    rows = {}
    for label, optimize in (("O0", False), ("O3", True)):
        response = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                  "optimize": optimize})
        assert response["snapshot_id"] == snapshot and response["verification_status"] == "unchecked"
        assert {entry["symbol"] for entry in response["native_imports"].values()} == {SYMBOL}
        artifact = Path(response["artifact"])
        results = {}
        try:
            for mode in (0, 1):
                run = subprocess.run([artifact], env={**os.environ, "LLMLANG_PIPE_CASE": str(mode)},
                                     capture_output=True, text=True, timeout=12)
                assert run.returncode == 0 and not run.stderr, (label, mode, run)
                results[str(mode)] = {"exit": run.returncode, "observed": json.loads(run.stdout)}
            rows[label] = {"artifact_sha256": digest(artifact), "cases": results}
        finally:
            artifact.unlink()
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    root = args.checkout.resolve()
    exact_server = args.server.resolve()
    assert digest(exact_server) == PLAN["server_sha256"], exact_server
    assert not subprocess.check_output(
        ["git", "diff", "--name-only", PLAN["server_source"], PLAN["baseline"], "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"], cwd=root)
    inputs = {}
    for path in PINS:
        exact = subprocess.check_output(["git", "show", f"{PLAN['baseline']}:{path}"], cwd=root)
        assert (root / path).read_bytes() == exact, path
        inputs[path] = hashlib.sha256(exact).hexdigest()
    sys.path.insert(0, str(root / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="movable-pipe-witness-") as tmp:
        work = Path(tmp)
        try:
            with server(exact_server, work / "author") as client:
                builtin, package, archive, receipt = author(client, work)
            with server(exact_server, work / "fresh") as fresh:
                for pin in (builtin, package):
                    loaded = fresh.call("import_package", {"path": pin["package_path"]})
                    assert loaded["snapshot_id"] == pin["snapshot_id"], loaded
                fresh.install_archives(archive)
                rows = run_matrix(fresh, package["snapshot_id"])
        finally:
            shutdown_suite_daemons()
    output = {
        "baseline": PLAN["baseline"], "identity": receipt, "matrix": rows, "inputs": inputs,
        "files": {name: digest(HERE / name) for name in ("protocol.json", "bodies.json", "provider.c", "check.py")},
        "tools": {"server_sha256": digest(exact_server), "kernel": platform.release(),
                  "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
                  "cc": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0],
                  "python": platform.python_version()},
    }
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
