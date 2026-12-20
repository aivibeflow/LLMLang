"""Measure exact bindings and native results for an admitted two-branch caller."""

import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {name: item["canonicalBody"] for name, item in json.loads((HERE / "bodies.json").read_bytes()).items()}
PROVIDER = "rt20_branch_provider"
CONSUMER = "rt20_branch_consumer"
RECORD = PROVIDER + ".Entry"
METHODS = ("read_left", "read_right")
NATIVE_TARGET = {"arch": "x86_64", "os": "linux"}
CHOOSER_SIGNATURE = "(choice: I64) -> I64"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))

import associated_operations_target as associated
import mcp_e2e as mcp


def git(*args):
    return subprocess.check_output(["git", "-C", ROOT, *args])


def bytes_record(path):
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def confirm_subjects(server):
    assert bytes_record(server)["sha256"] == PROTOCOL["server_sha256"]
    assert not git("diff", "--name-only", PROTOCOL["server_source"], PROTOCOL["baseline"], "--",
                   "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    for path, oid in PROTOCOL["inputs"].items():
        subject = f"{PROTOCOL['baseline']}:{path}"
        assert git("rev-parse", subject).decode().strip() == oid
        checked_path = ROOT / path
        if checked_path.is_file():
            assert git("cat-file", "blob", subject) == checked_path.read_bytes()


def table(snapshot, name):
    return json.loads((Path(snapshot["package_path"]) / (name + ".json")).read_bytes())


def edit(client, workspace, label, operations, *, accepts=True):
    request = mcp.apply_request(workspace["workspace_id"], workspace["revision"], label, operations)
    return client.call("apply_change_set", request, succeeds=accepts)


def publish(client, authored):
    request = mcp.scope(authored)
    verified = client.call("verify_workspace", request)
    report = verified["report"]
    assert report["ok"]
    saved = client.call("commit_workspace", request)
    return saved, report["report"]["status"]


def make_providers(client):
    workspace = client.call("create_package", {"name": PROVIDER, "language_version": associated.EDITION})
    record_type = associated.borrow(f"Structure<{RECORD}>", "shared")
    signature = f"safe (self: {record_type}) -> I64"
    first = edit(client, workspace, "two-exact-receiver-bindings", [
        associated.version("1"), associated.PLAIN,
        {"op": "put_structure", "id": "entry", "name": RECORD, "parents": [],
         "fields": [{"name": "value", "type": "I64"}], "copy_policy": "forbidden"},
        {"op": "bind_structure", "name": RECORD, "structure": mcp.local("entry"), "expected_structure": None},
        associated.function(METHODS[0], signature, BODIES["provider_left_v1"]),
        *associated.publish_as(METHODS[0], f"{RECORD}.{METHODS[0]}"),
        associated.function(METHODS[1], signature, BODIES["provider_right"]),
        *associated.publish_as(METHODS[1], f"{RECORD}.{METHODS[1]}"),
    ])
    old_snapshot, old_status = publish(client, first)
    opened = client.call("open_workspace", {"snapshot_id": old_snapshot["snapshot_id"]})
    second = edit(client, opened, "left-method-only-rebind", [
        associated.version("2", "1"),
        associated.function("left_new", signature, BODIES["provider_left_v2"], first["identities"]["plain"]),
        {"op": "bind", "interface": first["identities"]["read_left_api"], "implementation": mcp.local("left_new"),
         "expected_implementation": first["identities"][METHODS[0]]},
    ])
    new_snapshot, new_status = publish(client, second)
    return ((old_snapshot, old_status), (new_snapshot, new_status))


def make_consumer(client, provider):
    workspace = client.call("create_package", {"name": CONSUMER, "language_version": associated.EDITION})
    authored = edit(client, workspace, "closed-two-branch-bound-call", [
        associated.version(provider["version"]), associated.PLAIN,
        {"op": "pin_dependency", "name": PROVIDER, "version": provider["version"], "expected_version": None},
        associated.function("choose", CHOOSER_SIGNATURE, BODIES["caller"]) | NATIVE_TARGET,
        {"op": "put_interface", "id": "choose_api", "name": "choose", "public_contract": mcp.local("plain")},
        {"op": "bind", "interface": mcp.local("choose_api"), "implementation": mcp.local("choose"),
         "expected_implementation": None} | NATIVE_TARGET,
        {"op": "put_export", "interface": mcp.local("choose_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_rt20_branch_choose"}},
    ])
    saved, status = publish(client, authored)
    return authored, saved, status


def scope_controls(client, authored, current, next_provider):
    opened = client.call("open_workspace", {"snapshot_id": current["snapshot_id"]})
    args = {"workspace_id": opened["workspace_id"]}
    before = client.call("inspect_workspace", args)
    graph_before = client.call("inspect_spg", args)
    refusal = edit(client, opened, "joined-bound-method-value-control", [
        associated.function("joined", CHOOSER_SIGNATURE, BODIES["joined_control"], authored["identities"]["plain"])
        | NATIVE_TARGET,
    ], accepts=False)
    assert refusal["code"] == "ValidationFailed" and "call_bound requires a local bound method value" in refusal["message"]
    assert client.call("inspect_workspace", args) == before and client.call("inspect_spg", args) == graph_before
    repin_args = mcp.apply_request(opened["workspace_id"], 0, "dependency-only-bound-repin", [
        associated.version("2", "1"),
        {"op": "pin_dependency", "name": PROVIDER, "version": next_provider["version"], "expected_version": "1"},
    ])
    rpc = client.client.call_tool("apply_change_set", repin_args)
    response = rpc.get("structuredContent")
    if response is None:
        response = json.loads(rpc["content"][0]["text"])
    repin = {"revision_before": before["revision"]}
    if rpc.get("isError", False):
        assert client.call("inspect_workspace", args) == before and client.call("inspect_spg", args) == graph_before
        repin |= {"code": response["code"], "message": response["message"], "revision_after": 0,
                  "workspace_and_graph_unchanged": True}
    else:
        changed = client.call("inspect_spg", args)
        repin |= {"code": "accepted_edit_only", "revision_after": response["revision"],
                  "edges": changed["call_graph"]["edges"], "dependencies": changed["manifest"]["dependencies"]}
    return {"joined_value": {"code": refusal["code"], "message": refusal["message"],
                             "revision": before["revision"], "workspace_and_graph_unchanged": True},
            "dependency_only": repin}


def provider_rows(provider):
    version, = [row for row in table(provider, "versions") if row["version"] == provider["version"]]
    methods = {}
    bindings = table(provider, "bindings")
    interfaces = {row["name"]: row for row in table(provider, "interfaces")}
    functions = {row["implHash"]: row for row in table(provider, "functions")}
    signatures = {row["functionSignatureHash"]: row for row in table(provider, "function_signatures")}
    structure_bindings = [row for row in table(provider, "structure_bindings")
                          if row["versionHash"] == version["versionHash"]]
    rules = table(provider, "contract_rules")
    for method in METHODS:
        interface = interfaces[f"{RECORD}.{method}"]
        selected, = [row for row in bindings if row["versionHash"] == version["versionHash"]
                     and row["interfaceHash"] == interface["interfaceHash"]]
        implementation = functions[selected["implHash"]]
        identities = {implementation["providedContractHash"], interface["publicContractHash"]}
        contract_rows = [row for row in table(provider, "contracts") if row["contractHash"] in identities]
        methods[method] = {"interface": interface, "binding": selected, "function": implementation,
                           "signature": signatures[implementation["functionSignatureHash"]],
                           "contracts": contract_rows, "rules": [row for row in rules if row["contractHash"] in identities]}
    return {"snapshot": provider["snapshot_id"], "version": version, "methods": methods,
            "manifest": table(provider, "manifest"), "selected_structure_bindings": structure_bindings}


def consumer_rows(client, authored, saved):
    snapshot, caller = saved["snapshot_id"], authored["identities"]["choose"]
    resource = mcp.read_object(client, f"llmlang://snapshot/{snapshot}/object/functions/{caller}")
    graph = client.call("inspect_spg", {"snapshot_id": snapshot})["call_graph"]
    function, = [row for row in table(saved, "functions") if row["implHash"] == caller]
    signature, = [row for row in table(saved, "function_signatures")
                  if row["functionSignatureHash"] == function["functionSignatureHash"]]
    calls = [row for row in table(saved, "verification_obligations")
             if row["kind"] == "call_compatibility" and row["callerImplHash"] == caller]
    active = {row["obligationHash"] for row in calls}
    runs = [run for run in table(saved, "verification_runs") if run["obligationHash"] in active]
    return {
        "snapshot": snapshot, "version": saved["version"], "manifest": table(saved, "manifest"),
        "caller": function, "signature": signature, "resource_canonical_body": resource["row"]["canonical_body"],
        "resource_outgoing_ids": sorted({edge["uri"].rsplit("/", 1)[-1] for edge in resource["outgoing"]}),
        "obligations": calls, "call_specific_runs": runs, "graph_edges": graph["edges"],
    }


def native(executable, scratch, provider, consumer, optimize):
    level = 3 if optimize else 0
    root = scratch / "catalog"
    try:
        with mcp.server(executable, root) as client:
            for chosen in (provider, consumer):
                found = client.call("import_package", {"path": chosen["package_path"]})
                assert found["snapshot_id"] == chosen["snapshot_id"]
                assert found["verification_status"] == "unchecked"
            result = client.call("build_package", {
                "snapshot_id": consumer["snapshot_id"], "target": "linux-x86_64",
                "artifact_kind": "c_shared", "optimize": optimize,
            })
            subject = Path(result["artifact"])
            header = Path(result["header"])
            symbol = result["exports"][CONSUMER + ".choose"]
            assert symbol.isascii() and symbol.replace("_", "a").isalnum()
            binary = scratch / "probe"
            subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                            "-include", str(header), f"-DCHOOSE={symbol}", HERE / "observe.c",
                            str(subject), "-o", str(binary)], check=True, timeout=30)
            result_bytes = subprocess.check_output([str(binary)], timeout=15)
            return {"optimize": optimize, "artifact": bytes_record(subject), "header": bytes_record(header),
                    "symbol": symbol, "verification": result["verification_status"],
                    "native_rows": [list(map(int, row.split())) for row in result_bytes.decode().splitlines()]}
    finally:
        mcp.stop_suite_daemon(root)


def experiment(executable, scratch):
    try:
        with mcp.server(executable, scratch / "author") as client:
            providers = make_providers(client)
            old_authored, old_consumer, old_status = make_consumer(client, providers[0][0])
            before = consumer_rows(client, old_authored, old_consumer)
            controls = scope_controls(client, old_authored, old_consumer, providers[1][0])
            new_authored, new_consumer, new_status = make_consumer(client, providers[1][0])
            after = consumer_rows(client, new_authored, new_consumer)
            assert before == consumer_rows(client, old_authored, old_consumer)
        views = []
        for (provider, provider_status), (consumer, consumer_status, view) in zip(
            providers, ((old_consumer, old_status, before), (new_consumer, new_status, after)), strict=True,
        ):
            executions = []
            for mode in (False, True):
                with TemporaryDirectory(prefix="rt20-bound-native-", dir=scratch) as directory:
                    executions.append(native(executable, Path(directory), provider, consumer, mode))
            views.append({"provider": provider_rows(provider), "consumer": view, "native": executions,
                          "provider_verdict": provider_status, "consumer_verdict": consumer_status})
        return {"versions": views, "controls": controls, "prior_snapshot_rechecked": True}
    finally:
        mcp.shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    executable = args.server.resolve()
    confirm_subjects(executable)
    with TemporaryDirectory(prefix="rt20-branch-bound-") as directory:
        observations = experiment(executable, Path(directory))
    result = {"baseline": PROTOCOL["baseline"], "server_sha256": PROTOCOL["server_sha256"],
              "python": platform.python_version(),
              "cc": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0],
              "inputs": {"bodies_sha256": sha256((HERE / "bodies.json").read_bytes()).hexdigest(),
                         "observer_sha256": sha256((HERE / "observe.c").read_bytes()).hexdigest()},
              **observations}
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
