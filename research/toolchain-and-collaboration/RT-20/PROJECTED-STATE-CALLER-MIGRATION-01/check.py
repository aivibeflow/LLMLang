"""Compare ordinary stateful caller migrations at exact provider and owner pins."""

import argparse
from collections import Counter
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = {name: row["canonicalBody"] for name, row in json.loads((HERE / "bodies.json").read_text()).items()}
PROVIDER = "state_migrate_provider"
CONSUMER = "state_migrate_consumer"
LOWER = ["left", "base", "lower"]
UPPER = ["left", "base", "upper"]
RULE_PATH = ["left", "base"]
EXPECTED_ROLES = {
    ("observation", None): 3, ("write", 1): 2, ("write", 2): 2, ("operation_exit", None): 3,
}


def identify(path):
    """Observe the exact identity of a local artifact."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def pin(checkout, server):
    """Check prepared server and maintained exact authoring helpers."""
    assert identify(server)["sha256"] == PROTOCOL["server_sha256"]
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only",
                                        PROTOCOL["server_source"], PROTOCOL["baseline"], "--",
                                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    harness = "draft/build/server/tests"
    dependencies = [f"{harness}/{name}.py" for name in ("state_exclusive_call_target", "state_mutation_target",
                    "associated_operations_target", "mcp_e2e", "mcp_test_daemon")]
    dependencies.append("draft/build/server/mcp_client.py")
    hashes = {}
    for path in dependencies:
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{PROTOCOL['baseline']}:{path}"])
        assert raw == (checkout / path).read_bytes()
        hashes[path] = sha256(raw).hexdigest()
    sys.path.insert(0, str(checkout / harness))
    return hashes


def change(mcp, client, workspace, reason, operations):
    """Apply exact ordinary optimistic authoring operations."""
    request = mcp.apply_request(workspace["workspace_id"], workspace["revision"], reason, operations)
    return client.call("apply_change_set", request)


def provider(mcp, state, client, case):
    """Publish one exact provider version with a registered leaf state contract."""
    workspace = client.call("create_package", {"name": PROVIDER, "language_version": state.EDITION})
    requirement = state.local("rules")
    leaf = f"{PROVIDER}.Leaf"
    signature = f"(self: {state.borrow(f'Structure<{leaf}>', 'exclusive')}) -> Unit"
    expected = state.projected_state_rule
    i64 = lambda value: {"op": "int", "value": value}
    authored = change(mcp, client, workspace, "provider", [
        state.version(case["version"]), state.PLAIN,
        state.projected_state_contract([["lower"], ["upper"]], [
            expected("invariant", "operation_exit", state.binary("and",
                state.binary("ge", state.field("lower"), i64(0)),
                state.binary("le", state.field("lower"), state.field("upper")))),
            expected("invariant", "write", state.binary("le", state.field("upper"), i64(case["maximum_upper"]))),
            expected("transition", "operation_exit", state.binary("le", state.field("upper", "before"),
                                                                   state.field("upper", "after"))),
        ]),
        *state.projected_record("leaf", leaf, [("lower", "I64"), ("upper", "I64")], contract=requirement),
        state.function("advance", signature, BODIES["provider_" + case["version"]]), *state.bind("advance"),
    ])
    scoped = mcp.scope(authored)
    checks = client.call("verify_workspace", scoped)["report"]
    assert checks["ok"] and checks["report"]["status"] == "VERIFIED", checks
    accepted = client.call("commit_workspace", scoped)
    ids = authored["identities"]
    uri = f"llmlang://snapshot/{accepted['snapshot_id']}/object/structures/{ids['leaf']}"
    record = mcp.read_object(client, uri)["row"]
    assert record["contract_hash"] == ids["rules"]
    return {"author_ids": ids, "publication": accepted, "type_hash": record["type_hash"],
            "signature": signature, "version": case["version"], "write_values": case["writes"]}


def candidate(mcp, state, client, scope, selected):
    """Select the exact dependency, state scopes and function call in an ordinary new version."""
    owner = f"{CONSUMER}.Owner"
    branch = f"{CONSUMER}.Branch"
    owned = f"Structure<{owner}>"
    signature = f"(self: {state.borrow(owned, 'exclusive')}) -> Unit"
    ids = selected["author_ids"]
    body = BODIES["projected_call"].replace("CALLEE", ids["advance"]).replace("REQUIRED", ids["plain"])
    workspace = client.call("create_package", {"name": CONSUMER, "language_version": state.EDITION})
    operations = [
        state.version(scope["consumer"]), state.PLAIN,
        {"op": "pin_dependency", "name": PROVIDER, "version": selected["version"], "expected_version": None},
        state.projected_state_contract([LOWER, UPPER], [
            state.projected_state_rule("invariant", "write", state.binary(
                "le", {**state.field("lower"), "path": LOWER}, {"op": "int", "value": scope["owner_lower_limit"]})),
            state.projected_state_rule("transition", "operation_exit", state.binary("le",
                {**state.field("lower", "before"), "path": LOWER}, {**state.field("lower", "after"), "path": LOWER})),
        ]),
        *state.projected_record("branch", branch, [("base", {"struct_impl_hash": ids["leaf"]})]),
        *state.projected_record("owner", owner, [("reserve", "I64")],
                                parents=[{"name": "left", "struct_impl_hash": state.local("branch")}],
                                contract=state.local("rules")),
        state.function("make", f"() -> {owned}", BODIES["construct_owner"]), *state.bind("make"),
        state.function("update", signature, body), *state.bind("update"),
    ]
    return change(mcp, client, workspace, "compose-selected-provider", operations), body


def selected_mutation(report, edited, provider_ids):
    """Independently compare every reported scope, role, exact call and written field."""
    ids = edited["identities"]
    rows = [row for row in report["state_mutation_checks"] if row["implementation_hash"] == ids["update"]]
    counts = Counter((row["check_boundary"], row.get("callee_step")) for row in rows)
    assert counts == EXPECTED_ROLES, rows
    projection = [{"name": "left", "struct_impl_hash": ids["branch"]},
                  {"name": "base", "struct_impl_hash": provider_ids["leaf"]}]
    expected_scopes = {
        (): (ids["owner"], ids["rules"]),
        tuple(RULE_PATH): (provider_ids["leaf"], provider_ids["rules"]),
    }
    for row in rows:
        position = tuple(row["component_path"])
        assert (row["struct_impl_hash"], row["contract_hash"]) == expected_scopes[position]
        assert row["root_struct_impl_hash"] == ids["owner"]
        assert row["callee_impl_hash"] == provider_ids["advance"]
        assert row["required_contract_hash"] == provider_ids["plain"]
        assert row["component_projection"] == projection and row["step"] == 1
        boundary = row["check_boundary"]
        wanted = ([] if boundary == "observation"
                  else [[UPPER, LOWER][row["callee_step"] - 1]] if boundary == "write"
                  else [UPPER, LOWER])
        assert row["writes"] == wanted
    return sorted(rows, key=lambda row: (row["check_boundary"], row.get("callee_step", 0), row["rule_hash"]))


def verified_history(mcp, published, ids, checks, provider_ids):
    """Join actual package rows to all selected caller-state rules."""
    pairs = mcp.published_verification_runs(published["package_path"])
    candidates = [(run, obligation) for run, obligation in pairs
                  if obligation["kind"] == "structure_contract_check" and obligation["callerImplHash"] == ids["update"]]
    assert all(run["status"] == "VERIFIED" for run, _ in candidates)
    per_rule = {obligation["obligationHash"]: obligation for _, obligation in candidates}
    assert len(per_rule) == len(checks) and len({row["verificationContextHash"] for row in per_rule.values()}) == len(checks)
    assert {row["structImplHash"] for row in per_rule.values()} == {check["struct_impl_hash"] for check in checks}
    export = Path(published["package_path"]) / "verification_obligations.json"
    store = json.loads(export.read_text())
    call, = [row for row in store if row["kind"] == "call_compatibility"
             and row["callerImplHash"] == ids["update"]]
    assert call["calleeImplHash"] == provider_ids["advance"]
    assert call["callerRequiredContractHash"] == provider_ids["plain"]
    outcomes = sorted(run["status"] for run, subject in pairs if subject["obligationHash"] == call["obligationHash"])
    manifest = json.loads((Path(published["package_path"]) / "manifest.json").read_text())
    context = {"language_version": manifest["language_version"],
               "language_component_registry_digest": manifest.get("language_component_registry_digest"),
               "caller_provided_contract_hash": ids["plain"], "callee_provided_contract_hash": provider_ids["plain"],
               "dependencies": manifest["dependencies"]}
    return sorted(per_rule.values(), key=lambda row: row["obligationHash"]), {
        "subject": call, "run_statuses": outcomes, "context_fields": context,
    }


def compare_case(mcp, state, client, scope, selected):
    """Separate ordinary retained-rule refusal from the accepted migration."""
    authored, body = candidate(mcp, state, client, scope, selected)
    ids = authored["identities"]
    arguments = mcp.scope(authored)
    result = client.call("verify_workspace", arguments)
    report = result["report"]["report"]
    expected = scope["expected"]
    assert report["status"] == expected, result
    checks = selected_mutation(report, authored, selected["author_ids"])
    accepts = expected == "VERIFIED"
    saved = client.call("commit_workspace", arguments, succeeds=accepts)
    if accepts:
        assert all(row["status"] == "VERIFIED" for row in checks)
        records, call_subject = verified_history(mcp, saved, ids, checks, selected["author_ids"])
        manifest = json.loads((Path(saved["package_path"]) / "manifest.json").read_text())
        assert manifest["dependencies"] == {PROVIDER: selected["version"]}
        publication = saved
        failure = None
    else:
        assert saved["code"] == "VerificationFailed" and "snapshot_id" not in saved
        matching_failure, = result["failures"]
        assert saved["verification"]["failures"] == result["failures"]
        evidence = matching_failure["evidence"]
        assert evidence in checks and evidence["check_boundary"] == "write" and evidence["callee_step"] == 2
        assert evidence["component_path"] == [] and evidence["contract_hash"] == ids["rules"]
        assert evidence["after"]["left.base.lower"] == selected["write_values"][1] > scope["owner_lower_limit"]
        assert evidence["before"]["left.base.upper"] == evidence["after"]["left.base.upper"] == selected["write_values"][0]
        records = []
        call_subject = None
        failure = matching_failure
        publication = None
    return {"ids": ids, "caller_body": body, "provider": selected["version"], "state_checks": checks,
            "status": expected, "publication_status": "published" if accepts else saved["code"],
            "published_obligations": records, "ordinary_call_subject": call_subject,
            "failure": failure}, publication


def native(mcp, server, rustc, directory, provider_publication, consumer_publication, values):
    """Reimport exact inputs and separately link an ordinary native caller probe."""
    with mcp.server(server, directory / "catalog") as client:
        for artifact in (provider_publication, consumer_publication):
            restored = client.call("import_package", {"path": artifact["package_path"]})
            assert restored["snapshot_id"] == artifact["snapshot_id"] and restored["verification_status"] == "unchecked"
        snapshot = consumer_publication["snapshot_id"]
        build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64", "optimize": True})
        make, update = (build["exports"][f"{CONSUMER}.{name}"] for name in ("make", "update"))
        archive = Path(build["artifact"])
        probe = directory / "probe.rs"
        executable = directory / "probe"
        probe.write_text(f"""fn main() {{
    let mut owner = llmlang_native::{make}();
    println!("{{}},{{}},{{}}", owner.left.base.lower, owner.left.base.upper, owner.reserve);
    llmlang_native::{update}(&mut owner);
    println!("{{}},{{}},{{}}", owner.left.base.lower, owner.left.base.upper, owner.reserve);
}}
""")
        subprocess.run([rustc, "--edition=2021", "-C", "opt-level=3", probe,
                        "--extern", f"llmlang_native={archive}", "-o", executable], check=True)
        rows = [[int(value) for value in row.split(",")] for row in subprocess.check_output([executable], text=True).splitlines()]
        assert rows == [[0, 0, 7], [values[1], values[0], 7]]
        evidence = {"snapshot": snapshot, "outputs": rows, "archive": identify(archive),
                    "linked_probe": identify(executable)}
        executable.unlink()
        archive.unlink()
        return evidence


def run(server, rustc, scratch):
    """Exercise two providers and three ordinary consumer revisions."""
    import mcp_e2e as mcp
    import state_exclusive_call_target as state

    try:
        with mcp.server(server, scratch / "author") as client:
            available = {row["version"]: provider(mcp, state, client, row) for row in PROTOCOL["provider_versions"]}
            first, second = [available[version] for version in ("1", "2")]
            assert first["type_hash"] == second["type_hash"] and first["signature"] == second["signature"]
            assert first["author_ids"]["rules"] != second["author_ids"]["rules"]
            assert first["author_ids"]["leaf"] != second["author_ids"]["leaf"]
            assert first["author_ids"]["advance"] != second["author_ids"]["advance"]
            assert first["author_ids"]["plain"] == second["author_ids"]["plain"]
            rows = []
            for scope in PROTOCOL["cases"]:
                selected = available[scope["provider"]]
                data, published = compare_case(mcp, state, client, scope, selected)
                rows.append(data | {"name": scope["name"]})
                if published is not None:
                    with TemporaryDirectory(prefix="native-", dir=scratch) as directory:
                        data["native"] = native(mcp, server, rustc, Path(directory), selected["publication"], published,
                                                selected["write_values"])
                        mcp.stop_suite_daemon(Path(directory) / "catalog")
                    rows[-1]["native"] = data["native"]
            prior, refused, migrated = rows
            assert prior["ids"]["rules"] == refused["ids"]["rules"] != migrated["ids"]["rules"]
            assert prior["ids"]["update"] != migrated["ids"]["update"]
            assert prior["caller_body"] != migrated["caller_body"] == refused["caller_body"]
            assert {row["obligationHash"] for row in prior["published_obligations"]}.isdisjoint(
                row["obligationHash"] for row in migrated["published_obligations"])
        return rows, {version: {key: value for key, value in row.items() if key != "publication"}
                      | {"snapshot": row["publication"]["snapshot_id"]} for version, row in available.items()}
    finally:
        mcp.shutdown_suite_daemons()


def main():
    """Run the retained provider/consumer replay and store exact observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--rustc", type=Path, required=True)
    args = parser.parse_args()
    server, rustc = args.server.resolve(), args.rustc.resolve()
    hashes = pin(args.checkout.resolve(), server)
    with TemporaryDirectory(prefix="llmlang-state-caller-migration-") as directory:
        cases, providers = run(server, rustc, Path(directory))
    print(json.dumps({"baseline": PROTOCOL["baseline"], "server_sha256": PROTOCOL["server_sha256"],
                      "runner_sha256": identify(Path(__file__))["sha256"], "python": platform.python_version(),
                      "rustc_sha256": identify(rustc)["sha256"], "input_sha256": hashes,
                      "cases": cases, "providers": providers}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
