"""Compare normal return and hosted panic behavior under two exact cleanup bindings."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import resource
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BODIES = {name: row["canonicalBody"] for name, row in json.loads((HERE / "bodies.json").read_text()).items()}
TESTS = "draft/build/server/tests"
PACKAGE = "drop_panic_paths"
RECORD = f"{PACKAGE}.Owner"
OWNER = f"Structure<{RECORD}>"
PINS = ("draft/adr/052-ownership-and-memory-model.md", "draft/adr/063-structure-cleanup.md",
        "draft/build/server/mcp_client.py", f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
        f"{TESTS}/associated_operations_target.py", f"{TESTS}/c_import_target.py")
DIAGNOSTICS = {"overflow": "attempt to add with overflow",
               "double_panic": "panic in a destructor during cleanup",
               "aborting": "thread caused non-unwinding panic. aborting."}


def digest(path):
    """Identify exact input and output files without retaining artifacts."""
    return sha256(Path(path).read_bytes()).hexdigest()


def expected(revision, mode):
    """Derive the native trace from return disposition, labeled owner slots and requested panic."""
    tag = 2 if mode & 1 else 1
    primary_panics = bool(mode & 2)
    cleanup_panics = revision == "1" and tag == 2
    events = [10, 20, 60 if primary_panics else 31, 100 + tag]
    if cleanup_panics:
        events += [120]
    else:
        events += [200 + tag]
    dual = primary_panics and cleanup_panics
    if not primary_panics and not cleanup_panics:
        events += [40]
    if not dual:
        events += [109, 209]
    return {"returncode": -int(signal.SIGABRT) if dual else 101 if primary_panics or cleanup_panics else 17,
            "trace": events, "diagnostics": {"overflow": int(primary_panics) + int(cleanup_panics),
                                             "double_panic": int(dual), "aborting": int(dual)}}


def observe(artifact, mode):
    """Capture raw stdout and stable named panic diagnostics from one process."""
    env = {**os.environ, "LLMLANG_DROP_PANIC_MODE": str(mode), "RUST_BACKTRACE": "0"}
    process = subprocess.run([artifact], env=env, capture_output=True, text=True,
                             timeout=PLAN["deadline_seconds"])
    matched = {name: process.stderr.count(needle) for name, needle in DIAGNOSTICS.items()}
    if process.returncode == 17:
        assert not process.stderr
    return {"returncode": process.returncode, "trace": [int(line) for line in process.stdout.splitlines()],
            "diagnostics": matched}


def inspect(client, edit, ids, active, original):
    """Check exact authored bodies and the active cleanup binding in the ordinary SPG."""
    from mcp_e2e import read_object

    wid = edit["workspace_id"]
    scope = f"llmlang://workspace/{wid}/object"
    wanted = {name: ids[name] for name in ("event", "inner", "main")}
    wanted[active] = original
    records = {}
    for name, implementation in wanted.items():
        row = read_object(client, f"{scope}/functions/{implementation}")["row"]
        resolved = row["canonical_body"]
        template = BODIES[name].replace("record::drop_panic_paths::Owner", f"Record_{ids['owner']}")
        assert "".join(resolved.split()) == "".join(template.split()), (name, resolved)
        records[name] = {"canonicalBody": resolved, "implementation": implementation}
    table = client.call("inspect_spg", {"workspace_id": wid})["tables"]
    selected, = [row for row in table["bindings"].values() if row["interfaceHash"] == ids["dispose_api"]]
    assert selected["implHash"] == original
    return {"sources": records, "selected_cleanup": selected, "owner": ids["owner"]}


def publish_and_run(client, active, ids, edit, name, archive):
    """Use normal verification, commit, reimport and target build before observing dispositions."""
    from mcp_e2e import read_object, scope

    subjects = inspect(client, edit, ids, name, active)
    verification = client.call("verify_workspace", scope(edit))
    report = verification["report"]["report"]
    assert verification["report"]["ok"] and report["status"] == "ASSUMPTIONS_RECORDED", verification
    uri = f"llmlang://workspace/{edit['workspace_id']}/object"
    attempts = []
    for run_id in verification.get("run_ids", []):
        attempt = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{attempt['obligation_hash']}")["row"]
        attempts.append({"obligation": obligation, "status": attempt["status"]})
    assert len(attempts) == 1
    assert attempts[0]["status"] == "ASSUMED" and attempts[0]["obligation"]["caller_impl_hash"] == ids["event_c"]
    committed = client.call("commit_workspace", scope(edit))
    restored = client.call("import_package", {"path": committed["package_path"]})
    snapshot = committed["snapshot_id"]
    assert restored["snapshot_id"] == snapshot
    request = {"snapshot_id": snapshot, "target": "linux-x86_64", "optimize": True}
    client.install_archives(archive)
    built = client.call("build_package", request)
    artifact = Path(built["artifact"])
    try:
        observations = {str(mode): observe(artifact, mode) for mode in PLAN["dimensions"]["modes"]}
        for mode, actual in observations.items():
            assert actual == expected(committed["version"], int(mode)), (committed["version"], mode, actual)
        return {"subjects": subjects, "observations": observations, "build": request,
                "artifact": {"bytes": artifact.stat().st_size, "sha256": digest(artifact)},
                "verification_report": report["status"], "verification_attempts": attempts,
                "reimport_verification": restored["verification_status"],
                "build_verification": built["verification_status"]}
    finally:
        artifact.unlink()


def run(server_exe, root):
    """Author baseline and rebind only the selected disposal provider."""
    from associated_operations_target import EDITION, PLAIN, borrow, function, publish_as, version
    from c_import_target import binding, declaration, make_archive
    from mcp_e2e import apply_request, local, server, shutdown_suite_daemons

    archive = make_archive(root, "ordinary_cleanup_panic_observer", (HERE / "observer.c").read_text(), "-O2")
    dispose_signature = f"safe (self: {borrow(OWNER, 'exclusive')}) -> Unit"
    signatures = {"event": "(operation: I32) -> I32", "dispose": dispose_signature,
                  "inner": f"(owner: {OWNER}, mode: I32) -> I32", "main": "() -> ExitStatus"}
    try:
        with server(server_exe, root / "catalog") as client:
            workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
            operations = [
                version("1"), PLAIN,
                {"op": "put_structure", "id": "owner", "name": RECORD, "parents": [],
                 "fields": [{"name": "tag", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
                {"op": "bind_structure", "name": RECORD, "structure": local("owner"), "expected_structure": None},
                declaration("event_c", "observe_cleanup_panic", archive), *binding("event_c", target=True),
            ]
            for name, signature in signatures.items():
                operations.extend([function(name, signature, BODIES[name]),
                                   *publish_as(name, f"{RECORD}.dispose" if name == "dispose" else None)])
            edit = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "baseline", operations))
            ids = edit["identities"]
            baseline = publish_and_run(client, ids["dispose"], ids, edit, "dispose", archive)
            opened = client.call("open_workspace", {"snapshot_id": baseline["build"]["snapshot_id"]})
            candidate = function("dispose_revised", dispose_signature, BODIES["dispose_revised"], ids["plain"])
            change = client.call("apply_change_set", apply_request(opened["workspace_id"], opened["revision"], "guard", [
                version("2", "1"), candidate,
                {"op": "bind", "interface": ids["dispose_api"], "implementation": local("dispose_revised"),
                 "expected_implementation": ids["dispose"]},
            ]))
            active = change["identities"]["dispose_revised"]
            assert active != ids["dispose"]
            revised = publish_and_run(client, active, ids, change, "dispose_revised", archive)
            assert baseline["subjects"]["owner"] == revised["subjects"]["owner"]
            for name in ("event", "inner", "main"):
                assert baseline["subjects"]["sources"][name] == revised["subjects"]["sources"][name]
            return {"baseline": baseline, "revised": revised}
    finally:
        shutdown_suite_daemons()


def main():
    """Verify original inputs and run ordinary tools with core files disabled."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    root = args.checkout.resolve()
    assert digest(args.server) == PLAN["server_sha256"]
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", PLAN["server_source"],
                                        PLAN["baseline"], "--", "draft/src/server", "draft/src/library",
                                        "draft/build/server/Cargo.lock"])
    inputs = {}
    for path in PINS:
        pinned = subprocess.check_output(["git", "-C", root, "show", PLAN["baseline"] + ":" + path])
        assert pinned == (root / path).read_bytes()
        inputs[path] = sha256(pinned).hexdigest()
    sys.path.insert(0, str(root / TESTS))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with TemporaryDirectory(prefix="llmlang-cleanup-panic-") as workspace:
        evidence = run(args.server.resolve(), Path(workspace))
    output = {
        "baseline": PLAN["baseline"], "inputs": inputs, "server_sha256": digest(args.server),
        "experiment_inputs": {name: digest(HERE / name) for name in ("protocol.json", "observer.c", "bodies.json")},
        "runtime": {"python": platform.python_version(), "machine": platform.machine(), "kernel": platform.release(),
                    "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
                    "gcc": subprocess.check_output(["gcc", "--version"], text=True).splitlines()[0]},
        "revisions": evidence,
    }
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
