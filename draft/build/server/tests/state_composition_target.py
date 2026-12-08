"""Check static invariants across exact composed structure revisions via MCP."""

import json
import os
import subprocess

from associated_operations_target import EDITION, PLAIN, borrow, function, publish_as, version
from mcp_e2e import (
    apply_request, local, published_verification_runs, read_object, scope, server, unique_version,
)
import run_timing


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


def check_composed_constructor(executable, root):
    # The author and import blocks share the suite catalog.
    with server(executable, root) as client:
        dependency = client.call("create_package", {"name": "constructor_part", "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(
            dependency["workspace_id"], 0, "part", [
                version("1"), PLAIN,
                invariant("part_rules", ["amount"], "ge"),
                {"op": "put_structure", "id": "part", "name": "constructor_part.Part",
                 "copy_policy": "copyable", "parents": [], "fields": [{"name": "amount", "type": "I64"}],
                 "contract_hash": local("part_rules")},
                {"op": "bind_structure", "name": "constructor_part.Part", "structure": local("part"),
                 "expected_structure": None},
                {"op": "put_structure", "id": "part_pair", "name": "constructor_part.PartPair", "parents": [],
                 "copy_policy": "copyable", "contract_hash": local("part_rules"),
                 "fields": [{"name": field, "type": "I64"} for field in ("amount", "reserve")]},
                {"op": "bind_structure", "name": "constructor_part.PartPair", "structure": local("part_pair"),
                 "expected_structure": None},
                {"op": "put_structure", "id": "branch", "name": "constructor_part.Branch",
                 "copy_policy": "copyable", "parents": [{"name": "base", "struct_impl_hash": local("part")}],
                 "fields": []},
                {"op": "bind_structure", "name": "constructor_part.Branch", "structure": local("branch"),
                 "expected_structure": None},
                {"op": "put_structure", "id": "embedded_branch", "name": "constructor_part.EmbeddedBranch",
                 "copy_policy": "copyable", "parents": [],
                 "fields": [{"name": "base", "type": {"struct_impl_hash": local("part")}}]},
                {"op": "bind_structure", "name": "constructor_part.EmbeddedBranch",
                 "structure": local("embedded_branch"), "expected_structure": None},
                {"op": "put_structure", "id": "apex", "name": "constructor_part.Apex",
                 "copy_policy": "copyable", "parents": [{"name": "branch", "struct_impl_hash": local("branch")}],
                 "fields": []},
                {"op": "bind_structure", "name": "constructor_part.Apex", "structure": local("apex"),
                 "expected_structure": None},
                function("marker", "() -> I64", "{ return 0; }"), *publish_as("marker"),
                function("set_one", f"(self: {borrow('Structure<constructor_part.Part>', 'exclusive')}) -> Unit",
                         "{ self.amount = 1i64; }"), *publish_as("set_one"),
            ],
        ))
        imported = client.call("commit_workspace", scope(edited))
        part = edited["identities"]["part"]
        part_pair = edited["identities"]["part_pair"]
        part_rules = edited["identities"]["part_rules"]
        branch = edited["identities"]["branch"]
        embedded_branch = edited["identities"]["embedded_branch"]
        apex = edited["identities"]["apex"]
        set_one = edited["identities"]["set_one"]
        required = edited["identities"]["plain"]
        parent_call = f'let part = &mut self.left; call("{set_one}", "{required}", part)'
        published = []

        for variant, left, right, update, status, expected_path in (
            ("exact", "2i64", "0i64", None, "VERIFIED", None),
            ("component", "-1i64", "0i64", None, "REJECTED", ["left"]),
            ("enclosing", "2i64", "1i64", None, "REJECTED", []),
            ("computed", "1i64 + 1i64", "0i64", None, "UNSUPPORTED", None),
            ("updated", "0i64", "0i64", "self.left.amount = 1i64", "VERIFIED", None),
            ("update_component", "0i64", "0i64", "self.left.amount = -1i64", "REJECTED", ["left"]),
            ("update_enclosing", "0i64", "0i64", "self.right.amount = 1i64", "REJECTED", []),
            ("update_computed", "0i64", "0i64", "self.left.amount = 1i64 + 1i64", "UNSUPPORTED", None),
            ("update_transition", "0i64", "0i64", "self.left.amount = 1i64", "VERIFIED", None),
            ("update_transition_rejected", "0i64", "0i64", "self.left.amount = 0i64", "REJECTED", []),
            ("parent_updated", "0i64", "0i64", "self.left.amount = 1i64", "VERIFIED", None),
            ("parent_exact_call", "0i64", "0i64", parent_call, "UNSUPPORTED", None),
            ("parent_component", "0i64", "0i64", "self.left.amount = -1i64", "REJECTED", ["left"]),
            ("parent_enclosing", "0i64", "0i64", "self.right.amount = 1i64", "REJECTED", []),
            ("diamond_updated", "0i64", "0i64", "self.left.base.amount = 1i64", "VERIFIED", None),
            ("diamond_component", "0i64", "0i64", "self.left.base.amount = -1i64", "REJECTED", ["left", "base"]),
            ("diamond_enclosing", "0i64", "0i64", "self.right.base.amount = 1i64", "REJECTED", []),
            ("deep_updated", "0i64", "0i64", "self.left.branch.base.amount = 1i64", "VERIFIED", None),
            ("deep_component", "0i64", "0i64", "self.left.branch.base.amount = -1i64",
             "REJECTED", ["left", "branch", "base"]),
            ("deep_unknown", "0i64", "0i64", "self.left.missing.base.amount = 1i64", "UNSUPPORTED", None),
            ("deep_skipped", "0i64", "0i64", "self.left.base.amount = 1i64", "UNSUPPORTED", None),
            ("deep_transition_ok", "0i64", "0i64", "self.left.branch.base.amount = 1i64", "VERIFIED", None),
            ("deep_transition_violation", "0i64", "0i64", "self.left.branch.base.amount = 0i64", "REJECTED", []),
            ("deep_transition_pair", "0i64", "0i64", "self.left.branch.base.amount = 1i64", "VERIFIED", None),
            ("deep_transition_pair_violation", "0i64", "0i64", "self.left.branch.base.amount = 0i64", "REJECTED", []),
            ("deep_transition_alias", "0i64", "0i64", "let slot = &mut self.left.branch.base.amount; *slot = 1i64",
             "VERIFIED", None),
            ("deep_alias_component", "0i64", "0i64", "let slot = &mut self.left.branch.base.amount; *slot = -1i64",
             "REJECTED", ["left", "branch", "base"]),
            ("deep_alias_reborrow", "0i64", "0i64",
             "let slot = &mut self.left.branch.base.amount; let other = &mut *slot; *other = 1i64",
             "UNSUPPORTED", None),
            ("alias_embedded", "0i64", "0i64", "let slot = &mut self.left.amount; *slot = 1i64", "VERIFIED", None),
            ("embedded_nested_alias", "0i64", "0i64", "let slot = &mut self.left.base.amount; *slot = 1i64",
             "VERIFIED", None),
            ("embedded_nested_violation", "0i64", "0i64", "let slot = &mut self.left.base.amount; *slot = -1i64",
             "REJECTED", ["left", "base"]),
            ("embedded_nested_write", "0i64", "0i64", "self.left.base.amount = 1i64", "VERIFIED", None),
            ("embedded_nested_reborrow", "0i64", "0i64",
             "let slot = &mut self.left.base.amount; let other = &mut *slot; *other = 1i64", "UNSUPPORTED", None),
            ("deep_transition_sequence_ok", "0i64", "0i64",
             "self.left.branch.base.amount = 1i64; self.left.branch.base.amount = 2i64", "VERIFIED", None),
            ("deep_transition_sequence_write", "0i64", "0i64",
             "self.left.branch.base.amount = 0i64; self.left.branch.base.amount = 2i64", "REJECTED", []),
            ("deep_transition_sequence_exit", "0i64", "0i64",
             "self.left.branch.base.amount = 1i64; self.left.branch.base.amount = 2i64", "REJECTED", []),
            ("deep_transition_sequence_alias_ok", "0i64", "0i64",
             "let slot = &mut self.left.branch.base.amount; *slot = 1i64; *slot = 2i64", "VERIFIED", None),
            ("deep_transition_sequence_alias_write", "0i64", "0i64",
             "let slot = &mut self.left.branch.base.amount; *slot = 2i64; *slot = 2i64", "REJECTED", []),
            ("deep_sequence_mixed", "0i64", "0i64",
             "self.left.branch.base.amount = 1i64; self.right.branch.base.amount = 0i64", "UNSUPPORTED", None),
            ("parent_two_fields_ok", "0i64", "0i64", "self.left.reserve = 1i64; self.left.amount = 1i64", "VERIFIED", None),
            ("parent_two_fields_rejected", "0i64", "0i64",
             "self.left.reserve = 1i64; self.left.amount = 2i64", "REJECTED", []),
        ):
            name = f"composed_constructor_{variant}"
            workspace = client.call("create_package", {"name": name, "language_version": EDITION})
            deep = variant.startswith("deep_")
            pair = variant.startswith("parent_two_fields_")
            transition_case = pair or variant.startswith(("update_transition", "deep_transition_"))
            sequence = variant.startswith("deep_transition_sequence_")
            write_steps = 2 if sequence or pair else 1
            transition_pair = sequence or variant.startswith("deep_transition_pair")
            transition_count = int(transition_case) + int(transition_pair)
            transition_boundary = "write" if transition_pair or variant in (
                "update_transition_rejected", "deep_transition_violation",
            ) else "operation_exit"
            diamond = deep or variant.startswith("diamond_")
            inherited = diamond or variant.startswith("parent_")
            embedded_nested = variant.startswith("embedded_nested_")
            leaf_pin = part_pair if pair else part
            component_pin = apex if deep else branch if diamond else embedded_branch if embedded_nested else leaf_pin
            parents = [{"name": alias, "struct_impl_hash": component_pin}
                       for alias in ("left", "right")] if inherited else []
            fields = [] if inherited else [
                {"name": alias, "type": {"struct_impl_hash": component_pin}} for alias in ("left", "right")
            ]
            suffix = ["branch", "base"] if deep else ["base"] if diamond or embedded_nested else []
            left_path = ["left", *suffix, "amount"]
            right_path = ["right", *suffix, "amount"]
            reserve_path = ["left", *suffix, "reserve"]
            write_paths = [reserve_path, left_path] if pair else [left_path] * write_steps
            left_component = tuple(left_path[:-1])
            right_component = tuple(right_path[:-1])
            outer_rules = invariant("outer_rules", right_path, "le")
            leaf_name = "PartPair" if pair else "Part"
            extra = ", reserve: 0i64" if pair else ""
            left_init = f"record::constructor_part::{leaf_name} {{ amount: {left}{extra} }}"
            right_init = f"record::constructor_part::{leaf_name} {{ amount: {right}{extra} }}"
            if diamond or embedded_nested:
                branch_name = "EmbeddedBranch" if embedded_nested else "Branch"
                left_init = f"record::constructor_part::{branch_name} {{ base: {left_init} }}"
                right_init = f"record::constructor_part::{branch_name} {{ base: {right_init} }}"
            if deep:
                left_init = f"record::constructor_part::Apex {{ branch: {left_init} }}"
                right_init = f"record::constructor_part::Apex {{ branch: {right_init} }}"
            operations = []
            if update is not None:
                rule = outer_rules["rules"][0]
                rule["check_boundary"] = "write"
                shape = outer_rules["state_signature"]["roles"][0]["shape"]["fields"]
                shape.insert(0, {"path": left_path, "type": "I64"})
                right_amount = rule["predicate"]["left"]
                left_amount = {**right_amount, "path": left_path}
                # A write of 1 to left is safe because the separate right component
                # establishes right.amount >= 0 at entry.
                rule["predicate"] = {"op": "binary", "operator": "and", "left": rule["predicate"], "right": {
                    "op": "binary", "operator": "le", "left": left_amount, "right": {
                        "op": "binary", "operator": "add", "left": right_amount,
                        "right": {"op": "int", "value": 2 if sequence else 1},
                    },
                }}
                if pair:
                    shape.append({"path": reserve_path, "type": "I64"})
                    rule["predicate"] = {"op": "binary", "operator": "and", "left": rule["predicate"], "right": {
                        "op": "binary", "operator": "le", "left": left_amount,
                        "right": {**left_amount, "path": reserve_path},
                    }}
                if transition_case:
                    transition = {
                        "kind": "transition", "check_boundary": transition_boundary,
                        "predicate": {"op": "binary", "operator": "le",
                                      "left": {**left_amount, "state": "before"},
                                      "right": {**left_amount, "state": "after"}},
                    }
                    if sequence:
                        # Each write can increase the old amount by at most one.
                        transition["predicate"]["left"] = {**left_amount, "state": "after"}
                        transition["predicate"]["right"] = {
                            "op": "binary", "operator": "add", "left": {**left_amount, "state": "before"},
                            "right": {"op": "int", "value": 1},
                        }
                    if pair:
                        transition["predicate"] = {
                            "op": "binary", "operator": "and", "left": transition["predicate"], "right": {
                                "op": "binary", "operator": "eq",
                                "left": {**left_amount, "path": reserve_path, "state": "after"},
                                "right": {"op": "int", "value": 1},
                            },
                        }
                    outer_rules["rules"].append(transition)
                    if sequence:
                        final_predicate = transition["predicate"] if variant.endswith("_exit") else {
                            "op": "binary", "operator": "le", "left": {**left_amount, "state": "before"},
                            "right": {**left_amount, "state": "after"},
                        }
                        outer_rules["rules"].append({"kind": "transition", "check_boundary": "operation_exit",
                                                       "predicate": final_predicate})
                    elif transition_pair:
                        outer_rules["rules"].append({
                            "kind": "transition", "check_boundary": "operation_exit",
                            "predicate": {"op": "binary", "operator": "eq",
                                          "left": {**right_amount, "state": "before"},
                                          "right": {**right_amount, "state": "after"}},
                        })
                receiver = json.dumps({"borrow": "exclusive", "type": f"Structure<{name}.Outer>"},
                                      separators=(",", ":"))
                operations = [function("update", f"(self: {receiver}) -> Unit", f"{{ {update}; }}"),
                              *publish_as("update")]
            authored = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], 0, "construct", [
                    version("1"), PLAIN,
                    {"op": "pin_dependency", "name": "constructor_part", "version": imported["version"],
                     "expected_version": None},
                    outer_rules,
                    {"op": "put_structure", "id": "outer", "name": f"{name}.Outer", "copy_policy": "copyable",
                     "parents": parents, "fields": fields, "contract_hash": local("outer_rules")},
                    {"op": "bind_structure", "name": f"{name}.Outer", "structure": local("outer"),
                     "expected_structure": None},
                    function("make", f"() -> Structure<{name}.Outer>", f'''{{
                        record::{name}::Outer {{
                            left: {left_init},
                            right: {right_init},
                        }}
                    }}'''), *publish_as("make"), *operations,
                ],
            ))
            ids = authored["identities"]
            verified = client.call("verify_workspace", scope(authored))
            report = verified["report"]["report"]
            assert report["status"] == status, report
            if status == "VERIFIED":
                assert verified["report"]["ok"] and not verified["failures"], verified
                checks = report["state_construction_checks"]
                observed = {(tuple(row["component_path"]), row["struct_impl_hash"], row["contract_hash"])
                            for row in checks}
                assert observed == {((), ids["outer"], ids["outer_rules"]),
                                    (left_component, leaf_pin, part_rules), (right_component, leaf_pin, part_rules)}, checks
                assert len(checks) == 3 and all(row["status"] == "VERIFIED"
                                                and row["root_struct_impl_hash"] == ids["outer"]
                                                and row["implementation_hash"] == ids["make"]
                                                for row in checks), checks
                reused = client.call("verify_workspace", scope(authored))["report"]["report"]
                assert reused["state_construction_checks"] == checks and reused["reused_state_checks"] >= 3, reused
                mutation_checks = report["state_mutation_checks"]
                assert reused["state_mutation_checks"] == mutation_checks, reused
                if update is not None:
                    expected_checks = 7 if sequence else 5 if pair else 3 + transition_count
                    assert reused["reused_state_checks"] >= 3 + expected_checks, reused
                    assert len(mutation_checks) == expected_checks and all(
                        row["status"] == "VERIFIED" and row["root_struct_impl_hash"] == ids["outer"]
                        and row["implementation_hash"] == ids["update"]
                        and row["writes"] == ([write_paths[row["step"] - 1]]
                                              if row["check_boundary"] == "write" else write_paths)
                        and row["reads"] == []
                        for row in mutation_checks), mutation_checks
                    assert {(tuple(row["component_path"]), row["struct_impl_hash"], row["contract_hash"])
                            for row in mutation_checks} == observed, mutation_checks
                    boundaries = {(left_component, "operation_exit", None),
                                  (right_component, "operation_exit", None)}
                    boundaries.update(((), "write", step) for step in range(1, write_steps + 1))
                    if transition_case:
                        proved_transitions = [row for row in mutation_checks if row["rule_kind"] == "transition"]
                        assert len(proved_transitions) == transition_count + int(sequence), proved_transitions
                        assert all(row["component_path"] == [] and row["contract_hash"] == ids["outer_rules"]
                                   for row in proved_transitions), proved_transitions
                        expected_boundaries = {"operation_exit", "write"} if transition_pair else {"operation_exit"}
                        assert {row["check_boundary"] for row in proved_transitions} == expected_boundaries, proved_transitions
                        boundaries.add(((), "operation_exit", None))
                    assert {(tuple(row["component_path"]), row["check_boundary"], row.get("step"))
                            for row in mutation_checks} == boundaries, mutation_checks
                snapshot = client.call("commit_workspace", scope(authored))
                published.append((snapshot, name, int(left.removesuffix("i64")), update is not None,
                                  suffix, 2 if sequence else 1, pair))
                runs = [run for run, obligation in published_verification_runs(snapshot["package_path"])
                        if obligation["kind"] == "structure_contract_check"]
                assert all(run["status"] == "VERIFIED" for run in runs), runs
                assert len({run["obligationHash"] for run in runs}) == len(checks) + len(mutation_checks), runs
                continue
            if status == "UNSUPPORTED":
                assert verified["failures"] and all(failure["kind"] == "unsupported-state-contract"
                           for failure in verified["failures"]), verified
                if variant == "parent_exact_call":
                    uri = f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{ids['update']}"
                    caller = read_object(client, uri)
                    body = caller["row"]["canonical_body"]
                    assert "&mutself.left" in "".join(body.split()), caller
                    assert any(edge["relation"] == "Callee" and edge["uri"].endswith(f"/functions/{set_one}")
                               for edge in caller["outgoing"]), caller
                    assert any(edge["relation"] == "RequiredContract" and edge["uri"].endswith(f"/contracts/{required}")
                               for edge in caller["outgoing"]), caller
                    leaf, = report["state_mutation_checks"]
                    assert leaf["implementation_hash"] == set_one and leaf["status"] == "VERIFIED", leaf
                    assert leaf["struct_impl_hash"] == part and leaf["contract_hash"] == part_rules, leaf
                    assert leaf["writes"] == [["amount"]], leaf
                    missing_call, = [failure["evidence"] for failure in verified["failures"]
                                     if failure["evidence"].get("callee_impl_hash") == set_one]
                    assert missing_call["implementation_hash"] == ids["update"], missing_call
                    assert missing_call.get("required_contract_hash") == required, missing_call
                    assert missing_call["struct_impl_hash"] == part and missing_call["contract_hash"] == part_rules, missing_call
                    assert missing_call["rule_hash"] == leaf["rule_hash"], missing_call
                    assert missing_call["reason"] == "the verifier cannot track contracted state across this call", missing_call
                    assert any(failure["evidence"]["struct_impl_hash"] == ids["outer"]
                               and failure["evidence"]["contract_hash"] == ids["outer_rules"]
                               for failure in verified["failures"]), verified
                    unsupported_runs = []
                    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
                    for run_id in verified["run_ids"]:
                        run = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
                        obligation = read_object(client, f"{uri}/verification_obligations/{run['obligation_hash']}")["row"]
                        if (run["status"] == "UNSUPPORTED" and obligation["kind"] == "structure_contract_check"
                                and obligation["caller_impl_hash"] == ids["update"]):
                            unsupported_runs.append(obligation)
                    assert part in {obligation["struct_impl_hash"] for obligation in unsupported_runs}, unsupported_runs
                if deep:
                    assert not report["state_mutation_checks"], report
                    assert all(failure["evidence"]["implementation_hash"] == ids["update"]
                               for failure in verified["failures"]), verified
            else:
                failure, = verified["failures"]
                assert failure["kind"] == ("state-invariant-on-construction" if update is None
                                           else "state-contract-on-mutation"), failure
                evidence = failure["evidence"]
                assert evidence["component_path"] == expected_path and evidence["root_struct_impl_hash"] == ids["outer"], evidence
                if expected_path:
                    assert evidence["struct_impl_hash"] == part and evidence["contract_hash"] == part_rules, evidence
                    if update is None:
                        assert evidence["state"] == {"amount": -1}, evidence
                    else:
                        assert evidence["writes"] == [left_path], evidence
                        field = ".".join(left_path)
                        assert evidence["before"][field] >= 0 and evidence["after"][field] == -1, evidence
                        other = ".".join(right_path)
                        assert evidence["before"][other] == evidence["after"][other] == 0, evidence
                else:
                    assert evidence["struct_impl_hash"] == ids["outer"], evidence
                    if update is None:
                        assert evidence["state"] == {"left.amount": 2, "right.amount": 1}, evidence
                    elif pair:
                        assert evidence["rule_kind"] == "invariant" and evidence["check_boundary"] == "write", evidence
                        assert evidence["step"] == 2 and evidence["writes"] == [left_path], evidence
                        field, reserve = ".".join(left_path), ".".join(reserve_path)
                        assert evidence["before"][field] <= 1 and evidence["after"][field] == 2, evidence
                        assert evidence["before"][reserve] == evidence["after"][reserve] == 1, evidence
                        assert all(row["status"] == "VERIFIED" for row in report["state_mutation_checks"]
                                   if row != evidence), report
                    elif sequence:
                        field, other = ".".join(left_path), ".".join(right_path)
                        exit_fails = variant.endswith("_exit")
                        boundary = "operation_exit" if exit_fails else "write"
                        assert evidence["rule_kind"] == "transition" and evidence["check_boundary"] == boundary, evidence
                        failing_step = 1 if variant.endswith("_alias_write") else 2
                        assert evidence.get("step") == (None if exit_fails else failing_step), evidence
                        assert evidence["writes"] == [left_path] * (2 if exit_fails else 1), evidence
                        assert evidence["before"][field] == 0 and evidence["after"][field] == 2, evidence
                        assert evidence["before"][other] == evidence["after"][other] == 0, evidence
                        assert sum(row["status"] == "REJECTED" for row in report["state_mutation_checks"]) == 1, report
                    elif transition_case:
                        assert evidence["contract_hash"] == ids["outer_rules"], evidence
                        assert evidence["rule_kind"] == "transition" and evidence["check_boundary"] == "write", evidence
                        assert evidence["step"] == 1 and evidence["writes"] == [left_path], evidence
                        field, other = ".".join(left_path), ".".join(right_path)
                        assert evidence["before"][field] == 1 and evidence["after"][field] == 0, evidence
                        assert evidence["before"][other] == evidence["after"][other] == 0, evidence
                        assert all(row["status"] == "VERIFIED" for row in report["state_mutation_checks"]
                                   if row["rule_kind"] == "invariant"), report
                        if transition_pair:
                            outcomes = {(row["check_boundary"], row["status"]) for row in report["state_mutation_checks"]
                                        if row["rule_kind"] == "transition"}
                            assert outcomes == {("operation_exit", "VERIFIED"), ("write", "REJECTED")}, report
                    else:
                        assert evidence["writes"] == [right_path], evidence
                        field = ".".join(right_path)
                        assert evidence["before"][field] == 0 and evidence["after"][field] == 1, evidence
                        other = ".".join(left_path)
                        assert evidence["before"][other] == evidence["after"][other], evidence
            view = {"workspace_id": workspace["workspace_id"]}
            before_commit = client.call("inspect_workspace", view) if variant.endswith("_alias_write") else None
            denied = client.call("commit_workspace", scope(authored), succeeds=False)
            assert denied["code"] == "VerificationFailed", denied
            assert denied["verification"]["failures"] == verified["failures"], denied
            if before_commit is not None:
                assert before_commit["snapshot_id"] is None and client.call("inspect_workspace", view) == before_commit

    with server(executable, root) as client:
        for snapshot in (imported, *(row[0] for row in published)):
            restored = client.call("import_package", {"path": snapshot["package_path"]})
            assert restored["snapshot_id"] == snapshot["snapshot_id"], restored
        source = root / "check-composed-constructor.rs"
        fixture = root / "check-composed-constructor"
        for optimize in (False, True):
            level = 3 if optimize else 0
            for snapshot, package, initial, updates, suffix, after_left, pair in published:
                with run_timing.step("scenario", f"composed {package} build O{level}"):
                    native = client.call("build_package", {
                        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                    })
                symbol = native["exports"][f"{package}.make"]
                updater = native["exports"].get(f"{package}.update")
                assert (updater is not None) == updates, native
                access = ".".join(["", *suffix, "amount"])
                balances = f"(value.left{access}, value.right{access})"
                if updater:
                    action = f"llmlang_native::{updater}(&mut value); assert_eq!({balances}, ({after_left}, 0));"
                    if pair:
                        action += " assert_eq!((value.left.reserve, value.right.reserve), (1, 0));"
                else:
                    action = ""
                binding = "mut value" if updater else "value"
                source.write_text(f"""fn main() {{
                    let {binding} = llmlang_native::{symbol}();
                    assert_eq!({balances}, ({initial}, 0));
                    {action}
                }}\n""")
                with run_timing.step("compiler", f"composed {package} probe rustc O{level}"):
                    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C",
                                    f"opt-level={level}", "--extern",
                                    f"llmlang_native={native['artifact']}", source, "-o", fixture],
                                   check=True, timeout=30)
                with run_timing.step("scenario", f"composed {package} execution O{level}"):
                    subprocess.run([fixture], check=True, timeout=10)


def check_disjoint_parent_writes(executable, root):
    def field(parent):
        return {"op": "field", "role": "self", "path": [parent, "amount"], "state": "current"}

    cases = (
        ("accepted", "*right = 2i64; *left = 1i64", None),
        ("enclosing", "*left = 1i64; *right = 2i64", ([], 1, ["left", "amount"])),
        ("parent", "*right = 2i64; *left = -1i64", (["left"], 2, ["left", "amount"])),
    )
    with server(executable, root / "disjoint-parent-author") as client:
        for label, writes, failure in cases:
            name = f"disjoint_parent_{label}"
            created = client.call("create_package", {"name": name, "language_version": EDITION})
            workspace_id = created["workspace_id"]
            record = f"Structure<{name}.Owner>"
            parent = invariant("parent_rules", ["amount"], "ge")
            parent["rules"][0]["check_boundary"] = "write"
            enclosing = invariant("owner_rules", ["left", "amount"], "le")
            enclosing["state_signature"]["roles"][0]["shape"]["fields"].append({
                "path": ["right", "amount"], "type": "I64",
            })
            exit_rule = enclosing["rules"][0]
            exit_rule["predicate"]["right"]["value"] = 1
            enclosing["rules"].append({
                "kind": "invariant", "check_boundary": "write",
                "predicate": {"op": "binary", "operator": "le", "left": field("left"), "right": field("right")},
            })
            authored = client.call("apply_change_set", apply_request(workspace_id, created["revision"], label, [
                version("1"), PLAIN, parent, enclosing,
                {"op": "put_structure", "id": "parent", "name": f"{name}.Parent", "copy_policy": "copyable",
                 "parents": [], "fields": [{"name": "amount", "type": "I64"}], "contract_hash": local("parent_rules")},
                {"op": "bind_structure", "name": f"{name}.Parent", "structure": local("parent"),
                 "expected_structure": None},
                {"op": "put_structure", "id": "owner", "name": f"{name}.Owner", "copy_policy": "copyable",
                 "parents": [{"name": side, "struct_impl_hash": local("parent")} for side in ("left", "right")],
                 "fields": [], "contract_hash": local("owner_rules")},
                {"op": "bind_structure", "name": f"{name}.Owner", "structure": local("owner"),
                 "expected_structure": None},
                function("make", f"() -> {record}", f"""{{
                    record::{name}::Owner {{
                        left: record::{name}::Parent {{ amount: 0i64 }},
                        right: record::{name}::Parent {{ amount: 0i64 }},
                    }}
                }}"""),
                *publish_as("make"),
                function("update", f"(self: {borrow(record, 'exclusive')}) -> Unit", f"""{{
                    let left = &mut self.left.amount;
                    let right = &mut self.right.amount;
                    {writes};
                }}"""),
                *publish_as("update"),
            ]))
            verified = client.call("verify_workspace", scope(authored))
            rows = verified["report"]["report"]["state_mutation_checks"]
            first = "left" if label == "enclosing" else "right"
            second = "right" if first == "left" else "left"
            assert sorted((row.get("step"), row["component_path"]) for row in rows if row["check_boundary"] == "write") == [
                (1, []), (1, [first]), (2, []), (2, [second]),
            ], rows
            for row in rows:
                assert row["implementation_hash"] == authored["identities"]["update"], row
                component = row["component_path"]
                assert row["struct_impl_hash"] == authored["identities"]["parent" if component else "owner"], row
                if row["check_boundary"] == "write":
                    assert row["writes"] == [[first if row["step"] == 1 else second, "amount"]], row
            if failure is None:
                assert verified["report"]["ok"] and not verified["failures"], verified
                accepted = client.call("commit_workspace", scope(authored))
                continue
            component, step, path = failure
            rejected, = verified["failures"]
            evidence = rejected["evidence"]
            assert rejected["kind"] == "state-contract-on-mutation", rejected
            assert (evidence["component_path"], evidence["step"], evidence["writes"]) == (component, step, [path]), evidence
            assert evidence["before"]["right.amount"] == (0 if label == "enclosing" else 2), evidence
            assert evidence["after"]["left.amount"] == (1 if label == "enclosing" else -1), evidence
            assert all(row["status"] == "VERIFIED" for row in rows if row != evidence), rows
            view = {"workspace_id": workspace_id}
            before = client.call("inspect_workspace", view)
            refused = client.call("commit_workspace", scope(authored), succeeds=False)
            assert refused["code"] == "VerificationFailed" and refused["verification"]["failures"] == [rejected], refused
            assert before["snapshot_id"] is None and client.call("inspect_workspace", view) == before

    source = root / "disjoint-parent-probe.rs"
    result = root / "disjoint-parent-probe"
    with server(executable, root / "disjoint-parent-import") as client:
        restored = client.call("import_package", {"path": accepted["package_path"]})
        assert restored["snapshot_id"] == accepted["snapshot_id"], restored
        for level in (0, 3):
            built = client.call("build_package", {
                "snapshot_id": restored["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
            })
            make, update = (built["exports"][f"disjoint_parent_accepted.{name}"] for name in ("make", "update"))
            source.write_text(f"""fn main() {{
                let mut owner = llmlang_native::{make}();
                assert_eq!((owner.left.amount, owner.right.amount), (0, 0));
                llmlang_native::{update}(&mut owner);
                assert_eq!((owner.left.amount, owner.right.amount), (1, 2));
            }}""")
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
                            "--extern", f"llmlang_native={built['artifact']}", source, "-o", result],
                           check=True, timeout=30)
            with run_timing.step("scenario", f"disjoint parent writes execution O{level}"):
                subprocess.run([result], check=True, timeout=10)


def check_parent_path_proof_reuse(executable, root):
    owner = "proof_cache_parents"
    consumer = "proof_cache_child"
    owned = f"Structure<{consumer}.Child>"
    signature = f"(self: {borrow(owned, 'exclusive')}) -> Unit"
    # The author and import blocks share the suite catalog. The reuse-count
    # assertions stay valid: they compare repeated verifications of the same
    # workspace on one daemon, whose structure obligations are unique to these
    # packages, and the import block only imports and builds.
    with server(executable, root) as client:
        workspace = client.call("create_package", {"name": owner, "language_version": EDITION})
        operations = [version("1"), PLAIN]
        for role, name, comparison in (("left", "Weak", "ge"), ("right", "Strong", "gt")):
            operations.extend([
                invariant(f"{role}_rules", ["amount"], comparison),
                {"op": "put_structure", "id": role, "name": f"{owner}.{name}", "parents": [],
                 "copy_policy": "copyable", "fields": [{"name": "amount", "type": "I64"}],
                 "contract_hash": local(f"{role}_rules")},
                {"op": "bind_structure", "name": f"{owner}.{name}", "structure": local(role),
                 "expected_structure": None},
            ])
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "parents", [
            *operations, function("marker", "() -> I64", "{ return 0i64; }"), *publish_as("marker"),
        ]))
        parents = edited["identities"]
        provider = client.call("commit_workspace", scope(edited))
        uri = f"llmlang://snapshot/{provider['snapshot_id']}/object/structures"
        weak, strong = (read_object(client, f"{uri}/{parents[role]}")["row"] for role in ("left", "right"))
        assert parents["left"] != parents["right"] and weak["type_hash"] == strong["type_hash"]

        workspace = client.call("create_package", {"name": consumer, "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "child", [
            version("1"), PLAIN,
            {"op": "pin_dependency", "name": owner, "version": provider["version"], "expected_version": None},
            {"op": "put_structure", "id": "child", "name": f"{consumer}.Child", "copy_policy": "copyable",
             "parents": [{"name": role, "struct_impl_hash": parents[role]} for role in ("left", "right")],
             "fields": []},
            {"op": "bind_structure", "name": f"{consumer}.Child", "structure": local("child"),
             "expected_structure": None},
            function("make", f"() -> {owned}", f"""{{ record::{consumer}::Child {{
                left: record::{owner}::Weak {{ amount: 1i64 }},
                right: record::{owner}::Strong {{ amount: 1i64 }},
            }} }}"""), *publish_as("make"),
            function("update", signature, "{ self.left.amount = 0i64; }"), *publish_as("update"),
        ]))
        ids = edited["identities"]
        first = client.call("commit_workspace", scope(edited))
        workspace = client.call("open_workspace", {"snapshot_id": first["snapshot_id"]})

        def mutation_checks(report, implementation, write):
            checks = [row for row in report["state_mutation_checks"] if row["implementation_hash"] == implementation]
            assert len(checks) == 2, checks
            by_path = {tuple(row["component_path"]): row for row in checks}
            assert set(by_path) == {("left",), ("right",)}, checks
            for role in ("left", "right"):
                row = by_path[(role,)]
                assert row["writes"] == [[write, "amount"]], row
                assert row["root_struct_impl_hash"] == ids["child"], row
                assert row["struct_impl_hash"] == parents[role] and row["contract_hash"] == parents[f"{role}_rules"], row
            return by_path

        warm = client.call("verify_workspace", scope(workspace))["report"]["report"]
        assert warm["status"] == "VERIFIED", warm
        state_sections = ("state_compatibility_checks", "state_composition_checks", "state_construction_checks",
                          "state_mutation_checks")
        assert warm["reused_state_checks"] == sum(len(warm[section]) for section in state_sections), warm
        old = mutation_checks(warm, ids["update"], "left")
        assert all(row["status"] == "VERIFIED" for row in old.values()), old

        def replace_update(current, previous, key, body, operations=()):
            return client.call("apply_change_set", apply_request(workspace["workspace_id"], current["revision"], key, [
                *operations, function(key, signature, body, ids["plain"]),
                {"op": "bind", "interface": ids["update_api"], "implementation": local(key),
                 "expected_implementation": previous},
            ]))

        with run_timing.step("scenario", "parent-proof-cache/rebound path refusal"):
            invalid = replace_update(workspace, ids["update"], "invalid", "{ self.right.amount = 0i64; }",
                                     [version("2", "1")])
            invalid_pin = invalid["identities"]["invalid"]
            verified = client.call("verify_workspace", scope(invalid))
            report = verified["report"]["report"]
            assert report["status"] == "REJECTED", report
            assert mutation_checks(report, ids["update"], "left") == old, report
            checks = mutation_checks(report, invalid_pin, "right")
            assert checks[("left",)]["status"] == "VERIFIED", checks
            failure, = verified["failures"]
            evidence = failure["evidence"]
            assert failure["kind"] == "state-contract-on-mutation" and evidence == checks[("right",)], failure
            assert evidence["rule_hash"] == old[("right",)]["rule_hash"], evidence
            assert evidence["before"]["right.amount"] > 0 and evidence["after"]["right.amount"] == 0, evidence
            assert evidence["before"]["left.amount"] == evidence["after"]["left.amount"], evidence
            denied = client.call("commit_workspace", scope(invalid), succeeds=False)
            assert denied["code"] == "VerificationFailed" and denied["verification"]["failures"] == [failure], denied

        with run_timing.step("scenario", "parent-proof-cache/corrected path proof"):
            uri = f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{invalid_pin}"
            discard = {"op": "remove_object", "table": "functions", "identity": invalid_pin,
                       "expected_hash": read_object(client, uri)["content_hash"]}
            corrected = replace_update(invalid, invalid_pin, "corrected", "{ self.right.amount = 2i64; }", [discard])
            corrected_pin = corrected["identities"]["corrected"]
            report = client.call("verify_workspace", scope(corrected))["report"]["report"]
            assert report["status"] == "VERIFIED", report
            checks = mutation_checks(report, corrected_pin, "right")
            assert all(row["status"] == "VERIFIED" for row in checks.values()), checks
            reused = client.call("verify_workspace", scope(corrected))["report"]["report"]
            assert reused["state_mutation_checks"] == report["state_mutation_checks"], reused
            assert reused["reused_state_checks"] == report["reused_state_checks"] + len(checks), reused
            second = client.call("commit_workspace", scope(corrected))

    with server(executable, root) as client:
        for snapshot in (provider, first, second):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"], imported
        source = root / "check-parent-proof-cache.rs"
        probe = root / "check-parent-proof-cache"
        for snapshot, expected in ((first, (0, 1)), (second, (1, 2))):
            for level in (0, 3):
                label = f"parent-proof-cache/v{snapshot['version']} O{level}"
                with run_timing.step("scenario", f"{label} build"):
                    built = client.call("build_package", {
                        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
                    })
                make, update = (built["exports"][f"{consumer}.{name}"] for name in ("make", "update"))
                source.write_text(f"""fn main() {{
                    let mut value = llmlang_native::{make}();
                    assert_eq!(std::mem::size_of_val(&value), 16);
                    llmlang_native::{update}(&mut value);
                    assert_eq!((value.left.amount, value.right.amount), {expected});
                }}\n""")
                with run_timing.step("compiler", f"{label} probe rustc"):
                    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
                                    "--extern", f"llmlang_native={built['artifact']}", source, "-o", probe],
                                   check=True, timeout=30)
                with run_timing.step("scenario", f"{label} execution"):
                    subprocess.run([probe], check=True, timeout=10)


def check_composed_parent_observer(executable, root):
    # Both depths share the suite catalog; the publication versions are keyed
    # by depth so the two runs cannot collide on one version.
    for chained in (False, True):
        with run_timing.step("scenario", f"parent observer depth {2 if chained else 1}"):
            _check_composed_parent_observer(executable, root, chained)


def _check_composed_parent_observer(executable, root, chained):
    provider = "parent_observer_part"
    consumer = "parent_observer_owner"
    parent = f"{provider}.Part"
    owner = f"{consumer}.Owner"
    publication = unique_version("1", "chained" if chained else "flat")
    with server(executable, root) as client:
        dependency = client.call("create_package", {"name": provider, "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(dependency["workspace_id"], 0, "part", [
            version(publication), PLAIN, invariant("part_rules", ["amount"], "ge"),
            {"op": "put_structure", "id": "part", "name": parent, "copy_policy": "copyable",
             "parents": [], "fields": [{"name": "amount", "type": "I64"}], "contract_hash": local("part_rules")},
            {"op": "bind_structure", "name": parent, "structure": local("part"), "expected_structure": None},
            function("read", f"(self: {borrow(f'Structure<{parent}>', 'shared')}) -> I64", "{ self.amount }"),
            *publish_as("read"),
        ]))
        with run_timing.step("scenario", "parent observer commit provider"):
            dependency = client.call("commit_workspace", scope(edited))
        part, part_rules, callee, required = (
            edited["identities"][key] for key in ("part", "part_rules", "read", "plain")
        )

        branch = f"{consumer}.Branch"
        projection_tail = ["base"] if chained else []
        read_path = ["left", *projection_tail, "amount"]
        receiver_path = ".".join(read_path[:-1])
        alias_path = ["left", "shadow", "amount"] if chained else ["right", "amount"]
        alias_receiver = ".".join(alias_path[:-1])
        part_literal = f"record::{provider}::Part"

        def parent_literal(amount):
            base = f"{part_literal} {{ amount: {amount}i64 }}"
            if not chained:
                return base
            return (f"record::{consumer}::Branch {{ base: {base}, "
                    f"shadow: {part_literal} {{ amount: {amount + 2}i64 }} }}")

        branches = [
            invariant("branch_rules", ["base", "amount"], "ge"),
            {"op": "put_structure", "id": "branch", "name": branch, "copy_policy": "copyable",
             "parents": [{"name": "base", "struct_impl_hash": part}],
             "fields": [{"name": "shadow", "type": {"struct_impl_hash": part}}],
             "contract_hash": local("branch_rules")},
            {"op": "bind_structure", "name": branch, "structure": local("branch"), "expected_structure": None},
        ] if chained else []
        parent_pin = local("branch") if chained else part
        workspace = client.call("create_package", {"name": consumer, "language_version": EDITION})
        state = f"Structure<{owner}>"
        receiver = f"(self: {borrow(state, 'shared')}) -> I64"
        exact_call = f'call("{callee}", "{required}", '
        candidate = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "observe", [
            version(publication), PLAIN,
            {"op": "pin_dependency", "name": provider, "version": dependency["version"], "expected_version": None},
            *branches,
            invariant("owner_rules", ["right", *projection_tail, "amount"], "ge"),
            {"op": "put_structure", "id": "owner", "name": owner, "copy_policy": "copyable",
             "parents": [{"name": alias, "struct_impl_hash": parent_pin} for alias in ("left", "right")], "fields": [],
             "contract_hash": local("owner_rules")},
            {"op": "bind_structure", "name": owner, "structure": local("owner"), "expected_structure": None},
            function("make", f"() -> {state}", f"""{{ record::{consumer}::Owner {{
                left: {parent_literal(1)}, right: {parent_literal(2)},
            }} }}"""), *publish_as("make"),
            function("inspect", receiver, f"{{ {exact_call}&self.{receiver_path}) }}"),
            *publish_as("inspect"),
            function("inspect_alias", receiver, f"{{ let part = &self.{alias_receiver}; {exact_call}part) }}"),
            *publish_as("inspect_alias"),
        ]))
        ids = candidate["identities"]
        with run_timing.step("scenario", "parent observer verify cold"):
            verified = client.call("verify_workspace", scope(candidate))
        report = verified["report"]["report"]
        assert verified["report"]["ok"] and not verified["failures"], verified
        expected = {((), ids["owner"], ids["owner_rules"])}
        for side in ("left", "right"):
            expected.add(((side, *projection_tail), part, part_rules))
            if chained:
                expected.add(((side,), ids["branch"], ids["branch_rules"]))
                expected.add(((side, "shadow"), part, part_rules))
        projected = ([{"name": "left", "struct_impl_hash": ids["branch"]},
                      {"name": "base", "struct_impl_hash": part}] if chained
                     else [{"name": "left", "struct_impl_hash": part}])
        alias_projected = ([{"name": "left", "struct_impl_hash": ids["branch"]},
                            {"name": "shadow", "struct_impl_hash": part}] if chained
                           else [{"name": "right", "struct_impl_hash": part}])
        for observer, path, projection_key, projection in (
            ("inspect", read_path, "parent_projection", projected),
            ("inspect_alias", alias_path, "component_projection" if chained else "parent_projection", alias_projected),
        ):
            checks = [row for row in report["state_mutation_checks"]
                      if row["implementation_hash"] == ids[observer]]
            assert len(checks) == len(expected) and {
                (tuple(row["component_path"]), row["struct_impl_hash"], row["contract_hash"]) for row in checks
            } == expected, checks
            assert all(
                row["status"] == "VERIFIED" and row["check_boundary"] == "observation"
                and row["declared_boundary"] == "operation_exit" and row["step"] == 1
                and row["root_struct_impl_hash"] == ids["owner"] and row["callee_impl_hash"] == callee
                and row["required_contract_hash"] == required and row["reads"] == [path]
                and row[projection_key] == projection and row["writes"] == [] for row in checks
            ), checks
        with run_timing.step("scenario", "parent observer verify warm"):
            warm = client.call("verify_workspace", scope(candidate))["report"]["report"]
        assert warm["state_mutation_checks"] == report["state_mutation_checks"], warm
        total_state_checks = sum(len(warm[category]) for category in (
            "state_compatibility_checks", "state_construction_checks", "state_mutation_checks",
            "state_composition_checks",
        ))
        assert warm["reused_state_checks"] == total_state_checks > report["reused_state_checks"], warm
        with run_timing.step("scenario", "parent observer commit consumer"):
            published = client.call("commit_workspace", scope(candidate))
        for observer in ("inspect", "inspect_alias"):
            saved = [(run, obligation) for run, obligation in published_verification_runs(published["package_path"])
                     if obligation["kind"] == "structure_contract_check"
                     and obligation["callerImplHash"] == ids[observer]]
            assert all(run["status"] == "VERIFIED" for run, _ in saved), saved
            assert {obligation["structImplHash"] for _, obligation in saved} == {
                structure for _, structure, _ in expected
            }, saved
            assert len({run["obligationHash"] for run, _ in saved}) == len(expected), saved

        unsupported_body = f"{{ let part = &self.{alias_receiver}; let other = part; {exact_call}other) }}"
        workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
        unsupported = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], "unsupported-projection", [
                version("2", publication), PLAIN,
                function("indirect", receiver, unsupported_body),
            ],
        ))
        with run_timing.step("scenario", "parent observer reject chained local aliases"):
            refused = client.call("commit_workspace", scope(unsupported), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        indirect = unsupported["identities"]["indirect"]
        report = refused["verification"]["report"]["report"]
        assert report["status"] == "UNSUPPORTED", report
        assert all(row["implementation_hash"] != indirect for row in report["state_mutation_checks"]), report
        assert any(
            row["kind"] == "unsupported-state-contract" and row["evidence"]["implementation_hash"] == indirect
            and row["evidence"]["struct_impl_hash"] == ids["owner"]
            for row in refused["verification"]["failures"]
        ), refused

    with server(executable, root) as client:
        with run_timing.step("scenario", "parent observer fresh import"):
            for snapshot in (dependency, published):
                restored = client.call("import_package", {"path": snapshot["package_path"]})
                assert restored["snapshot_id"] == snapshot["snapshot_id"], restored
        source = root / "check-parent-observer.rs"
        fixture = root / "check-parent-observer"
        for optimize in (False, True):
            level = 3 if optimize else 0
            with run_timing.step("scenario", f"parent observer build O{level}"):
                native = client.call("build_package", {
                    "snapshot_id": published["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })
            create, inspect, inspect_alias = (native["exports"][f"{consumer}.{name}"]
                                               for name in ("make", "inspect", "inspect_alias"))
            parent_suffix = ".base" if chained else ""
            other_reads = (
                "assert_eq!((value.left.shadow.amount, value.right.shadow.amount), (3, 4));"
                if chained else ""
            )
            source.write_text(f"""fn main() {{
                let value = llmlang_native::{create}();
                assert_eq!(llmlang_native::{inspect}(&value), 1);
                assert_eq!(llmlang_native::{inspect_alias}(&value), {3 if chained else 2});
                assert_eq!((value.left{parent_suffix}.amount, value.right{parent_suffix}.amount), (1, 2));
                {other_reads}
            }}
""")
            with run_timing.step("compiler", f"parent observer probe rustc O{level}"):
                subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
                                "--extern", f"llmlang_native={native['artifact']}", source, "-o", fixture],
                               check=True, timeout=30)
            with run_timing.step("scenario", f"parent observer execution O{level}"):
                subprocess.run([fixture], check=True, timeout=10)
