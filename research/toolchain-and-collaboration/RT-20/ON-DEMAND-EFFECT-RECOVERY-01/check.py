"""Repair one rejected bound-provider dependency update and observe on-demand effects."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASELINE = (HERE / "baseline").read_text().strip()
BODIES = {name: body["canonicalBody"] for name, body in json.loads((HERE / "bodies.json").read_text()).items()}
OLD = runpy.run_path(str(HERE.parent / "BOUND-RECEIVER-EFFECT-MIGRATION-01" / "check.py"))
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
import mcp_e2e as mcp
import associated_operations_target as fixture
from atomic_builtins import publish
from c_import_target import binding, declaration, make_archive

PKG = OLD["CONSUMER"]
PROVIDER = OLD["PROVIDER"]


def apply(client, state, name, operations):
    return OLD["apply"](mcp, client, state, name, operations)


def request_version(old, new):
    return [{"op": "pin_dependency", "name": PROVIDER, "version": new, "expected_version": old}]


def observe(client, publication, identity):
    record = mcp.read_object(client, f"llmlang://snapshot/{publication['snapshot_id']}/object/functions/{identity}")
    return record["row"]["canonical_body"]


def author(client, builtin, first, archive):
    work = client.call("create_package", {"name": PKG, "language_version": fixture.EDITION})
    return apply(client, work, "baseline", [
        fixture.version("1"), fixture.PLAIN,
        {"op":"pin_dependency","name":"builtin","version":builtin["version"],"expected_version":None},
        *request_version(None, first["artifact"]["version"]),
        declaration("event_c", "rt20_mark", archive), *binding("event_c", target=True),
        fixture.function("worker", "async (demand: Bool) -> I64", BODIES["old_worker"]), *fixture.publish_as("worker"),
        fixture.function("sibling", "async () -> I64", OLD["BODIES"]["sibling"]), *fixture.publish_as("sibling"),
        fixture.function("main", "() -> ExitStatus", BODIES["entrypoint"]), *fixture.publish_as("main"),
    ])


def repair(client, baseline, edited, newer):
    scope = client.call("open_workspace", {"snapshot_id": baseline["snapshot_id"]})
    args = {"workspace_id": scope["workspace_id"]}
    original = client.call("inspect_workspace", args)
    switch = [fixture.version("2","1"), *request_version("1", newer["artifact"]["version"])]
    denied = OLD["apply"](mcp, client, scope, "only-repin", switch, accepts=False)
    assert denied["code"] == "ValidationFailed" and OLD["EXPECTED_THREAD_PATH"] in denied["message"]
    assert client.call("inspect_workspace", args) == original
    identifiers = edited["identities"]
    prior = mcp.read_object(client, f"llmlang://workspace/{scope['workspace_id']}/object/functions/{identifiers['worker']}")
    corrected = apply(client, scope, "rebind-and-stage-on-demand", [
        *switch, fixture.PLAIN,
        fixture.function("bound_host", "() -> I64", BODIES["new_host"]), *fixture.publish_as("bound_host"),
        fixture.function("worker", "async (demand: Bool) -> I64", BODIES["new_worker"], identifiers["plain"]),
        {"op":"bind","interface":identifiers["worker_api"],"implementation":mcp.local("worker"),
         "expected_implementation":identifiers["worker"]},
        {"op":"remove_object","table":"functions","identity":identifiers["worker"],
         "expected_hash":prior["content_hash"]},
    ])
    stale = client.call("commit_workspace", mcp.scope(scope), succeeds=False)
    assert stale["code"] == "StaleRevision", stale
    assert client.call("inspect_workspace", args)["revision"] == corrected["revision"] == 1
    return corrected, {"unchanged_on_refusal":True, "dependency_only":denied, "stale_commit":stale}


def native(binary, directory, packages, archive, expected):
    receipts = {}
    with mcp.server(binary, directory) as client:
        client.install_archives(archive)
        for original in packages:
            replay = client.call("import_package", {"path": original["package_path"]})
            assert replay["snapshot_id"] == original["snapshot_id"]
        for level in (0, 3):
            result = client.call("build_package", {"snapshot_id":packages[-1]["snapshot_id"],
                                 "target":"linux-x86_64","optimize":bool(level)})
            artifact = Path(result["artifact"])
            try:
                output = subprocess.run([artifact], capture_output=True, timeout=15)
                assert (output.returncode, output.stdout, output.stderr) == (*expected, b""), output
                receipts[str(level)] = {"exit":output.returncode, "markers":output.stdout.decode("ascii"),
                                        "artifact":OLD["file_hash"](artifact)}
            finally:
                artifact.unlink()
    return receipts


def main():
    binary = Path(os.environ["LLMLANG_SERVER_RESEARCH"])
    assert OLD["file_hash"](binary)["sha256"] == OLD["PROTOCOL"]["server_sha256"]
    assert not subprocess.check_output(["git","-C",ROOT,"diff","--name-only",
           OLD["PROTOCOL"]["server_source"],BASELINE,"--","draft/src/server","draft/src/library"])
    with TemporaryDirectory(prefix="rt20-on-demand-") as temp:
        root = Path(temp)
        archive = make_archive(root, "rt20_mark", (HERE / "mark.c").read_text(), "-O2")
        try:
            with mcp.server(binary, root/"author") as client:
                client.install_archives(archive)
                builtin = publish(client.call, host_threads=True, pinned_fiber=True, blocking_offload=True)
                first, second = OLD["providers"](mcp, fixture, client, builtin)
                original = author(client, builtin, first, archive)
                baseline, old_verdict = OLD["verify_commit"](mcp, client, original)
                amended, gates = repair(client, baseline, original, second)
                final, new_verdict = OLD["verify_commit"](mcp, client, amended)
                entry = original["identities"]["main"]
                assert observe(client, baseline, entry) == observe(client, final, entry)
                assert original["identities"]["worker"] != amended["identities"]["worker"]
                prior_edge = OLD["observe_call"](mcp, client, original, baseline, first, "worker")
                new_edge = OLD["observe_call"](mcp, client, amended, final, second, "bound_host")
                evidence = {"baseline":BASELINE,"gates":gates, "entry_retained":entry,
                            "old_edge":prior_edge, "new_edge":new_edge, "preview_status":[old_verdict, new_verdict],
                            "archive":OLD["file_hash"](archive),
                            "old":native(binary, root/"old", [builtin,first["artifact"],baseline], archive, (7,b"FT")),
                            "new":native(binary, root/"new", [builtin,second["artifact"],final], archive, (23,b"FTP"))}
        finally:
            mcp.shutdown_suite_daemons()
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
