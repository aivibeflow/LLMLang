"""Execute the stock ordered process-case gate for the existing owned cleanup bodies."""
import argparse
import hashlib
from itertools import product
import json
import os
from pathlib import Path
import subprocess
import shutil
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
PREVIOUS = f"{BENCH}/POB006-NATIVE-OWNERS-01/bodies.json"
TESTS = "draft/build/server/tests"
NAME = "pob_cleanup"
RECORD = f"{NAME}.Owner"
OWNER = f"Structure<{RECORD}>"
DOMAIN = tuple(product(range(4), (False, True)))


def digest(value):
    return hashlib.sha256(value).hexdigest()


def witness(count, failure, deferred):
    retained = deferred and failure and count > 0
    left = count - int(retained)
    events = [f"e:{value}\n" for value in range(100, 100 + count)]
    events.extend([f"e:{900 + failure}\n", f"live:{(1 << count) - 1}\n"])
    events.extend(f"e:{200 + slot}\n" for slot in reversed(range(left)))
    events.extend(["e:950\n", f"live:{1 << left if retained else 0}\n"])
    if retained:
        events.append(f"e:{200 + left}\n")
    events.extend(["e:960\n", "live:0\n"])
    return "".join(events).encode("ascii")


def requirements(deferred):
    result = []
    for count, failure in DOMAIN:
        identity = f"cleanup-{count}-{int(failure)}"
        result.append({
            "kind": "process_case", "predicate": {
                "id": identity, "requirements": [identity],
                "args": ["78"] * (2 * count + int(failure)),
                "stdin": "", "stdout_sink": "capture", "stdout": witness(count, failure, deferred).hex(),
                "stderr": "", "exit": 17 if failure else 0,
            },
        })
    return result


def author(client, route, contract, prior, archive):
    from associated_operations_target import PLAIN, borrow, function, publish_as, version
    from c_import_target import binding, declaration
    from mcp_e2e import apply_request, local, read_object

    workspace = client.call("create_package", {"name": NAME, "language_version": "2.5.8.1.1"})
    operations = [
        version(f"{route}-{contract}"), PLAIN,
        {"op": "put_contract", "id": "process", "rules": requirements(contract == "deferred")},
        {"op": "put_structure", "id": "owner", "name": RECORD, "parents": [],
         "fields": [{"name": "tag", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
        {"op": "bind_structure", "name": RECORD, "structure": local("owner"), "expected_structure": None},
        declaration("event_c", "observe_cleanup_event", archive), *binding("event_c", target=True),
        function("event", "(event: I32) -> I32", "{ pob_cleanup::event_c(event) }"),
        *publish_as("event"),
    ]
    args = "(count: I32, fail: I32) -> I32"
    signatures = {
        "acquire": f"(id: I32) -> {OWNER}", "dispose": f"safe (self: {borrow(OWNER, 'exclusive')}) -> Unit",
        "finish": "(fail: I32) -> I32", "reference_scope": args, "defer_final": f"(count: I32) -> {OWNER}",
        "reference": args, "deferred": args,
    }
    for name, source in prior.items():
        operations.extend([function(name, signatures[name], source),
                           *publish_as(name, f"{RECORD}.dispose" if name == "dispose" else None)])
    main = json.loads((HERE / "bodies.json").read_text())[route]["canonicalBody"]
    operations.extend([
        function("main", "(args: LaunchArgs) -> ExitStatus", main, local("process")),
        *publish_as("main", contract=local("process")),
    ])
    changed = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, f"{route}-{contract}", operations))
    identities = changed["identities"]
    body_pins = {}
    for name, original in {**prior, "main": main}.items():
        identity = identities[name]
        uri = f"llmlang://workspace/{changed['workspace_id']}/object/functions/{identity}"
        body = read_object(client, uri)["row"]["canonical_body"]
        expected = original.replace(f"record::{NAME}::Owner", f"Record_{identities['owner']}")
        assert "".join(body.split()) == "".join(expected.split()), (name, body, expected)
        body_pins[name] = {"implementation": identity, "canonical_sha256": digest(body.encode())}
    body_pins["process_contract"] = identities["process"]
    return changed, body_pins


def gate(server_binary, path, route, claim, sources, archive):
    from mcp_e2e import scope, server, stop_suite_daemon

    compiler_log = path / "compiler.jsonl"
    original = Path(shutil.which(os.environ.get("RUSTC", "rustc"))).resolve()
    env = {"RUSTC": str(HERE / "capture-rustc.py"), "POB006_REAL_RUSTC": str(original),
           "POB006_COMPILATION_LOG": str(compiler_log)}
    try:
        with patch.dict(os.environ, env), server(server_binary, path) as client:
            client.install_archives(archive)
            change, pins = author(client, route, claim, sources, archive)
            request = scope(change)
            pending = client.call("verify_workspace", request)["report"]
            locked = client.call("commit_workspace", request, succeeds=False)
            assert pending["report"]["process_status"] == "NOT_RUN", pending
            assert locked["code"] == "VerificationFailed", locked
            assert not compiler_log.exists(), "Pending verification and commit must not build the process fixture"
            with_cases = {**request, "run_process_cases": True}
            checked = client.call("verify_workspace", with_cases)
            initial, = [json.loads(line) for line in compiler_log.read_text().splitlines()]
            success = route == claim
            result = client.call("commit_workspace", with_cases, succeeds=success)
            observed, publication = [json.loads(line) for line in compiler_log.read_text().splitlines()]
            assert initial == observed
            assert observed["machine"] == publication["machine"] == 62
            assert observed["rust_source_sha256"] == publication["rust_source_sha256"]
            if success:
                assert checked["report"]["ok"], checked
                assert result["snapshot_id"], result
            else:
                assert not checked["report"]["ok"] and result["code"] == "VerificationFailed", (checked, result)
                state = client.call("inspect_workspace", {"workspace_id": change["workspace_id"]})
                assert state["state"] == "open", state
            report = checked["report"]["report"]
            return {
                "pins": pins, "native_images": {"verify": observed, "commit": publication}, "pending": pending["report"]["status"],
                "pending_process": pending["report"]["process_status"], "verify_process": report["process_status"],
                "formal_status": report["formal_status"], "status": report["status"],
                "process_cases": report["process_cases"], "failures": checked["failures"],
                "primitive_boundaries": report.get("primitive_boundaries", []),
                "closed_gate": locked["code"], "process_gate": "published" if success else result["code"],
            }
    finally:
        stop_suite_daemon(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=lambda value: Path(value).resolve())
    parser.add_argument("server", type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    exact_server = digest(args.server.read_bytes())
    assert exact_server == PLAN["server_sha256"]
    baseline = PLAN["baseline"]
    root = args.checkout
    paths = (f"{BENCH}/{PLAN['case']}", PREVIOUS, f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
             f"{TESTS}/associated_operations_target.py", f"{TESTS}/c_import_target.py",
             f"{TESTS}/task_process_cases_target.py", "draft/build/server/mcp_client.py")
    pinned = {}
    for name in paths:
        original = subprocess.check_output(["git", "show", f"{baseline}:{name}"], cwd=root)
        assert (root / name).read_bytes() == original
        pinned[name] = digest(original)
    assert not subprocess.check_output(
        ["git", "diff", "--name-only", PLAN["server_source"], baseline, "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"], cwd=root)
    prior = {name: entry["canonicalBody"] for name, entry in json.loads((root / PREVIOUS).read_text()).items()}
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    from c_import_target import make_archive
    from mcp_e2e import shutdown_suite_daemons

    with TemporaryDirectory(prefix="pob006-process-gate-") as temporary:
        work = Path(temporary)
        archive = make_archive(work, "pob006_process_events", (HERE / "observer.c").read_text(), "-O2")
        archive_hash = digest(archive.read_bytes())
        rows = {}
        try:
            for route, claim in (("reference", "reference"), ("deferred", "reference"), ("deferred", "deferred")):
                # Remove the completed isolated catalog before starting the next process build.
                with TemporaryDirectory(prefix="candidate-", dir=work) as catalog:
                    rows[f"{route}/{claim}"] = gate(args.server, Path(catalog), route, claim, prior, archive)
        finally:
            shutdown_suite_daemons()
    record = {
        "baseline": baseline, "server": exact_server, "archive_sha256": archive_hash, "pinned": pinned,
        "tool_versions": {"python": sys.version.split()[0],
                          "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
                          "cc": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0]},
        "source": {name: digest((HERE / name).read_bytes()) for name in ("protocol.json", "bodies.json", "observer.c", "capture-rustc.py")},
        "rows": rows,
    }
    print(json.dumps(record, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
