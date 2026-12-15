"""Check the conformance daemon's HTTP MCP responses against tools/list (jsonschema 4)."""

import argparse
from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from jsonschema import Draft202012Validator

from c_import_target import make_archive
from mcp_e2e import local, scope
from unified_cycle_e2e import apply, author, entry, publish
from unified_duplicates_e2e import check_stricter_contract, create, session
from unified_rebind import check_contract_rebind


class SchemaClient:
    def __init__(self, connection):
        self.transport = connection.client
        self.validators = {}
        self.inputs = {}
        for tool in connection.request("tools/list")["tools"]:
            Draft202012Validator.check_schema(tool["inputSchema"])
            self.inputs[tool["name"]] = Draft202012Validator(tool["inputSchema"])
            schema = tool["outputSchema"]
            Draft202012Validator.check_schema(schema)
            error = {"$defs": schema["$defs"], "$ref": "#/$defs/ToolError"}
            self.validators[tool["name"], True] = Draft202012Validator(schema)
            self.validators[tool["name"], False] = Draft202012Validator(error)
        assert "prompts" in self.transport.server["capabilities"]
        prompts = connection.request("prompts/list")["prompts"]
        assert {item["name"] for item in prompts} == {
            "publish_package", "upgrade_dependency", "reuse_function",
        }
        for item in prompts:
            prompt = connection.request("prompts/get", name=item["name"])
            assert "2.5.8.1.1" in prompt["messages"][0]["content"]["text"]

    def call(self, name, arguments, *, succeeds=True):
        self.inputs[name].validate(json.loads(json.dumps(arguments)))
        result = self.transport.call_tool(name, arguments)
        assert result.get("isError", False) == (not succeeds), (name, result)
        value = json.loads(result["content"][0]["text"])
        if succeeds:
            assert value == result["structuredContent"]
        else:
            assert "structuredContent" not in result
            assert value == result["_meta"]["llmlang/toolError"]
        validator = self.validators[name, succeeds]
        validator.validate(value)
        # Catch schemas that only check that proof rows are JSON objects.
        if succeeds and value.get("dependency_upgrade", {}).get("checks"):
            broken = deepcopy(value)
            del broken["dependency_upgrade"]["checks"][0]["verification_context_hash"]
            assert not validator.is_valid(broken), name
        return value


def check_rejected_requirement(client, provider):
    name = "consumer_strict"
    staged = apply(
        client, create(client, name), "require",
        {"op": "put_import", "library": "unified_provider", "type": "native_package",
         "version": provider["version_hash"]},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_contract", "id": "strict",
         "rules": [{"kind": "ensures", "predicate": "result >= 3"}]},
        {"op": "put_interface", "id": "api", "name": "unified_provider.value",
         "signature": "() -> I32", "public_contract": local("strict")},
    )
    caller = apply(client, staged, "caller",
                   *entry(name, "run", "() -> ExitStatus", "{ return unified_provider::value(); }",
                          staged["identities"]["plain"]))
    preview = client.call("verify_workspace", scope(caller))
    assert not preview["report"]["ok"]
    error = client.call("commit_workspace", scope(caller), succeeds=False)
    assert error["code"] == "VerificationFailed"
    for result in (preview, error["verification"]):
        row = result["dependency_upgrade"]["failures"][0]
        assert row["obligation"] == "caller_contract_refinement"
        assert row["required_contract_hash"] == staged["identities"]["strict"]
        assert row["candidate_version"] == provider["version_hash"]
        assert row["candidate_imports"] == provider["imports"]
        assert "candidate_snapshot_id" not in row


def check_native_receipt(client, connection):
    slot = {"library": "receipt_math", "type": "static_library_only"}
    signature = "(value: I32) -> I32"
    staged = apply(
        client, create(client, "receipt_owner"), "declare",
        {"op": "put_import", **slot},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "foreign", "signature": signature,
         "canonical_body": {"foreign": {**slot, "symbol": "triple", "callingConvention": "C"}},
         "provided_contract": local("plain")},
        {"op": "put_interface", "id": "api", "name": "receipt_owner.foreign",
         "signature": signature, "public_contract": local("plain")},
        {"op": "bind", "interface": local("api"), "implementation": local("foreign"),
         "expected_implementation": None, "arch": "x86_64", "os": "linux"},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_triple"}},
    )
    published = publish(client, staged)
    assert published["imports"] == {"receipt_math:static_library_only": None}
    with TemporaryDirectory() as work:
        archive = make_archive(Path(work), slot["library"], "int triple(int n) { return n * 3; }")
        connection.install_archives(archive)
    request = {"package_name": published["package_name"], "target": "linux-x86_64", "artifact_kind": "c_shared"}
    built = client.call("build_package", request)
    row, = built["native_resolutions"]
    assert built["build_inputs"]["native_resolutions"] == [row]
    client.call("build_package", {**request, "expected_build_inputs": built["build_inputs"]})
    assert built["verification_context"]["foreign_assumptions"] == "ASSUMED"
    assert row["owners"] == {"receipt_owner": published["version_hash"]}
    assert row["impl_hash"] == staged["identities"]["foreign"]
    assert row["assumed_contract_hash"] == staged["identities"]["plain"]
    client.call("build_package", {**request, "expected_native_resolutions": [row]})
    changed = {**row, "identity": "ab" * 32}
    result = client.call("build_package", {
        **request, "expected_native_resolutions": [changed],
    }, succeeds=False)
    assert result["code"] == "MissingDependency"


def check_publication(client, consumer, provider):
    selection = {"package_name": consumer["package_name"]}
    current = {key: consumer[key] for key in ("version_hash", "imports")}
    assert current["imports"] == {"unified_provider:native_package": provider["version_hash"]}
    request = {"path": consumer["package_path"], "expected_current": current}
    stale = client.call("import_package", {
        **request, "expected_current": {**current, "imports": {}},
    }, succeeds=False)
    assert stale["code"] == "Conflict", stale
    assert client.call("import_package", request)["imports"] == current["imports"]

    # The original selector continues to open a historical workspace base,
    # even when a current publication uses exactly the same package name.
    historical = client.call("create_package", {
        "name": selection["package_name"], "language_version": "2.5.8.1.1",
    })
    legacy = client.call("open_workspace", {"snapshot_id": historical["base_snapshot"]})
    assert legacy["base_snapshot"] == historical["base_snapshot"] and "package_name" not in legacy
    workspace = client.call("open_workspace", selection)
    inspected = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    for result in (workspace, inspected):
        assert result["package_name"] == consumer["package_name"]
        assert not {"snapshot_id", "base_snapshot"} & result.keys()
    view = client.call("inspect_spg", selection)
    assert view["version_hash"] == current["version_hash"] and view["imports"] == current["imports"]
    matches = client.call("find_functions_by_parameter_types", {
        "scope": selection, "parameters": [],
    })["matches"]
    assert any(row.get("interface_name") == "unified_provider.value" for row in matches), matches

    for tool, args in (("open_workspace", selection), ("inspect_spg", selection),
                       ("build_package", {**selection, "target": "linux-x86_64"})):
        mixed = {**args, "snapshot_id": consumer["version_hash"]}
        assert not client.inputs[tool].is_valid(mixed)
        assert client.transport.call_tool(tool, mixed)["isError"]
        wrong_scope = {"snapshot_id": "unified:" + consumer["package_name"]}
        client.call(tool, {**wrong_scope, **({"target": args["target"]} if "target" in args else {})},
                    succeeds=False)

    request = {**selection, "target": "linux-x86_64"}
    built = client.call("build_package", request)
    assert "snapshot_id" not in built and all(built[key] == value for key, value in current.items())
    inputs = built["build_inputs"]
    assert all(inputs[key] == built[key] for key in (*request, *current, "resolved_dependencies"))
    assert inputs["native_resolutions"] == []
    assert inputs["bindings"] and "snapshot_id" not in json.dumps(inputs)
    exact = {**request, "expected_build_inputs": inputs}
    assert client.call("build_package", exact)["build_inputs"] == inputs
    forged = deepcopy(exact)
    forged["expected_build_inputs"]["bindings"][0]["impl_hash"] = "e" * 64
    for changed in ({**exact, "optimize": not inputs["optimize"]}, forged):
        error = client.call("build_package", changed, succeeds=False)
        assert error["code"] == "MissingDependency", error

    # Both the request and response schemas must describe every input.
    schema = client.inputs["build_package"]
    assert not schema.is_valid({"snapshot_id": historical["base_snapshot"], "target": request["target"],
                                "expected_build_inputs": inputs})
    partial = deepcopy(inputs)
    del partial["generated_source_sha256"]
    extra = {**inputs, "unexpected": True}
    malformed = deepcopy(inputs)
    del malformed["bindings"][0]["interface_hash"]
    for invalid in (partial, extra, malformed):
        assert not schema.is_valid({**request, "expected_build_inputs": invalid})
        assert not client.validators["build_package", True].is_valid({**built, "build_inputs": invalid})
    assert not client.validators["build_package", True].is_valid({
        key: value for key, value in built.items() if key != "build_inputs"
    })

    replay = {
        **request, "expected_version_hash": built["version_hash"], "expected_imports": built["imports"],
        "expected_dependencies": built["resolved_dependencies"],
        "expected_native_resolutions": built.get("native_resolutions", []),
    }
    client.call("build_package", replay)
    for change in ({"expected_version_hash": "f" * 64}, {"expected_imports": {}},
                   {"expected_dependencies": []},
                   {"expected_dependencies": [{**built["resolved_dependencies"][0],
                                               "imports": {"extra:shared_library_first": None}}]}):
        error = client.call("build_package", {**replay, **change}, succeeds=False)
        assert error["code"] == "MissingDependency", error


def exercise(binary, store="file"):
    with TemporaryDirectory() as source, TemporaryDirectory() as destination:
        with session(binary, Path(source), store) as connection:
            client = SchemaClient(connection)
            check_stricter_contract(client)
            provider, consumer = author(client)
            check_rejected_requirement(client, provider)
            staged = apply(client, create(client, "label_free"), "entry",
                           {"op": "put_contract", "id": "plain", "rules": []},
                           *entry("label_free", "one", "() -> I32", "{ return 1i32; }", local("plain")))
            unlabeled = publish(client, staged)
            assert unlabeled["version"] is None

        with session(binary, Path(destination), store) as connection:
            client = SchemaClient(connection)
            missing = client.call("import_package", {"path": consumer["package_path"]}, succeeds=False)
            gate = missing["verification"]["dependency_upgrade"]
            assert not gate["ok"] and gate["failures"][0]["package_slot"] == "unified_provider"
            for package in (provider, consumer, unlabeled):
                imported = client.call("import_package", {"path": package["package_path"]})
                assert all(imported[key] == package[key] for key in ("package_name", "version_hash", "imports"))
            assert imported["version"] is None
            assert {"name": "label_free", "version": None, "version_hash": unlabeled["version_hash"], "imports": {}} in (
                client.call("inspect_spg", {})["packages"]
            )
            check_publication(client, consumer, provider)
            check_contract_rebind(client)
            check_native_receipt(client, connection)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    args = parser.parse_args()
    exercise(args.binary.resolve(), args.state_store)
    print("Unified HTTP MCP schemas and prompts passed.")
