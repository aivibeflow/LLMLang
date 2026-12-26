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
from unified_parameter_discovery import check_sums, sums
from unified_rebind import check_contract_rebind
from unified_stdlib_byte_sequence_e2e import clean_git_package

SEARCH = "find_functions_by_parameter_types"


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

    def call(self, name, arguments, *, succeeds=True, malformed=False):
        wire = json.loads(json.dumps(arguments))
        if malformed:
            assert not succeeds and not self.inputs[name].is_valid(wire), (name, wire)
        else:
            self.inputs[name].validate(wire)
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
        if not succeeds:
            assert not validator.is_valid({k: v for k, v in value.items() if k != "code"})
        if succeeds and name in ("import_package", "build_package"):
            assert value["verification_status"] == "unchecked"
            assert not validator.is_valid(dict(value, verification_status="VERIFIED"))
            assert not validator.is_valid({k: v for k, v in value.items() if k != "verification_status"})
        if succeeds and name == "build_package":
            assert not validator.is_valid(dict(value, exports={"invalid": None}))
            assert not validator.is_valid({k: v for k, v in value.items() if k != "exports"})
            if "build_inputs" in value:
                assert not validator.is_valid({k: v for k, v in value.items() if k != "resolved_dependencies"})
        if succeeds and name in ("open_workspace", "create_package", "inspect_workspace", "apply_change_set"):
            assert not validator.is_valid(dict(value, state="invalid"))
            assert not validator.is_valid({k: v for k, v in value.items() if k != "version"})
            if value["exports"]:
                assert not validator.is_valid(dict(value, exports=[dict(value["exports"][0], impl_hash="bad")]))
        if succeeds and name == "apply_change_set":
            assert not validator.is_valid(dict(value, identities={"bad": None}))
            if value.get("function_features"):
                row = value["function_features"][0]
                assert not validator.is_valid(dict(value, function_features=[dict(row, impl_hash="bad")]))
        report = value if succeeds else value.get("verification", {})
        if succeeds and name == "verify_workspace":
            assert not validator.is_valid(dict(value, run_ids=["bad"]))
            if value["report"]["report"].get("identities"):
                broken = deepcopy(value)
                identity = next(iter(broken["report"]["report"]["identities"].values()))
                del identity["provided_contract_hash"]
                assert not validator.is_valid(broken)
        if succeeds and name == "inspect_spg" and value.get("call_graph", {}).get("edges"):
            broken = deepcopy(value)
            broken["call_graph"]["edges"][0]["required_contract_hash"] = "bad"
            assert not validator.is_valid(broken)
        if succeeds and name == SEARCH:
            for row in value["matches"]:
                if "eligibility" in row:
                    bad = dict(row["eligibility"], verification_context_hash="bad")
                    assert not validator.is_valid({"matches": [dict(row, eligibility=bad)]})
        if "cache_stats" in report:
            broken = deepcopy(value)
            response = broken if succeeds else broken["verification"]
            del response["cache_stats"]["verdicts"]["hits"]
            assert not validator.is_valid(broken)
            del response["cache_stats"]
            assert not validator.is_valid(broken)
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
    with TemporaryDirectory() as work:
        archive = make_archive(Path(work), slot["library"], "int triple(int n) { return n * 3; }")
        connection.install_archives(archive)
    candidate = {"target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": False}
    checked = client.call("verify_workspace", dict(scope(staged), native_candidate=candidate))
    assert checked["native_candidate"]["status"] == "INPUTS_CHECKED"
    assert checked["native_candidate"]["foreign_assumptions"] == "ASSUMED"
    published = publish(client, staged)
    assert published["imports"] == {"receipt_math:static_library_only": None}
    request = {"package_name": published["package_name"], "target": "linux-x86_64", "artifact_kind": "c_shared"}
    built = client.call("build_package", request)
    assert built["build_inputs"] == checked["native_candidate"]["build_inputs"]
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
    assert view["call_graph"]["edges"]
    assert view["version_hash"] == current["version_hash"] and view["imports"] == current["imports"]
    matches = client.call("find_functions_by_parameter_types", {
        "scope": selection, "parameters": [],
    })["matches"]
    assert any(row.get("interface_name") == "unified_provider.value" for row in matches), matches

    for tool, args in (("open_workspace", selection), ("inspect_spg", selection),
                       ("build_package", {**selection, "target": "linux-x86_64"})):
        mixed = {**args, "snapshot_id": consumer["version_hash"]}
        client.call(tool, mixed, succeeds=False, malformed=True)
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


def check_recovery(server, root, store, stored, published):
    selection = {"package_name": published["package_name"]}
    pins = {k: published[k] for k in ("version_hash", "imports")}
    request = {"scope": selection, "parameters": []}
    with session(server, root, store) as connection:
        c = SchemaClient(connection)
        imported = c.call("import_package", {"path": str(stored)})
        assert all(imported[k] == v for k, v in pins.items())
        view = c.call("inspect_spg", {**selection, "include_record_graph": True})
        assert all(view[k] == v for k, v in pins.items()) and view["record_graph"]
        rows = c.call(SEARCH, request)["matches"]
        assert rows and all(r["version_hash"] == pins["version_hash"] for r in rows)
        page = c.call(SEARCH, dict(request, limit=1))
        assert page["matches"] == rows[:1]
        ws = c.call("open_workspace", selection)
    with session(server, root, store) as connection:
        c = SchemaClient(connection)
        assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]}) == ws
        assert c.call("inspect_spg", {**selection, "include_record_graph": True}) == view
        assert c.call(SEARCH, dict(request, cursor=page["next_cursor"]))["matches"] == rows[1:]
        assert c.call(SEARCH, dict(request, scope=scope(ws)))["matches"]
        c.call(SEARCH, dict(request, cursor="stale"), succeeds=False)
        stale = scope(ws, ws["revision"] + 1)
        for tool, args in (
            ("apply_change_set", dict(stale, idempotency_key="stale", operations=[
                {"op": "put_contract", "id": "plain", "rules": []}])),
            ("verify_workspace", stale), ("commit_workspace", stale), (SEARCH, dict(request, scope=stale)),
        ):
            assert c.call(tool, args, succeeds=False)["code"] == "StaleRevision"
        for tool, args in (
            ("import_package", dict(path=str(stored), expected_current=None)),
            ("open_workspace", {"package_name": None}),
            ("verify_workspace", dict(scope(ws), native_candidate=None)),
            ("commit_workspace", dict(scope(ws), run_process_cases=None)),
            ("build_package", dict(selection, target="linux-x86_64", pinned_heavy_loop=None)),
            ("inspect_spg", dict(selection, table=None)),
            ("inspect_spg", dict(selection, key=None, table="functions")),
            ("inspect_spg", dict(selection, include_record_graph=True, table="functions")),
            ("inspect_spg", dict(selection, include_record_graph=True, mode="inline")),
            (SEARCH, dict(request, cursor=None)), (SEARCH, dict(request, only_features=[])),
            (SEARCH, dict(request, runtime_profile="auto")),
        ):
            c.call(tool, args, succeeds=False, malformed=True)
        functions = c.call("inspect_spg", dict(selection, table="functions", mode="inline"))
        assert set(functions["tables"]["functions"]) == set(view["tables"]["functions"])
        assert {row["impl_hash"] for row in rows} <= set(functions["tables"]["functions"])
        dump = c.validators["inspect_spg", True]
        assert not dump.is_valid({k: v for k, v in view.items() if k != "imports"})
        assert not dump.is_valid(dict(view, revision=0))
        search = c.validators[SEARCH, True]
        public, = [r for r in rows if "interface_hash" in r]
        private, = [r for r in rows if "interface_hash" not in r]
        assert private["impl_hash"] == public["impl_hash"]
        for field in ("version_hash", "interface_hash", "function_signature_hash", "impl_hash", "contract_hash"):
            assert not search.is_valid({"matches": [dict(public, **{field: "bad"})]})
            assert not search.is_valid({"matches": [{k: v for k, v in public.items() if k != field}]})
        assert not search.is_valid({"matches": [dict(private, interface_hash=None)]})
        verified = c.call("verify_workspace", scope(ws))
        assert verified["report"]["ok"]
        runs = c.call("inspect_spg", {"workspace_id": ws["workspace_id"], "table": "verification_runs"})
        assert set(verified["run_ids"]) <= runs["tables"]["verification_runs"].keys()
        built = c.call("build_package", dict(selection, target="linux-x86_64",
                       expected_version_hash=pins["version_hash"], expected_imports=pins["imports"]))
        assert Path(built["artifact"]).is_file() and built["version_hash"] == pins["version_hash"]


def exercise(binary, store="file"):
    with TemporaryDirectory() as root:
        builtin = Path(__file__).resolve().parents[3] / "packages/profiles/linux-framing/builtin"
        check_recovery(binary, Path(root), store, builtin, {
            "package_name": "builtin", "imports": {},
            "version_hash": "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc",
        })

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
            stored = clean_git_package(Path(source) / "recovery", unlabeled)
            unlabeled = dict(unlabeled, package_path=str(stored))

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
            _, ids = sums(client)
            check_sums(client, ids)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    args = parser.parse_args()
    exercise(args.binary.resolve(), args.state_store)
    print("Unified HTTP MCP schemas and prompts passed.")
