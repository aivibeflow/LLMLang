"""Observe native blocking settlement with and without task cancellation."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
RECORD = "offload_budget.Witness"
TESTS = "draft/build/server/tests"
PINS = ("draft/build/server/atomic_builtins.py", "draft/build/server/mcp_client.py",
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

    archive = make_archive(root, "cancelled_offload", (HERE / "provider.c").read_text(), "-O2")
    builtin = publish(client.call, host_threads=True, blocking_offload=True, key="cancelled-offload-delivery")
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


def observation_oracle(observed, mode):
    """Compute data, exact event order, grant balances and host attribution independently."""
    datagram = (b"AB", b"ABCDEFG")[mode & 1]
    cancelled = bool(mode & 2)
    delivered = b"" if cancelled else datagram[:3]
    copy = datagram[:3]
    packed = int.from_bytes(bytes([len(copy)]) + copy, "little")
    wanted_order = [0, 1, 2, 3, 4, 5, 3, 6, 7] + ([] if cancelled else [8]) + [9, 10, 11]
    assert [phase for phase, tid in observed["events"]] == wanted_order
    caller = observed["events"][0][1]
    workers = {tid for phase, tid in observed["events"] if phase in (2, 7)}
    assert len(workers) == 1 and caller not in workers and caller > 0 and all(tid > 0 for tid in workers)
    assert {tid for phase, tid in observed["events"] if phase not in (2, 7)} == {caller}
    assert observed["mode"] == mode and observed["payload"] == len(datagram)
    assert (observed["copied"], observed["dequeued"], observed["reads"]) == (len(copy), len(datagram), 1)
    assert observed["worker_word"] == packed and observed["task_terminal"] == (packed if delivered else -1)
    assert observed["delivered"] == observed["task_terminal"]
    assert observed["ack"] == int(cancelled)
    assert observed["competition"] == [[3, 0, 0, 0], [3, 0, 0, 0]] and observed["prior_credit"] == [3, 0]
    reserve = 3 if cancelled else 0
    spending = len(delivered)
    assert observed["final_credit"] == [reserve, spending, 5 - reserve - spending]
    expected_settlement = [-10, -11, -13 if cancelled else spending, -13 if cancelled else -12]
    assert observed["settlement"] == expected_settlement
    start, stop = observed["cpu_ns"]
    assert 0 <= start < stop
    return {"mode": mode, "cancelled": cancelled, "transport_bytes": len(datagram),
            "copied_bytes": len(copy), "delivered_bytes": spending, "read_calls": 1,
            "reservation": reserve, "confirmed_spending": spending, "available": 5 - reserve - spending,
            "queue_dequeue_minus_delivery": len(datagram) - spending,
            "represented_logical_overshoot": max(0, spending - 3), "host_threads": 2,
            "observer_cpu_brackets": 1, "provider_status": "pending_delivery" if cancelled else "settled_once"}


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

    with TemporaryDirectory(prefix="llmlang-offload-delivery-") as temporary:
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
                                    "independent": observation_oracle(observed, mode)}
                name["artifact"] = identify(artifact)
                artifact.unlink()
        finally:
            shutdown_suite_daemons()
    receipt = {"baseline": PLAN["baseline"], "build": name, "cases": output, "pinned_inputs": pins,
               "files": {name: identify(HERE / name) for name in ("check.py", "bodies.json", "provider.c", "protocol.json")},
               "tools": {"server": identify(args.server), "rustc": subprocess.check_output(["rustc", "--version"],
                          text=True).strip(), "gcc": subprocess.check_output(["cc", "--version"],
                          text=True).splitlines()[0], "python": platform.python_version(),
                         "kernel": platform.release(), "host_arch": platform.machine()}}
    print(json.dumps(receipt, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
