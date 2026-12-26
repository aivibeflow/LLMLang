"""Replay bound receiver caller changes after an authorized blocking provider rebind."""

import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = {name: row["canonicalBody"] for name, row in json.loads((HERE / "bodies.json").read_text()).items()}
PROVIDER = "rt20_bound_provider"
CONSUMER = "rt20_bound_consumer"
ENTRY = PROVIDER + ".Entry"
EXPECTED_THREAD_PATH = ENTRY.replace(".", "::") + "::read -> " + PROVIDER + "::join_worker -> builtin::thread_join_i64"


def file_hash(path):
    """Read the exact executable or evidence identity."""
    with path.open("rb") as handle:
        return {"sha256": file_digest(handle, "sha256").hexdigest(), "bytes": path.stat().st_size}


def check_inputs(checkout, server):
    """Pin current ordinary execution, declaration helpers and hosted builtin fixture."""
    assert file_hash(server)["sha256"] == PROTOCOL["server_sha256"]
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only",
                                        PROTOCOL["server_source"], PROTOCOL["baseline"], "--",
                                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    harness = "draft/build/server/tests"
    dependencies = [f"{harness}/{name}.py" for name in ("associated_operations_target", "mcp_e2e", "mcp_test_daemon")]
    dependencies += ["draft/build/server/mcp_client.py", "draft/build/server/atomic_builtins.py",
                     "draft/src/server/native_methods.rs"]
    hashes = {}
    for path in dependencies:
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{PROTOCOL['baseline']}:{path}"])
        assert raw == (checkout / path).read_bytes()
        hashes[path] = sha256(raw).hexdigest()
    sys.path.insert(0, str(checkout / harness))
    return hashes


def apply(mcp, client, state, key, ops, *, accepts=True):
    """Use ordinary optimistic revisions and return the exact authoring response."""
    return client.call("apply_change_set", mcp.apply_request(state["workspace_id"], state["revision"], key, ops),
                       succeeds=accepts)


def verify_commit(mcp, client, edit):
    """Observe normal preview and publication without manufacturing proof rows."""
    request = mcp.scope(edit)
    verification = client.call("verify_workspace", request)
    assert verification["report"]["ok"], verification
    report = verification["report"]["report"]
    saved = client.call("commit_workspace", request)
    return saved, report["status"]


def providers(mcp, fixture, client, builtin):
    """Publish a genuine compatible method rebind whose transitive effect changes."""
    workspace = client.call("create_package", {"name": PROVIDER, "language_version": fixture.EDITION})
    receiver = fixture.borrow(f"Structure<{ENTRY}>", "shared")
    signature = f"safe (self: {receiver}) -> I64"
    old = apply(mcp, client, workspace, "author-read", [
        fixture.version("1"), fixture.PLAIN,
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "put_structure", "id": "entry", "name": ENTRY, "parents": [], "copy_policy": "forbidden",
         "fields": [{"name": "value", "type": "I64"}]},
        {"op": "bind_structure", "name": ENTRY, "structure": mcp.local("entry"), "expected_structure": None},
        fixture.function("read", signature, BODIES["direct_read"]), *fixture.publish_as("read", ENTRY + ".read"),
    ])
    first, first_status = verify_commit(mcp, client, old)
    old_ids = old["identities"]
    opened = client.call("open_workspace", {"snapshot_id": first["snapshot_id"]})
    new = apply(mcp, client, opened, "approved-method-rebind", [
        fixture.version("2", "1"), fixture.function("join_worker", "() -> I64", BODIES["join_worker"], old_ids["plain"]),
        *fixture.publish_as("join_worker", contract=old_ids["plain"]),
        fixture.function("revised_read", signature, BODIES["host_read"], old_ids["plain"]),
        {"op": "bind", "interface": old_ids["read_api"], "implementation": mcp.local("revised_read"),
         "expected_implementation": old_ids["read"]},
    ])
    second, second_status = verify_commit(mcp, client, new)
    result = []
    for published, status, expected_id in (
        (first, first_status, old_ids["read"]), (second, second_status, new["identities"]["revised_read"]),
    ):
        directory = Path(published["package_path"])
        exported = json.loads((directory / "bindings.json").read_text())
        selected, = [row for row in exported if row["interfaceHash"] == old_ids["read_api"]]
        assert selected["implHash"] == expected_id
        result.append({"artifact": published, "interface": old_ids["read_api"], "callee": expected_id,
                       "record": old_ids["entry"], "required": old_ids["plain"], "verification": status})
    assert result[0]["callee"] != result[1]["callee"] and first["snapshot_id"] != second["snapshot_id"]
    return result


def author_consumer(mcp, fixture, client, builtin, dependency, *, offload):
    """Create an ordinary consumer with either local execution or explicit work delegation."""
    workspace = client.call("create_package", {"name": CONSUMER, "language_version": fixture.EDITION})
    worker_body = BODIES["offloaded_observation"] if offload else BODIES["bound_observation"]
    staged = []
    if offload:
        staged = [fixture.function("bound_host", "() -> I64", BODIES["bound_observation"]),
                  *fixture.publish_as("bound_host")]
    return apply(mcp, client, workspace, "author-consumer", [
        fixture.version(dependency["version"]), fixture.PLAIN,
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "pin_dependency", "name": PROVIDER, "version": dependency["version"], "expected_version": None},
        *staged,
        fixture.function("worker", "async () -> I64", worker_body), *fixture.publish_as("worker"),
        fixture.function("sibling", "async () -> I64", BODIES["sibling"]), *fixture.publish_as("sibling"),
        fixture.function("main", "() -> ExitStatus", BODIES["entrypoint"]), *fixture.publish_as("main"),
    ])


def repin_refusal(mcp, fixture, client, previous, changed):
    """Test the actual dependency-only rebind and preserve the previous revision."""
    opened = client.call("open_workspace", {"snapshot_id": previous["snapshot_id"]})
    args = {"workspace_id": opened["workspace_id"]}
    before = client.call("inspect_workspace", args)
    error = apply(mcp, client, opened, "dependency-only-repin", [
        fixture.version("2", "1"),
        {"op": "pin_dependency", "name": PROVIDER, "version": changed["version"], "expected_version": "1"},
    ], accepts=False)
    after = client.call("inspect_workspace", args)
    assert after == before
    assert "thread_block" in error["message"] and EXPECTED_THREAD_PATH in error["message"], error
    return {"workspace_revision_unchanged": after == before, "closure_change_requested": ["1", "2"],
            "revision": before["revision"], "code": error["code"], "effect_path": EXPECTED_THREAD_PATH,
            "detailed_message": error["message"]}


def observe_call(mcp, client, edit, package, selected, label):
    """Join independently read provider binds to actual ordinary graph and obligations."""
    actual_caller = edit["identities"][label]
    snapshot = package["snapshot_id"]
    resource = f"llmlang://snapshot/{snapshot}/object/functions/{actual_caller}"
    node = mcp.read_object(client, resource)
    outgoing = sorted({edge["uri"].rsplit("/", 1)[-1] for edge in node["outgoing"]})
    assert selected["callee"] in outgoing and selected["required"] in outgoing
    root = Path(package["package_path"])
    manifest = json.loads((root / "manifest.json").read_text())
    assert manifest["dependencies"][PROVIDER] == selected["artifact"]["version"]
    obligations = json.loads((root / "verification_obligations.json").read_text())
    key = "call_compatibility"
    rows = [row for row in obligations if row["kind"] == key and row["callerImplHash"] == actual_caller
            and row["calleeImplHash"] == selected["callee"]]
    call, = rows
    assert call["callerRequiredContractHash"] == selected["required"]
    exact_runs = mcp.published_verification_runs(root)
    states = sorted(run["status"] for run, obligation in exact_runs if obligation["obligationHash"] == call["obligationHash"])
    return {"exact_caller": actual_caller, "resolved_resource_outgoing": outgoing, "required": selected["required"],
            "exact_provider_version": manifest["dependencies"][PROVIDER], "bound_body": node["row"]["canonical_body"],
            "selected_obligation": call, "call_run_statuses": states}


def native(mcp, executable, root, packages, expected):
    """Re-import genuine exact dependencies in a fresh daemon and run the matched executable."""
    with mcp.server(executable, root) as client:
        for saved in packages:
            found = client.call("import_package", {"path": saved["package_path"]})
            assert found["snapshot_id"] == saved["snapshot_id"] and found["verification_status"] == "unchecked"
        built = client.call("build_package", {"snapshot_id": packages[-1]["snapshot_id"],
                                            "target": "linux-x86_64", "optimize": True})
        artifact = Path(built["artifact"])
        assert built["verification_status"] == "unchecked"
        executed = subprocess.run([artifact], check=False, timeout=15, capture_output=True)
        assert executed.returncode == expected and not executed.stdout and not executed.stderr, executed
        output = {"artifact": file_hash(artifact), "exit_code": executed.returncode,
                  "build_verification": built["verification_status"]}
        artifact.unlink()
    return output


def run(executable, scratch):
    """Execute both real provider versions and the retained and corrected caller scenarios."""
    import mcp_e2e as mcp
    import associated_operations_target as fixture
    from atomic_builtins import publish

    try:
        with mcp.server(executable, scratch / "author") as client:
            builtin = publish(client.call, host_threads=True, pinned_fiber=True, blocking_offload=True)
            first, second = providers(mcp, fixture, client, builtin)
            obsolete = author_consumer(mcp, fixture, client, builtin, first["artifact"], offload=False)
            old, old_status = verify_commit(mcp, client, obsolete)
            blocked = repin_refusal(mcp, fixture, client, old, second["artifact"])
            corrected = author_consumer(mcp, fixture, client, builtin, second["artifact"], offload=True)
            edited, new_status = verify_commit(mcp, client, corrected)
            scope = ((first, obsolete, old, old_status, "worker", 7),
                     (second, corrected, edited, new_status, "bound_host", 23))
            observed = []
            for selected, authored, package, status, local_role, expected in scope:
                call = observe_call(mcp, client, authored, package, selected, local_role)
                item = {"provider": {key: value for key, value in selected.items() if key != "artifact"},
                        "provider_snapshot": selected["artifact"]["snapshot_id"], "consumer_snapshot": package["snapshot_id"],
                        "verification_status": status, "selected_call": call}
                native_root = scratch / ("native-" + str(expected))
                item["native"] = native(mcp, executable, native_root, (builtin, selected["artifact"], package), expected)
                mcp.stop_suite_daemon(native_root)
                observed.append(item)
            assert observed[0]["selected_call"]["bound_body"] == observed[1]["selected_call"]["bound_body"]
            assert observed[0]["selected_call"]["exact_caller"] != observed[1]["selected_call"]["exact_caller"]
            blocked["prior_snapshot_still_exact"] = observe_call(mcp, client, obsolete, old, first, "worker") == observed[0]["selected_call"]
            assert blocked["prior_snapshot_still_exact"]
        return {"accepted": observed, "refused_dependency_repin": blocked}
    finally:
        mcp.shutdown_suite_daemons()


def main():
    """Check the baseline and archive raw ordinary call and runtime observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    exact = args.server.resolve()
    files = check_inputs(args.checkout.resolve(), exact)
    with TemporaryDirectory(prefix="llmlang-bound-caller-") as directory:
        result = run(exact, Path(directory))
    print(json.dumps({"baseline": PROTOCOL["baseline"], "server_sha256": PROTOCOL["server_sha256"],
                      "python": platform.python_version(), "input_sha256": files, **result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
