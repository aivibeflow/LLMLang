"""Check invariant evidence before a named private exact record observation."""

import argparse
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from exact_construction_target import factory
from exact_layout_target import EDITION, SCOPE, TARGET
from exact_state_contract_target import PACKAGE, ZERO, contract, record, rule
from mcp_e2e import apply_request, local, published_verification_runs, scope, server
import run_timing
from state_mutation_target import binary, field


def observer_call(observer, plain, balance, alias=False):
    binding = "let alias = state;" if alias else ""
    argument = "alias" if alias else "state"
    return f'''{{ let state = record::{PACKAGE}::Envelope {{
        account: record::{PACKAGE}::Account {{ balance: {balance}i64, port: 0x1234u16 }},
    }}; {binding} call("{observer}", "{plain}", {argument}) }}'''


def staged_call(observer, plain, initial, updated, prefix=""):
    return f'''{{ let mut state = record::{PACKAGE}::{prefix}Envelope {{
        account: record::{PACKAGE}::{prefix}Account {{ balance: {initial}i64, port: 0x1234u16 }},
    }}; let balance: &mut I64 = &mut state.account.balance;
    *balance = {updated}i64; call("{observer}", "{plain}", state) }}'''


def assert_transition_pins(row, ids, declaration):
    assert row["struct_impl_hash"] == ids[declaration], row
    assert row["type_hash"] == ids[f"{declaration}_type"] and row["layout_hash"] == ids[f"{declaration}_layout"], row
    assert row["root_struct_impl_hash"] == ids["transition_envelope"], row
    assert row["root_type_hash"] == ids["transition_envelope_type"], row
    assert row["root_layout_hash"] == ids["transition_envelope_layout"], row
    assert row["callee_impl_hash"] == ids["transition_observer"] and row["required_contract_hash"] == ids["plain"], row


def check_exact_private_observation(executable, root):
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    accounts = record("account", "Account", [("balance", "I64"), ("port", "U16")],
                      attached=local("account_rules"))
    accounts[1]["fields"] = [{"name": "port", "options": [{"byte_order": "net"}]}]
    envelope_roles = [{"name": "self", "shape": {"fields": [
        {"path": ["account", "port"], "type": "U16"},
        {"path": ["account", "balance"], "type": "I64"},
    ]}}]
    limit = rule("invariant", "write", binary(
        "and", binary("eq", {**field("port"), "path": ["account", "port"]}, {"op": "int", "value": 4660}),
        binary("le", {**field("balance"), "path": ["account", "balance"]}, {"op": "int", "value": 60}),
    ))
    before = {**field("balance", "before"), "path": ["account", "balance"]}
    after = {**field("balance", "after"), "path": ["account", "balance"]}
    bounded_increase = rule("transition", "write", binary(
        "le", after, binary("add", before, {"op": "int", "value": 20}),
    ))
    with server(executable, root / "exact-observation-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        declared = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "observer", [
            {"op": "set_version", "version": "1", "expected_version": None}, plain,
            contract("account_rules", "structure", [{"name": "self", "shape": {"fields": [
                {"path": ["balance"], "type": "I64"},
            ]}}], [rule("invariant", "operation_exit", binary("ge", field("balance"), ZERO))]),
            contract("transition_rules", "structure", [{"name": "self", "shape": {"fields": [
                {"path": ["balance"], "type": "I64"},
            ]}}], [rule("invariant", "operation_exit", binary("ge", field("balance"), ZERO)),
                   rule("transition", "operation_exit", binary("le", field("balance", "before"), field("balance", "after")))]),
            contract("envelope_rules", "structure", envelope_roles, [limit]),
            contract("transition_envelope_rules", "structure", envelope_roles, [limit, bounded_increase]),
            *accounts,
            *record("envelope", "Envelope", [("account", {"struct_impl_hash": local("account")})],
                    [("account", local("account_layout"))], attached=local("envelope_rules")),
            *record("transition_account", "TransitionAccount", [("balance", "I64"), ("port", "U16")],
                    attached=local("transition_rules")),
            *record("transition_envelope", "TransitionEnvelope", [("account", {"struct_impl_hash": local("transition_account")})],
                    [("account", local("transition_account_layout"))], attached=local("transition_envelope_rules")),
            {"op": "put_function", "id": "observer", "signature": f"(value: Structure<{PACKAGE}.Envelope>) -> U16",
             "canonical_body": "{ value.account.port }", "provided_contract": local("plain"), **SCOPE},
            {"op": "put_function", "id": "balance_observer", "signature": f"(value: Structure<{PACKAGE}.Envelope>) -> I64",
             "canonical_body": "{ value.account.balance }", "provided_contract": local("plain"), **SCOPE},
            {"op": "put_function", "id": "transition_observer",
             "signature": f"(value: Structure<{PACKAGE}.TransitionEnvelope>) -> I64",
             "canonical_body": "{ value.account.balance }", "provided_contract": local("plain"), **SCOPE},
        ]))
        ids = declared["identities"]
        direct = client.call("apply_change_set", apply_request(workspace["workspace_id"], declared["revision"], "untrusted-c", [
            plain, {"op": "put_interface", "id": "direct_api", "name": "direct", "public_contract": local("plain")},
            {"op": "bind", "interface": local("direct_api"), "implementation": ids["observer"],
             "expected_implementation": None, **SCOPE},
            {"op": "put_export", "interface": local("direct_api"),
             "declaration": {"abi": TARGET["abi"], "symbol": "llmlang_c_exact_direct"}},
        ]), succeeds=False)
        assert "exact state observers require a private implementation" in direct["message"], direct

        authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], declared["revision"], "call-observer", [
            plain, *factory("observe", observer_call(ids["observer"], ids["plain"], 42), "() -> U16"),
            {"op": "put_export", "interface": local("observe_api"),
             "declaration": {"abi": TARGET["abi"], "symbol": "llmlang_c_exact_observe"}},
            *factory("observe_staged", staged_call(ids["balance_observer"], ids["plain"], 42, 59), "() -> I64"),
            {"op": "put_export", "interface": local("observe_staged_api"),
             "declaration": {"abi": TARGET["abi"], "symbol": "llmlang_c_exact_staged_balance"}},
            *factory("observe_transition", staged_call(ids["transition_observer"], ids["plain"], 42, 57, "Transition"),
                     "() -> I64"),
            {"op": "put_export", "interface": local("observe_transition_api"),
             "declaration": {"abi": TARGET["abi"], "symbol": "llmlang_c_exact_transition_balance"}},
        ]))
        verified = client.call("verify_workspace", scope(authored))
        assert verified["report"]["ok"] and not verified["failures"], verified
        checks = verified["report"]["report"]["state_construction_checks"]
        proofs = [row for row in checks if row["implementation_hash"] == authored["identities"]["observe"]]
        assert {tuple(row["component_path"]) for row in proofs} == {(), ("account",)} and len(proofs) == 2, proofs
        for row in proofs:
            name = "account" if row["component_path"] else "envelope"
            assert row["implementation_hash"] == authored["identities"]["observe"], row
            assert row["check_boundary"] == "observation" and row["step"] == 2, row
            assert row["callee_impl_hash"] == ids["observer"] and row["required_contract_hash"] == ids["plain"], row
            assert row["reads"] == [["account", "port"]], row
            assert row["root_type_hash"] == ids["envelope_type"] and row["root_layout_hash"] == ids["envelope_layout"], row
            assert row["type_hash"] == ids[f"{name}_type"] and row["layout_hash"] == ids[f"{name}_layout"], row
        staged = [row for row in checks if row["implementation_hash"] == authored["identities"]["observe_staged"]]
        assert len(staged) == 5, staged
        observed = [row for row in staged if row["check_boundary"] == "observation"]
        assert {tuple(row["component_path"]) for row in observed} == {(), ("account",)}, observed
        for row in observed:
            name = "account" if row["component_path"] else "envelope"
            field_name = "balance" if row["component_path"] else "account.balance"
            assert row["step"] == 4 and row["writes"] == row["reads"] == [["account", "balance"]], row
            assert row["state"][field_name] == 59 and row["before"][field_name] == 42, row
            assert row["callee_impl_hash"] == ids["balance_observer"] and row["required_contract_hash"] == ids["plain"], row
            assert row["type_hash"] == ids[f"{name}_type"] and row["layout_hash"] == ids[f"{name}_layout"], row
        write, = [row for row in staged if row["kind"] == "structure_mutation"]
        assert write["check_boundary"] == "write" and write["step"] == 3 and write["component_path"] == [], write
        transition_impl = authored["identities"]["observe_transition"]
        transitions = [row for row in checks if row["implementation_hash"] == transition_impl
                       and row.get("rule_kind") == "transition"]
        assert {(tuple(row["component_path"]), row["check_boundary"]) for row in transitions} == {
            ((), "write"), (("account",), "operation_exit"),
        } and len(transitions) == 2, transitions
        for row in transitions:
            declaration = "transition_account" if row["component_path"] else "transition_envelope"
            entry_contract = "transition_rules" if row["component_path"] else "transition_envelope_rules"
            balance = "balance" if row["component_path"] else "account.balance"
            assert row["status"] == "VERIFIED" and row["contract_hash"] == ids[entry_contract], row
            assert row["before"][balance] == 42 and row["after"][balance] == 57, row
            assert row.get("step") == (3 if row["check_boundary"] == "write" else None), row
            assert_transition_pins(row, ids, declaration)
        committed = client.call("commit_workspace", scope(authored))
        receipts = {obligation["verificationContextHash"] for run, obligation in published_verification_runs(committed["package_path"])
                    if run["status"] == "VERIFIED" and obligation["kind"] == "structure_contract_check"
                    and obligation["callerImplHash"] == authored["identities"]["observe_staged"]}
        assert len(receipts) == 5, receipts
        transition_receipts = {obligation["verificationContextHash"]
                               for run, obligation in published_verification_runs(committed["package_path"])
                               if run["status"] == "VERIFIED" and obligation["kind"] == "structure_contract_check"
                               and obligation["callerImplHash"] == transition_impl}
        assert len(transition_receipts) == 7, transition_receipts

        reopened = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        version = {"op": "set_version", "version": "2", "expected_version": "1"}
        alias = client.call("apply_change_set", apply_request(reopened["workspace_id"], reopened["revision"], "alias", [
            version, plain, *factory("alias", observer_call(ids["observer"], ids["plain"], 42, alias=True), "() -> U16"),
        ]), succeeds=False)
        assert "require an admitted state and cleanup model" in alias["message"], alias
        untyped = client.call("apply_change_set", apply_request(reopened["workspace_id"], reopened["revision"], "untyped-write", [
            version, plain, *factory("untyped", staged_call(ids["balance_observer"], ids["plain"], 42, 59)
                                     .replace("balance: &mut I64", "balance"), "() -> I64"),
        ]), succeeds=False)
        assert "require an admitted state and cleanup model" in untyped["message"], untyped
        forged = client.call("apply_change_set", apply_request(reopened["workspace_id"], reopened["revision"], "wrong-contract", [
            version, plain, *factory("forged", observer_call(ids["observer"], ids["account_rules"], 42), "() -> U16"),
        ]), succeeds=False)
        assert "require an admitted state and cleanup model" in forged["message"], forged
        invalid = client.call("apply_change_set", apply_request(reopened["workspace_id"], reopened["revision"], "unsafe-observation", [
            version, plain, *factory("invalid", observer_call(ids["observer"], ids["plain"], -1), "() -> U16"),
            *factory("invalid_staged", staged_call(ids["balance_observer"], ids["plain"], 42, -1), "() -> I64"),
            *factory("invalid_write", staged_call(ids["balance_observer"], ids["plain"], 42, 80), "() -> I64"),
            *factory("invalid_initial", staged_call(ids["balance_observer"], ids["plain"], -1, 7), "() -> I64"),
            *factory("invalid_transition_exit", staged_call(ids["transition_observer"], ids["plain"], 42, 41, "Transition"),
                     "() -> I64"),
            *factory("invalid_transition_write", staged_call(ids["transition_observer"], ids["plain"], 20, 59, "Transition"),
                     "() -> I64"),
        ]))
        rejected = client.call("commit_workspace", scope(invalid), succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        failed_ids = invalid["identities"]
        failures = {(row["evidence"]["implementation_hash"], row["kind"]): row
                    for row in rejected["verification"]["failures"]}
        assert len(failures) == len(rejected["verification"]["failures"]), rejected
        assert failures.keys() == {
            (failed_ids["invalid"], "state-invariant-on-observation"),
            (failed_ids["invalid_staged"], "state-invariant-on-observation"),
            (failed_ids["invalid_write"], "state-invariant-on-observation"),
            (failed_ids["invalid_write"], "state-contract-on-mutation"),
            (failed_ids["invalid_initial"], "state-invariant-on-construction"),
            (failed_ids["invalid_transition_exit"], "state-contract-on-mutation"),
            (failed_ids["invalid_transition_write"], "state-contract-on-mutation"),
        }, failures
        failure = failures[(failed_ids["invalid"], "state-invariant-on-observation")]
        evidence = failure["evidence"]
        assert failure["kind"] == "state-invariant-on-observation", failure
        assert evidence["component_path"] == ["account"] and evidence["state"] == {"balance": -1, "port": 4660}, evidence
        assert evidence["callee_impl_hash"] == ids["observer"] and evidence["required_contract_hash"] == ids["plain"], evidence
        staged_failure = failures[(failed_ids["invalid_staged"], "state-invariant-on-observation")]["evidence"]
        assert staged_failure["component_path"] == ["account"], staged_failure
        assert staged_failure["before"]["balance"] == 42 and staged_failure["state"]["balance"] == -1, staged_failure
        assert staged_failure["step"] == 4 and staged_failure["writes"] == [["account", "balance"]], staged_failure
        premature = failures[(failed_ids["invalid_initial"], "state-invariant-on-construction")]["evidence"]
        assert premature["component_path"] == ["account"] and premature["state"]["balance"] == -1, premature
        for phase, boundary, path, declaration, field_name, initial, final in (
            ("exit", "operation_exit", ["account"], "transition_account", "balance", 42, 41),
            ("write", "write", [], "transition_envelope", "account.balance", 20, 59),
        ):
            failure = failures[(failed_ids[f"invalid_transition_{phase}"], "state-contract-on-mutation")]["evidence"]
            assert failure["rule_kind"] == "transition" and failure["check_boundary"] == boundary, failure
            assert failure["component_path"] == path and failure["writes"] == [["account", "balance"]], failure
            assert failure["before"][field_name] == initial and failure["after"][field_name] == final, failure
            assert_transition_pins(failure, ids, declaration)

    source = root / "exact-private-observation.c"
    source.write_text(r'''
#include <assert.h>

int main(void)
{
    assert(llmlang_c_exact_observe() == 0x1234);
    assert(llmlang_c_exact_staged_balance() == 59);
    assert(llmlang_c_exact_transition_balance() == 57);
}
''', encoding="utf-8")
    with server(executable, root / "exact-observation-import") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        assert imported["snapshot_id"] == committed["snapshot_id"], imported
        for optimize in (False, True):
            level = 3 if optimize else 0
            built = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            probe = root / f"exact-private-observation-O{level}"
            with run_timing.step("compiler", f"exact private observation C probe O{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-include", built["header"],
                                source, built["artifact"], "-o", probe], check=True, timeout=30)
            with run_timing.step("process", f"exact private observation C execution O{level}"):
                subprocess.run([probe], check=True, timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server_executable", type=Path)
    args = parser.parse_args()
    with run_timing.run("exact-private-observation"), TemporaryDirectory() as directory:
        check_exact_private_observation(args.server_executable.resolve(), Path(directory))
