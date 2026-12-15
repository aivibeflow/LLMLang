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
        assert row["candidate_snapshot_id"] == provider["snapshot_id"]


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
    snapshot = publish(client, staged)["snapshot_id"]
    with TemporaryDirectory() as work:
        archive = make_archive(Path(work), slot["library"], "int triple(int n) { return n * 3; }")
        connection.install_archives(archive)
    request = {"snapshot_id": snapshot, "target": "linux-x86_64", "artifact_kind": "c_shared"}
    built = client.call("build_package", request)
    row, = built["native_resolutions"]
    assert built["verification_context"]["foreign_assumptions"] == "ASSUMED"
    assert row["owners"] == {"receipt_owner": snapshot}
    assert row["impl_hash"] == staged["identities"]["foreign"]
    assert row["assumed_contract_hash"] == staged["identities"]["plain"]
    client.call("build_package", {**request, "expected_native_resolutions": [row]})
    changed = {**row, "identity": "ab" * 32}
    result = client.call("build_package", {
        **request, "expected_native_resolutions": [changed],
    }, succeeds=False)
    assert result["code"] == "MissingDependency"


def exercise(binary):
    with TemporaryDirectory() as source, TemporaryDirectory() as destination:
        with session(binary, Path(source)) as connection:
            client = SchemaClient(connection)
            check_stricter_contract(client)
            provider, consumer = author(client)
            check_rejected_requirement(client, provider)
            staged = apply(client, create(client, "label_free"), "entry",
                           {"op": "put_contract", "id": "plain", "rules": []},
                           *entry("label_free", "one", "() -> I32", "{ return 1i32; }", local("plain")))
            unlabeled = publish(client, staged)
            assert unlabeled["version"] is None

        with session(binary, Path(destination)) as connection:
            client = SchemaClient(connection)
            missing = client.call("import_package", {"path": consumer["package_path"]}, succeeds=False)
            gate = missing["verification"]["dependency_upgrade"]
            assert not gate["ok"] and gate["failures"][0]["package_slot"] == "unified_provider"
            for package in (provider, consumer, unlabeled):
                imported = client.call("import_package", {"path": package["package_path"]})
                assert imported["snapshot_id"] == package["snapshot_id"]
            assert imported["version"] is None
            assert {"name": "label_free", "version": None, "snapshot_id": unlabeled["snapshot_id"]} in (
                client.call("inspect_spg", {})["packages"]
            )
            request = {"snapshot_id": consumer["snapshot_id"], "target": "linux-x86_64"}
            built = client.call("build_package", request)
            client.call("build_package", {
                **request, "expected_dependencies": built["resolved_dependencies"],
                "expected_native_resolutions": built.get("native_resolutions", []),
            })
            check_native_receipt(client, connection)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    exercise(parser.parse_args().binary.resolve())
    print("Unified HTTP MCP schemas and prompts passed.")
