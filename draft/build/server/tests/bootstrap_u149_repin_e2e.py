"""Compare the bootstrap provider pins and exercise the source spelling gate."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile

from bootstrap_scalar_own_validator_e2e import observe_functions
from bootstrap_scalar_recursive_emitter_e2e import pins
from bootstrap_scalar_recursive_validator_e2e import VALIDATOR_PROJECTORS
from bootstrap_spg_framing_e2e import make_byte_observer
from bootstrap_u149_projector_gate_e2e import (
    COMPILER, PACKAGES, STDLIB_ARCHIVE, TARGET, invoke, obsolete_pin_closure,
)
from mcp_e2e import local, scope
from unified_duplicates_e2e import session


ARCHIVE_GIT = "c8298b23db9e15d996271d31e2bd8bbd71ef6526"


def archived_stdlib(table):
    path = f"draft/packages/stdlib/{table}.json"
    return json.loads(subprocess.check_output(
        ["git", "show", f"{ARCHIVE_GIT}:{path}"], cwd=PACKAGES.parent.parent,
    ))


def selected_interface(tables, name):
    interface, = (row for row in tables["interfaces"] if row["name"] == name)
    binding, = (row for row in tables["bindings"] if row["interfaceHash"] == interface["interfaceHash"])
    version, = (row for row in tables["versions"] if row["versionHash"] == binding["versionHash"])
    function, = (row for row in tables["functions"] if row["implHash"] == binding["implHash"])
    signature, = (row for row in tables["function_signatures"]
                  if row["functionSignatureHash"] == function["functionSignatureHash"])
    contracts = {interface["publicContractHash"], function["providedContractHash"]}
    return version, {
        "interface": interface, "binding_scope": [binding["arch"], binding["os"]],
        "function": function, "signature": signature,
        "contracts": {row["contractHash"]: row for row in tables["contracts"] if row["contractHash"] in contracts},
        "rules": {row["ruleHash"]: row for row in tables["contract_rules"] if row["contractHash"] in contracts},
    }


def compare_stdlib(client, imported, compiler, carriers):
    current = client.call("inspect_spg", {"snapshot_id": imported["snapshot_id"], "mode": "raw"})
    old_package = archived_stdlib("package")
    assert old_package["snapshot_id"] == STDLIB_ARCHIVE
    assert old_package["selection"]["version"] == "0.9.41"
    assert imported["version"] == "0.9.42"
    assert archived_stdlib("manifest")["dependencies"]["builtin"] == current["manifest"]["dependencies"]["builtin"]
    assert compiler["manifest"]["dependencies"]["stdlib"] == imported["version"]

    tables = ("interfaces", "bindings", "versions", "functions", "function_signatures", "contracts", "contract_rules")
    before = {table: archived_stdlib(table) for table in tables}
    after = {table: list(current["tables"][table].values()) for table in tables}
    names_by_interface = {row["interfaceHash"]: row["name"] for row in before["interfaces"]}
    names_by_impl = {row["implHash"]: names_by_interface[row["interfaceHash"]] for row in before["bindings"]}
    calls = [row for row in compiler["tables"]["verification_obligations"].values()
             if row["callerImplHash"] in carriers and row.get("calleeImplHash") in names_by_impl]
    assert len(calls) == 9 and {row["callerImplHash"] for row in calls} == set(carriers)
    names = {names_by_impl[row["calleeImplHash"]] for row in calls}
    assert names == {"stdlib.to_vec", "stdlib.extend_from_slice"}
    selected = {}
    for name in sorted(names):
        old_version, old = selected_interface(before, name)
        new_version, new = selected_interface(after, name)
        assert old_version["version"] == "0.9.41" and new_version["version"] == "0.9.42"
        assert old_version["versionHash"] != new_version["versionHash"]
        for field, original in old.items():
            assert new[field] == original, (name, field, original, new[field])
        assert new["binding_scope"] == ["", ""] and (new["function"]["arch"], new["function"]["os"]) == ("", "")
        selected[name] = new
    for row in calls:
        assert row["kind"] == "call_compatibility"
        callee = selected[names_by_impl[row["calleeImplHash"]]]
        assert row["callerRequiredContractHash"] == callee["interface"]["publicContractHash"]
    return {"selected": sorted(names), "call_compatibility_obligations": len(calls)}


def apply(client, workspace, key, operations, *, succeeds=True):
    return client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": key, "operations": operations,
    }, succeeds=succeeds)


def check_authoring(client, imports, graph):
    compiler = imports[COMPILER]
    implementation = VALIDATOR_PROJECTORS["row_projector"]
    row = graph["tables"]["functions"][implementation]
    signature = graph["tables"]["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
    body = row["canonicalBody"]
    declaration = {"op": "put_function", "id": "projector", "signature": signature,
                   "canonical_body": body, "arch": row["arch"], "os": row["os"],
                   "provided_contract": row["providedContractHash"]}
    historical = client.call("open_workspace", {"snapshot_id": compiler["snapshot_id"]})
    replay = apply(client, historical, "exact-projector", [declaration])
    assert replay["identities"]["projector"] == implementation
    links = body.replace(STDLIB_ARCHIVE, imports["stdlib"]["snapshot_id"])
    assert links != body and len(links) == len(body)
    metadata = apply(client, replay, "current-links", [{**declaration, "canonical_body": links}])
    assert metadata["identities"]["projector"] != implementation

    changed = links.replace("0 as Usize", "0 as USize", 1)
    assert links != changed and len(links) == len(changed)
    proposal = {**declaration, "canonical_body": changed}
    error = apply(client, metadata, "current-size-cast", [proposal], succeeds=False)
    assert error == {"code": "InvalidArguments", "message": "type is outside the LLMLang native source fragment"}
    assert client.call("inspect_workspace", {"workspace_id": metadata["workspace_id"]})["revision"] == metadata["revision"]

    unified = client.call("create_package", {"name": "u149_bootstrap_repin", "unified": True,
                                            "language_version": graph["manifest"]["language_version"]})
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    unified_error = apply(client, unified, "current-projector-signature", [
        plain, {**proposal, "provided_contract": local("plain")},
    ], succeeds=False)
    assert unified_error == {"code": "InvalidArguments", "message": "the unified profile does not admit the ByteVec type"}
    assert client.call("inspect_workspace", {"workspace_id": unified["workspace_id"]})["revision"] == unified["revision"]

    byte_view_signature = "(input: ByteSlice, start: Usize, token: ByteSlice) -> Usize"
    signature_id, = (key for key, candidate in graph["tables"]["function_signatures"].items()
                     if candidate["functionSignatureContent"] == byte_view_signature)
    view_row, = (candidate for candidate in graph["tables"]["functions"].values()
                 if candidate["functionSignatureHash"] == signature_id)
    view_error = apply(client, unified, "current-byte-view-signature", [plain, {
        **declaration, "id": "byte_view", "signature": byte_view_signature.replace("Usize", "USize"),
        "canonical_body": view_row["canonicalBody"], "provided_contract": local("plain"),
    }], succeeds=False)
    assert view_error == {"code": "InvalidArguments", "message": "the unified profile does not admit the ByteSlice type"}
    assert client.call("inspect_workspace", {"workspace_id": unified["workspace_id"]})["revision"] == unified["revision"]
    return {"historical_projector": implementation,
            "projector_with_current_metadata": metadata["identities"]["projector"],
            "cast_refusal": error["message"], "unified_refusal": unified_error["message"],
            "byte_view_refusal": view_error["message"]}


def rehearse_metadata_closure(client, imports, graph, closure):
    functions = graph["tables"]["functions"]
    signatures = graph["tables"]["function_signatures"]
    references = {key: {item for item in closure if item in functions[key]["canonicalBody"]}
                  for key in closure}
    replacements = {STDLIB_ARCHIVE: imports["stdlib"]["snapshot_id"]}
    workspace = client.call("open_workspace", {"snapshot_id": imports[COMPILER]["snapshot_id"]})
    remaining = set(closure)
    regenerated = {}
    while remaining:
        ready = sorted(key for key in remaining if not references[key] & remaining)
        assert ready, remaining
        operations = []
        for key in ready:
            row = functions[key]
            body = row["canonicalBody"]
            for source, target in replacements.items():
                body = body.replace(source, target)
            assert body != row["canonicalBody"] and STDLIB_ARCHIVE not in body
            assert all(item not in body for item in references[key])
            signature = signatures[row["functionSignatureHash"]]["functionSignatureContent"]
            operations.append({"op": "put_function", "id": key, "signature": signature,
                               "canonical_body": body, "provided_contract": row["providedContractHash"],
                               "arch": row["arch"], "os": row["os"]})
        workspace = apply(client, workspace, f"metadata-{len(regenerated)}", operations)
        for key in ready:
            regenerated[key] = replacements[key] = workspace["identities"][key]
            assert regenerated[key] != key
        remaining.difference_update(ready)

    operations = [{"op": "set_version", "version": "25", "expected_version": imports[COMPILER]["version"]}]
    for binding in graph["tables"]["bindings"].values():
        key = binding["implHash"]
        if key in regenerated:
            operations.append({"op": "bind", "interface": binding["interfaceHash"],
                               "expected_implementation": key, "implementation": regenerated[key],
                               "arch": binding["arch"], "os": binding["os"]})
    assert len(operations) == 2, operations
    workspace = apply(client, workspace, "metadata-bindings", operations)
    assert client.call("verify_workspace", scope(workspace))["report"]["ok"]
    published = client.call("commit_workspace", scope(workspace))
    built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                         "target": TARGET, "optimize": False})
    observer = make_byte_observer(client, imports["bootstrap_spg_framing"])
    original = pins(functions[VALIDATOR_PROJECTORS["row_projector"]])
    updated = (regenerated[original[0]], *original[1:])
    frame = observe_functions(observer, Path(published["package_path"]), {"projector": updated})["projector"]
    links = (imports["builtin"]["snapshot_id"], imports["stdlib"]["snapshot_id"])
    rust = invoke(built["artifact"], updated + links, frame, 0)
    assert re.search(rb"\bfn project_row\(", rust)
    invoke(built["artifact"], updated + (links[0], STDLIB_ARCHIVE), frame, 1)
    invoke(built["artifact"], original + links, frame, 1)
    return {"historical_spelling_rehearsal": published["snapshot_id"], "implementations": regenerated}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="llmlang-u149-repin-") as root:
        with session(args.server.resolve(strict=True), Path(root)) as client:
            imports = {name: client.call("import_package", {"path": str(PACKAGES / name)})
                       for name in ("builtin", "syscalls", "darwin_io", "stdlib", COMPILER, "bootstrap_spg_framing")}
            graph = client.call("inspect_spg", {"snapshot_id": imports[COMPILER]["snapshot_id"], "mode": "raw"})
            carriers, closure = obsolete_pin_closure(graph["tables"]["functions"])
            interfaces = compare_stdlib(client, imports["stdlib"], graph, carriers)
            authoring = check_authoring(client, imports, graph)
            result = {"stdlib": interfaces, "authoring": authoring}
            print(json.dumps(result, sort_keys=True), flush=True)
            print(json.dumps(rehearse_metadata_closure(client, imports, graph, closure), sort_keys=True))


if __name__ == "__main__":
    main()
