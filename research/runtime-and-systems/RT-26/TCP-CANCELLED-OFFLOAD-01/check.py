"""Build the ordinary local cancellable pair and run the TCP observation cells."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

from audit import inspect_case


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
RECORD = "offload_budget.Witness"
TESTS = "draft/build/server/tests"
PINS = ("draft/build/server/atomic_builtins.py", "draft/build/server/libc_errno_location.py",
        "draft/build/server/mcp_client.py",
        "draft/build/server/run_timing.py", f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
        f"{TESTS}/associated_operations_target.py", f"{TESTS}/c_import_target.py")
SYMBOLS = ("offload_cancel_budget_control", "offload_cancel_budget_receive")


def identify(path):
    """Bind the ordinary evidence to exact tool through artifact bytes."""
    return {"bytes": path.stat().st_size, "sha256": sha256(path.read_bytes()).hexdigest()}


def build(client, root):
    """Author the ordinary pinned pair and explicit owned cleanup, then build once."""
    from associated_operations_target import borrow, function, publish_as, version
    from atomic_builtins import EDITION, publish
    from c_import_target import binding, make_archive
    from mcp_e2e import apply_request, local, read_object, scope

    archive = make_archive(root, "cancelled_offload", (HERE / "provider.c").read_text(), "-O2", "-I", str(HERE))
    builtin = publish(client.call, host_threads=True, blocking_offload=True, key="tcp-cancelled-offload")
    workspace = client.call("create_package", {"name": "offload_budget", "language_version": EDITION})
    operations = [
        version("1"), {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "put_structure", "id": "witness", "name": RECORD, "parents": [],
         "fields": [{"name": "tag", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
        {"op": "bind_structure", "name": RECORD, "structure": local("witness"), "expected_structure": None},
    ]
    for key, symbol, signature, arguments in (
        ("control_c", SYMBOLS[0], "(operation: I32, value: I32) -> I32", 2),
        ("receive_c", SYMBOLS[1], "(invocation: I32) -> I32", 1),
    ):
        operation = {"op": "put_function", "id": key, "signature": signature, "provided_contract": local("plain"),
                     "arch": "x86_64", "os": "linux", "c_import": {"abi": "linux-x86_64-sysv",
                     "linkage": "static_archive", "symbol": symbol, "library": "cancelled_offload",
                     "signature": {"parameters": ["int"] * arguments, "result": "int"}}}
        operations.extend([operation, *binding(key, target=True)])
    bodies = json.loads((HERE / "bodies.json").read_text())
    for key, body in bodies.items():
        signature = body["signature"]
        if key == "dispose":
            signature = f"safe (self: {borrow(f'Structure<{RECORD}>', 'exclusive')}) -> Unit"
        operations.extend([function(key, signature, body["canonicalBody"]),
                           *publish_as(key, f"{RECORD}.dispose" if key == "dispose" else None)])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "observe", operations))
    verification = client.call("verify_workspace", scope(edited))
    report = verification["report"]["report"]
    assert verification["report"]["ok"] and report["status"] == "ASSUMPTIONS_RECORDED"
    assert sorted(row["primitive_contract"]["declaration"]["symbol"] for row in report["primitive_boundaries"]
                  if row["status"] == "ASSUMED" and row["primitive"] == "c_import") == sorted(SYMBOLS)
    committed = client.call("commit_workspace", scope(edited))
    snapshot = committed["snapshot_id"]
    imported = client.call("import_package", {"path": committed["package_path"]})
    assert imported["snapshot_id"] == snapshot and imported["verification_status"] == "unchecked"
    ids = edited["identities"]
    records = {}
    for name, fixture in bodies.items():
        uri = f"llmlang://snapshot/{snapshot}/object/functions/{ids[name]}"
        node = read_object(client, uri)
        original = fixture["canonicalBody"].replace("record::offload_budget::Witness", f"Record_{ids['witness']}")
        assert "".join(node["row"]["canonical_body"].split()) == "".join(original.split()), (name, node["row"])
        records[name] = {"implementation": ids[name], "canonicalBody": node["row"]["canonical_body"]}
    client.install_archives(archive)
    response = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64", "optimize": True})
    assert response["snapshot_id"] == snapshot and response["verification_status"] == "unchecked"
    assert {row["symbol"] for row in response["native_imports"].values()} == set(SYMBOLS)
    return Path(response["artifact"]), {"snapshot": snapshot, "built_snapshot": response["snapshot_id"],
        "reimport_snapshot": imported["snapshot_id"], "build_status": response["verification_status"],
        "verify_status": report["status"], "builtin_snapshot": builtin["snapshot_id"],
        "records": records, "witness_type": ids["witness"], "observer_archive": identify(archive),
        "declared_assumptions": sorted(SYMBOLS)}


def main():
    """Pin executable and source paths, build once and observe four fresh processes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    root = args.checkout.resolve()
    assert identify(args.server)["sha256"] == PLAN["server_sha256"]
    unchanged = ["draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"]
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only",
                                       PLAN["server_source"], PLAN["baseline"], "--", *unchanged])
    pins = {}
    for path in PINS:
        exact = subprocess.check_output(["git", "-C", root, "show", PLAN["baseline"] + ":" + path])
        assert (root / path).read_bytes() == exact
        pins[path] = sha256(exact).hexdigest()
    sys.path.insert(0, str(root / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="llmlang-tcp-offload-") as temporary:
        work = Path(temporary)
        try:
            with server(args.server.resolve(), work / "catalog") as client:
                artifact, name = build(client, work)
                output = {}
                for mode in range(4):
                    executed = subprocess.run([artifact], env={**os.environ, "LLMLANG_OFFLOAD_CANCEL_CASE": str(mode)},
                                              capture_output=True, text=True, timeout=12)
                    assert executed.returncode == 0 and not executed.stderr, (mode, executed)
                    observed = json.loads(executed.stdout)
                    output[mode] = {"process_exit": executed.returncode, "observed": observed,
                                    "independent": inspect_case(observed, mode)}
                name["artifact"] = identify(artifact)
                artifact.unlink()
        finally:
            shutdown_suite_daemons()
    receipt = {"baseline": PLAN["baseline"], "build": name, "cases": output, "pinned_inputs": pins,
               "files": {name: identify(HERE / name) for name in ("check.py", "audit.py", "bodies.json", "provider.c", "transport.h", "protocol.json")},
               "tools": {"server": identify(args.server), "rustc": subprocess.check_output(["rustc", "--version"],
                          text=True).strip(), "gcc": subprocess.check_output(["cc", "--version"],
                          text=True).splitlines()[0], "python": platform.python_version(),
                         "kernel": platform.release(), "host_arch": platform.machine()}}
    print(json.dumps(receipt, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
