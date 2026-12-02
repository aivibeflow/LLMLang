"""Check static invariants across exact composed structure revisions via MCP."""

from mcp_e2e import apply_request, local, scope


def invariant(name, path, comparison, mode="static"):
    return {
        "op": "put_state_contract", "id": name, "kind": "structure",
        "state_signature": {"compatibility": mode, "roles": [{"name": "self", "shape": {
            "fields": [{"path": path, "type": "I64"}],
        }}]},
        "rules": [{
            "kind": "invariant", "check_boundary": "operation_exit",
            "predicate": {
                "op": "binary", "operator": comparison,
                "left": {"op": "field", "role": "self", "path": path, "state": "current"},
                "right": {"op": "int", "value": 0},
            },
        }],
    }


def check_state_composition(client):
    for relation, comparison, mode, expected in (
        ("parent", "ge", "static", "VERIFIED"),
        ("parent", "lt", "static", "REJECTED"),
        ("embedded", "ge", "static", "VERIFIED"),
        ("embedded", "lt", "static", "REJECTED"),
        ("embedded", "lt", "runtime", None),
    ):
        package = f"composed_{relation}_{comparison}_{mode}"
        workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
        if relation == "parent":
            parents = [{"name": "part", "struct_impl_hash": local("base")}]
            fields = []
        else:
            parents = []
            fields = [{"name": "part", "type": {"struct_impl_hash": local("base")}}]
        authored = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], "compose-structure", [
                {"op": "set_version", "version": "1", "expected_version": None},
                invariant("base_rules", ["amount"], "ge"),
                invariant("outer_rules", ["part", "amount"], comparison, mode),
                {"op": "put_structure", "id": "base", "name": f"{package}.Base",
                 "copy_policy": "copyable", "parents": [], "fields": [{"name": "amount", "type": "I64"}],
                 "contract_hash": local("base_rules")},
                {"op": "put_structure", "id": "outer", "name": f"{package}.Outer",
                 "copy_policy": "copyable", "parents": parents, "fields": fields,
                 "contract_hash": local("outer_rules")},
            ],
        ))
        ids = authored["identities"]
        first = client.call("verify_workspace", scope(authored))
        second = client.call("verify_workspace", scope(authored))
        first_report = first["report"]["report"]
        report = second["report"]["report"]
        individual = {entry["contract_hash"]: entry for entry in report["state_compatibility_checks"]}
        assert individual[ids["base_rules"]]["status"] == "VERIFIED", report
        assert individual[ids["outer_rules"]]["status"] == (
            "VERIFIED" if mode == "static" else "DEFERRED"
        ), report
        checks = report["state_composition_checks"]
        assert checks == first_report["state_composition_checks"], report
        # The static component jobs are verified on the second request. Only
        # verified composition can contribute an additional cache hit.
        assert report["reused_state_checks"] == (2 if mode == "static" else 1) + (expected == "VERIFIED"), report
        if expected is None:
            assert not checks, checks
        else:
            check, = checks
            assert check["status"] == expected and check["struct_impl_hash"] == ids["outer"], check
            provenance = {
                (tuple(rule["component_path"]), rule["struct_impl_hash"], rule["contract_hash"])
                for rule in check.get("conflicts", check["rules"])
            }
            assert provenance == {
                ((), ids["outer"], ids["outer_rules"]),
                (("part",), ids["base"], ids["base_rules"]),
            }, check
            if expected == "VERIFIED":
                assert check["witness"]["part"]["amount"] >= 0, check

        with_export = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], authored["revision"], "add-export", [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "zero", "signature": "() -> I64",
                 "canonical_body": "{ return 0; }", "provided_contract": local("plain")},
                {"op": "put_interface", "id": "public", "name": "zero", "public_contract": local("plain")},
                {"op": "bind", "interface": local("public"), "implementation": local("zero"),
                 "expected_implementation": None},
            ],
        ))
        if expected == "REJECTED":
            failure, = second["failures"]
            assert failure["kind"] == "incompatible-structure-invariants", failure
            assert failure["evidence"] == check, failure
            refused = client.call("commit_workspace", scope(with_export), succeeds=False)
            assert refused["code"] == "VerificationFailed", refused
            assert refused["verification"]["failures"] == [failure], refused
        else:
            assert second["report"]["ok"] and not second["failures"], second
            assert client.call("commit_workspace", scope(with_export))["snapshot_id"]
