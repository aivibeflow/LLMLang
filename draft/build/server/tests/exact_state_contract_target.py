"""Publish logical v16 state contracts and check their exact MCP references."""

import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

from exact_layout_target import EDITION, SCOPE, TARGET
from mcp_e2e import apply_request, local, read_object, scope, server
import run_timing
from state_mutation_target import binary, field


PACKAGE = "exact_state"
ZERO = {"op": "int", "value": 0}


def rule(kind, boundary, predicate):
    return {"kind": kind, "check_boundary": boundary, "predicate": predicate}


def contract(identifier, kind, roles, rules):
    return {"op": "put_state_contract", "id": identifier, "kind": kind,
            "state_signature": {"roles": roles}, "rules": rules}


def role(name, declaration):
    return {"name": name, "shape": {"struct_impl_hash": declaration}}


def record(identifier, name, fields, nested=(), attached=None):
    qualified = f"{PACKAGE}.{name}"
    declaration = {"op": "put_structure", "id": identifier, "name": qualified, "copy_policy": "copyable",
                   "parents": [], "fields": [{"name": name, "type": kind} for name, kind in fields]}
    if attached is not None:
        declaration["contract_hash"] = attached
    return [declaration,
            {"op": "put_structure_layout", "id": f"{identifier}_layout", "structure": local(identifier),
             "target_abi_profile": TARGET, "fields": [{"name": field, "options": [{"layout_hash": layout}]}
                                                      for field, layout in nested]},
            {"op": "put_structure_type", "id": f"{identifier}_type", "layout": local(f"{identifier}_layout")},
            {"op": "bind_structure_type", "name": qualified, "target_abi_profile": TARGET,
             "chosen_type": local(f"{identifier}_type"), "expected_type": None}]


def check_exact_state_contracts(executable, root):
    account_rules = contract("account_rules", "structure", [
        {"name": "self", "shape": {"fields": [{"path": ["balance"], "type": "I64"}]}},
    ], [
        rule("invariant", "operation_exit", binary("ge", field("balance"), ZERO)),
        rule("transition", "operation_exit", binary("le", field("balance", "before"), field("balance", "after"))),
    ])
    domain_roles = [role("source", local("account")), role("destination", local("account")), role("ledger", local("ledger"))]
    nested_balance = {**field("balance"), "role": "ledger", "path": ["source", "balance"]}
    source_balance = {**field("balance"), "role": "source"}
    destination_balance = {**field("balance"), "role": "destination"}
    domain_rules = [rule("invariant", "transaction_commit", binary("eq", nested_balance, source_balance)),
                    rule("invariant", "transaction_commit", binary("le", source_balance, destination_balance)),
                    rule("transition", "transaction_commit", binary("eq",
                        binary("add", {**source_balance, "state": "before"}, {**destination_balance, "state": "before"}),
                        binary("add", {**source_balance, "state": "after"}, {**destination_balance, "state": "after"})))]
    with server(executable, root / "exact-state-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        workspace_id = workspace["workspace_id"]
        authored = client.call("apply_change_set", apply_request(workspace_id, 0, "state", [
            {"op": "set_version", "version": "1", "expected_version": None},
            contract("domain", "domain", domain_roles, domain_rules),
            *record("ledger", "Ledger", [(name, {"struct_impl_hash": local("account")}) for name in ("source", "destination")],
                    [(name, local("account_layout")) for name in ("source", "destination")]),
            *record("account", "Account", [("balance", "I64")], attached=local("account_rules")),
            account_rules,
        ]))
        ids = authored["identities"]

        for key in ("account_layout", "account_type"):
            pin = ids[key]
            wrong_roles = [role("source", pin), role("destination", ids["account"]), role("ledger", ids["ledger"])]
            denied = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], key, [
                contract("forged", "domain", wrong_roles, domain_rules),
            ]), succeeds=False)
            assert f"missing state structure pin {pin}" in denied["message"], denied
        denied = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], "wrong-view", [
            *record("wrong", "Wrong", [("balance", "U64")], attached=ids["account_rules"]),
        ]), succeeds=False)
        assert "structure contract self view type mismatch at balance" in denied["message"], denied

        native = client.call("apply_change_set", apply_request(workspace_id, authored["revision"], "stateful-native", [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "read", "signature": "(account: Structure<exact_state.Account>) -> I64",
             "canonical_body": "{ account.balance }", "provided_contract": local("plain"), **SCOPE},
            {"op": "put_interface", "id": "public_reader", "name": "read", "public_contract": local("plain")},
            {"op": "bind", "interface": local("public_reader"), "implementation": local("read"),
             "expected_implementation": None, **SCOPE},
        ]), succeeds=False)
        assert "exact state observers require a private implementation" in native["message"], native

        verified = client.call("verify_workspace", scope(authored))
        assert verified["report"]["ok"] and not verified["failures"], verified
        report = verified["report"]["report"]
        compatibility = {row["contract_hash"]: row for row in report["state_compatibility_checks"]}
        assert compatibility.keys() == {ids["account_rules"], ids["domain"]}, compatibility
        assert all(row["status"] == "VERIFIED" for row in compatibility.values()), compatibility
        domain_paths = {(row["role"], tuple(row["path"])) for row in compatibility[ids["domain"]]["witness"]}
        assert domain_paths == {("source", ("balance",)), ("destination", ("balance",)),
                                ("ledger", ("source", "balance"))}, domain_paths
        composed, = report["state_composition_checks"]
        assert composed["status"] == "VERIFIED" and composed["struct_impl_hash"] == ids["ledger"], composed
        assert {tuple(row["component_path"]) for row in composed["rules"]} == {("source",), ("destination",)}, composed
        assert report["state_mutation_checks"] == [] and report["managed_region_checks"] == [], report
        committed = client.call("commit_workspace", scope(authored))

        reopened = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        contradicted = client.call("apply_change_set", apply_request(reopened["workspace_id"], reopened["revision"], "contradiction", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            contract("impossible", "domain", [role("source", ids["account"])], [
                rule("invariant", "transaction_commit", binary("ge", source_balance, ZERO)),
                rule("invariant", "transaction_commit", binary("lt", source_balance, ZERO)),
            ]),
        ]))
        refused = client.call("commit_workspace", scope(contradicted), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        failure, = refused["verification"]["failures"]
        assert failure["kind"] == "incompatible-state-invariants", failure
        assert failure["evidence"]["contract_hash"] == contradicted["identities"]["impossible"], failure
        assert len(failure["evidence"]["conflicting_rule_hashes"]) == 2, failure

    with server(executable, root / "exact-state-import") as client:
        restored = client.call("import_package", {"path": committed["package_path"]})
        assert restored["snapshot_id"] == committed["snapshot_id"], restored
        uri = f'llmlang://snapshot/{restored["snapshot_id"]}/object'
        account = read_object(client, f'{uri}/structures/{ids["account"]}')
        assert account["row"]["contract_hash"] == ids["account_rules"], account
        assert any(edge["uri"] == f'{uri}/contracts/{ids["account_rules"]}' for edge in account["outgoing"]), account
        account_contract = read_object(client, f'{uri}/contracts/{ids["account_rules"]}')
        domain = read_object(client, f'{uri}/contracts/{ids["domain"]}')
        for node, expected_rules in ((account_contract, account_rules["rules"]), (domain, domain_rules)):
            rules = [read_object(client, edge["uri"])["row"] for edge in node["incoming"]
                     if "/contract_rules/" in edge["uri"]]
            assert len(rules) == len(expected_rules), rules
            assert all({key: row[key] for key in ("kind", "check_boundary", "predicate")} in expected_rules
                       for row in rules), rules
        assert domain["row"]["state_signature"]["roles"] == [role("source", ids["account"]),
            role("destination", ids["account"]), role("ledger", ids["ledger"])], domain
        assert {edge["uri"] for edge in domain["outgoing"]} == {f'{uri}/structures/{ids["account"]}',
                                                                 f'{uri}/structures/{ids["ledger"]}'}, domain


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server_executable", type=Path)
    args = parser.parse_args()
    with run_timing.run("exact-state-contracts"), TemporaryDirectory() as directory:
        check_exact_state_contracts(args.server_executable.resolve(), Path(directory))
