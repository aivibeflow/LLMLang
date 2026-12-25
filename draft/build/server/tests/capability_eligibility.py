"""Run the ADR-076 provider check over HTTP MCP with the unified-conformance server."""

from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import apply_request, local, scope
from unified_duplicates_e2e import session


def check(executable, root):
    with session(executable, root) as client:
        workspace = client.call("create_package", {
            "name": "eligible", "unified": True, "language_version": "2.5.8.1.1",
        })
        target = {"arch": "x86_64", "os": "linux"}
        signature = "() -> I32"
        staged = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "wide", [
            {"op": "put_contract", "id": "limit", "rules": [
                {"kind": "only_features", "allowed_features": ["lang.type.i64"]},
                {"kind": "ensures", "predicate": "result == 7"},
            ]},
            {"op": "put_function", "id": "value", "signature": signature,
             "canonical_body": "{ let n = 7i64; if n == 7i64 { return 7i32; } else { return 0i32; } }",
             "provided_contract": local("limit")},
            {"op": "put_interface", "id": "api", "name": "eligible.value",
             "signature": signature, "public_contract": local("limit")},
            {"op": "bind", "interface": local("api"), "implementation": local("value"),
             "expected_implementation": None, **target},
        ]))
        verified = client.call("verify_workspace", scope(staged))
        publication = client.call("commit_workspace", scope(staged))
        selection = {"package_name": "eligible"}
        request = {"scope": selection, "parameters": [], "runtime_profile": "auto",
                   "target": "linux-x86_64"}
        tool = "find_functions_by_parameter_types"
        assert client.call(tool, dict(request, only_features=[]))["matches"] == []
        for bad in [{"only_features": ["lang.type.I64"]}, {"runtime_profile": "independent"},
                    {"target": "macos-aarch64"}]:
            client.call(tool, {**request, **bad}, succeeds=False)
        answer = client.call(tool, dict(request, only_features=["lang.type.i64"]))
        match, = answer["matches"]
        assert match["binding_version"] == publication["version_hash"], answer
        assert match["eligibility"]["required_features"] == ["lang.type.i64"], answer
        row, = staged["function_features"]
        key = row["impl_hash"] + ":" + row["analysis_context_digest"]
        lookup = client.call("inspect_spg", {**selection, "table": "function_features", "key": key})
        assert lookup["tables"]["function_features"][key] == row
        build = {**selection, "target": request["target"]}
        inputs = client.call("build_package", build)["build_inputs"]
        assert inputs["feature_contexts"] == verified["dependency_upgrade"]["feature_contexts"]
        client.call("build_package", dict(build, expected_build_inputs=inputs))
        inputs["capability_graph_digest"] = "0" * 64
        rejected = client.call("build_package", dict(build, expected_build_inputs=inputs), succeeds=False)
        assert rejected["code"] == "MissingDependency", rejected

        index = Path(publication["package_path"]) / "function_features.pb"
        original = index.read_bytes()
        try:
            index.write_bytes(original + b"stale")
            stale = client.call(tool, request, succeeds=False)
            assert "function feature index" in stale["message"], stale
        finally:
            index.write_bytes(original)
        assert client.call(tool, dict(request, only_features=["lang.type.i64"])) == answer

        # A candidate with an admissible feature set can still fail its
        # behavioral proof. The other binding in that scope stays eligible.
        mixed = client.call("create_package", {
            "name": "mixed", "unified": True, "language_version": "2.5.8.1.1",
        })
        ops = [{"op": "put_contract", "id": "goal", "rules": [
            {"kind": "ensures", "predicate": "result == 7"},
        ]}]
        for name, value in [("correct", 7), ("wrong", 3)]:
            api = name + "_api"
            ops.extend([
                {"op": "put_function", "id": name, "signature": signature,
                 "canonical_body": f"{{ return {value}i32; }}", "provided_contract": local("goal")},
                {"op": "put_interface", "id": api, "name": f"mixed.{name}",
                 "signature": signature, "public_contract": local("goal")},
                {"op": "bind", "interface": local(api), "implementation": local(name),
                 "expected_implementation": None, **target},
            ])
        mixed = client.call("apply_change_set", apply_request(mixed["workspace_id"], 0, "mixed", ops))
        candidates = client.call(tool, dict(request, scope=scope(mixed), only_features=[]))
        assert [row["interface_name"] for row in candidates["matches"]] == ["mixed.correct"], candidates

        entry = client.call("create_package", {
            "name": "executable", "unified": True, "language_version": "2.5.8.1.1",
        })
        entry = client.call("apply_change_set", apply_request(entry["workspace_id"], 0, "entry", [
            {"op": "put_structure", "id": "state", "name": "executable.State", "parents": [],
             "copy_policy": "copyable", "fields": [{"name": "n", "type": "U64"}]},
            {"op": "put_static_variable", "id": "slot", "name": "counter",
             "structure": local("state"), "canonical_initializer": "State { n: 12 }"},
            {"op": "put_contract", "id": "limit", "rules": [
                {"kind": "only_features", "allowed_features": ["lang.static.package", "lang.type.u64"]},
            ]},
            {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
             "canonical_body": "{ return 7i32; }", "provided_contract": local("limit"), **target},
            {"op": "put_interface", "id": "api", "name": "executable.main",
             "signature": "() -> ExitStatus", "public_contract": local("limit")},
            {"op": "bind", "interface": local("api"), "implementation": local("main"),
             "expected_implementation": None, **target},
            {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
        ]))
        report = client.call("verify_workspace", scope(entry))
        assert report["report"]["ok"], report
        client.call("commit_workspace", scope(entry))
        build = {"package_name": "executable", "target": "linux-x86_64"}
        built = client.call("build_package", build)
        assert built["build_inputs"]["feature_contexts"] == report["dependency_upgrade"]["feature_contexts"]
        assert subprocess.run([built["artifact"]], timeout=10).returncode == 7
        refused = client.call("build_package", dict(build, runtime_profile="independent"), succeeds=False)
        assert refused["code"] == "UnsupportedProfile", refused


if __name__ == "__main__":
    with TemporaryDirectory() as state:
        check(Path(sys.argv[1]).resolve(), Path(state))
