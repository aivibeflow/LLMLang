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

        def forward(identifier, implementation, required, argument="owner", *, parameter="owner"):
            return {"op": "put_function", "id": identifier,
                    "signature": f"({parameter}: Structure<{PACKAGE}.Envelope>) -> I64",
                    "canonical_body": f'{{ call("{implementation}", "{required}", {argument}) }}',
                    "provided_contract": local("plain"), **SCOPE}

        budget = 8  # Closed caller edge plus seven private tail forwards.
        implementations = [ids["balance_observer"]]
        composed = declared
        for index in range(1, budget):
            composed = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], composed["revision"], f"forward-observer-{index}", [
                    plain, forward("forward_balance", implementations[-1], ids["plain"]),
                ]))
            implementations.append(composed["identities"]["forward_balance"])
        forward_balance = implementations[-1]
        def ordered_chain(pins):
            return [
                {"callee_impl_hash": pin, "required_contract_hash": ids["plain"], "binding": None}
                for pin in reversed(pins)
            ]

        call_chain = ordered_chain(implementations)
        too_deep = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], composed["revision"], "observer-budget", [
                plain, forward("too_deep", forward_balance, ids["plain"]),
            ]), succeeds=False)
        assert "exact private observation call chain exceeds eight edges" in too_deep["message"], too_deep
        rebound = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], composed["revision"], "publish-intermediate-observer", [
                plain,
                {"op": "put_interface", "id": "public_forward", "name": "public_forward",
                 "public_contract": local("plain")},
                {"op": "bind", "interface": local("public_forward"), "implementation": implementations[3],
                 "expected_implementation": None, **SCOPE},
            ]), succeeds=False)
        assert rebound["code"] == "ValidationFailed", rebound
        mutating = forward("bad_forward", ids["balance_observer"], ids["plain"], "staged")
        mutating["canonical_body"] = mutating["canonical_body"].replace(
            "{ call", "{ let mut staged = owner; staged.account.balance = 0i64; call", 1)
        for label, body in (
            ("wrong-pin", forward("bad_forward", ids["balance_observer"], ids["account_rules"])),
            ("unknown-callee", forward("bad_forward", "f" * 64, ids["plain"])),
            ("escaping-borrow", forward("bad_forward", ids["balance_observer"], ids["plain"], "&owner")),
            ("overlapping-write", mutating),
        ):
            client.call("apply_change_set", apply_request(
                workspace["workspace_id"], composed["revision"], label, [plain, body]), succeeds=False)
        # Reusing the revision also proves all the refused edits left it unchanged.
        authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], composed["revision"], "call-observer", [
            plain, *factory("observe", observer_call(ids["observer"], ids["plain"], 42), "() -> U16"),
            {"op": "put_export", "interface": local("observe_api"),
             "declaration": {"abi": TARGET["abi"], "symbol": "llmlang_c_exact_observe"}},
            *factory("observe_staged", staged_call(forward_balance, ids["plain"], 42, 59), "() -> I64"),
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
            assert "observation_call_chain" not in row, row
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
            assert row["callee_impl_hash"] == forward_balance and row["required_contract_hash"] == ids["plain"], row
            assert row["observation_call_chain"] == call_chain, row
            assert row["type_hash"] == ids[f"{name}_type"] and row["layout_hash"] == ids[f"{name}_layout"], row
        write, = [row for row in staged if row["kind"] == "structure_mutation"]
        assert write["check_boundary"] == "write" and write["step"] == 3 and write["component_path"] == [], write
        assert write["observation_call_chain"] == call_chain, write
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
        def observation_receipts(publication, caller):
            return {obligation["verificationContextHash"]
                    for run, obligation in published_verification_runs(publication["package_path"])
                    if run["status"] == "VERIFIED" and obligation["kind"] == "structure_contract_check"
                    and obligation["callerImplHash"] == caller}

        original_caller = authored["identities"]["observe_staged"]
        receipts = observation_receipts(committed, original_caller)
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
            *factory("invalid_staged", staged_call(forward_balance, ids["plain"], 42, -1), "() -> I64"),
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
        assert staged_failure["callee_impl_hash"] == forward_balance, staged_failure
        assert staged_failure["observation_call_chain"] == call_chain, staged_failure
        assert staged_failure["reads"] == [["account", "balance"]], staged_failure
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

        # Reopen the published baseline in the same daemon, with its receipts already present.
        changed = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        changed = client.call("apply_change_set", apply_request(
            changed["workspace_id"], changed["revision"], "retarget-version", [
                {"op": "set_version", "version": "3", "expected_version": "1"},
            ]))
        midpoint = budget // 2
        retargeted = implementations[:midpoint]
        for index in range(midpoint, budget):
            # Renaming the owned parameter changes the midpoint's identity without changing its behavior.
            argument = "alternate" if index == midpoint else "owner"
            changed = client.call("apply_change_set", apply_request(
                changed["workspace_id"], changed["revision"], f"retarget-observer-{index}", [
                    plain, forward("alternate_forward", retargeted[-1], ids["plain"], argument, parameter=argument),
                ]))
            retargeted.append(changed["identities"]["alternate_forward"])
            assert retargeted[-1] != implementations[index], retargeted
        new_chain = ordered_chain(retargeted)
        assert new_chain[-midpoint:] == call_chain[-midpoint:], new_chain

        new_function, *_ = factory("observe_staged_retarget",
                                   staged_call(retargeted[-1], ids["plain"], 42, 59), "() -> I64")
        changed = client.call("apply_change_set", apply_request(
            changed["workspace_id"], changed["revision"], "retarget-observation", [
                plain, new_function,
                {"op": "bind", "interface": authored["identities"]["observe_staged_api"],
                 "implementation": local("observe_staged_retarget"), "expected_implementation": original_caller, **SCOPE},
            ]))
        changed_caller = changed["identities"]["observe_staged_retarget"]
        assert changed_caller != original_caller
        verified = client.call("verify_workspace", scope(changed))
        assert verified["report"]["ok"] and not verified["failures"], verified
        changed_checks = [row for row in verified["report"]["report"]["state_construction_checks"]
                          if row["implementation_hash"] == changed_caller]
        assert len(changed_checks) == 5, changed_checks
        assert all("verification_run_reuse" not in row for row in changed_checks), changed_checks
        changed_chain_checks = [row for row in changed_checks if "observation_call_chain" in row]
        assert len(changed_chain_checks) == 3, changed_chain_checks
        assert all(row["observation_call_chain"] == new_chain for row in changed_chain_checks), changed_chain_checks
        domain_fields = ("kind", "check_boundary", "component_path", "type_hash", "layout_hash",
                         "root_type_hash", "root_layout_hash", "step", "reads", "writes", "before", "state")
        assert [[row.get(field) for field in domain_fields] for row in changed_checks] == [
            [row.get(field) for field in domain_fields] for row in staged
        ], changed_checks
        new_publication = client.call("commit_workspace", scope(changed))
        new_receipts = observation_receipts(new_publication, changed_caller)
        assert len(new_receipts) == 5 and receipts.isdisjoint(new_receipts), (receipts, new_receipts)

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
        for label, publication in (("original", committed), ("retargeted", new_publication)):
            imported = client.call("import_package", {"path": publication["package_path"]})
            assert imported["snapshot_id"] == publication["snapshot_id"], imported
            for level in (0, 3):
                built = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                                                      "artifact_kind": "c_shared", "optimize": level == 3})
                probe = root / f"exact-private-observation-{label}-O{level}"
                with run_timing.step("compiler", f"exact private observation {label} C probe O{level}"):
                    subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-include", built["header"],
                                    source, built["artifact"], "-o", probe], check=True, timeout=30)
                with run_timing.step("process", f"exact private observation {label} C execution O{level}"):
                    subprocess.run([probe], check=True, timeout=10)


def check_exact_transitive_parent_observation(executable, root):
    transitive = root / "transitive-parent"
    transitive.mkdir()
    check_exact_parent_observation(executable, transitive, transitive=True)


def check_exact_parent_observation(executable, root, *, transitive=False):
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    bases = record("parent", "Parent", [("balance", "I64")], attached=local("parent_rules"))
    parents = ("left", "right")
    paths = {name: [name, "base"] if transitive else [name] for name in parents}
    fields = {name: ".".join([*path, "balance"]) for name, path in paths.items()}
    write_path = [*paths["left"], "balance"]
    branch = []
    if transitive:
        branch = record("branch", "Branch", [], [("base", local("parent_layout"))], attached=local("branch_rules"))
        branch[0]["parents"] = [{"name": "base", "struct_impl_hash": local("parent")}]
        branch.insert(0, contract("branch_rules", "structure", [{"name": "self", "shape": {"fields": [
            {"path": ["base", "balance"], "type": "I64"},
        ]}}], [rule("invariant", "operation_exit", binary(
            "ne", {**field("balance"), "path": ["base", "balance"]}, {"op": "int", "value": 55},
        ))]))
    parent_kind = "branch" if transitive else "parent"
    owner = record("owner", "ParentOwner", [], [(name, local(f"{parent_kind}_layout")) for name in parents],
                   attached=local("owner_rules"))
    owner[0]["parents"] = [{"name": name, "struct_impl_hash": local(parent_kind)} for name in parents]

    def at(name, state="current"):
        return {**field("balance", state), "path": [*paths[name], "balance"]}

    def parent_value(balance):
        base = f"record::{PACKAGE}::Parent {{ balance: {balance}i64 }}"
        return f"record::{PACKAGE}::Branch {{ base: {base} }}" if transitive else base

    def call_body(observer, required, next_balance, mutable=True):
        borrow = "&mut" if mutable else "&"
        return f"""{{ let mut value = record::{PACKAGE}::ParentOwner {{
            left: {parent_value(42)}, right: {parent_value(60)},
        }};
        let parent = {borrow} value.{".".join(paths["left"])};
        parent.balance = {next_balance}i64;
        call("{observer}", "{required}", value) }}"""

    with server(executable, root / "exact-parent-observation-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        declared = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "parent-observer", [
            {"op": "set_version", "version": "1", "expected_version": None}, plain,
            contract("parent_rules", "structure", [{"name": "self", "shape": {"fields": [
                {"path": ["balance"], "type": "I64"},
            ]}}], [rule("invariant", "operation_exit", binary("ge", field("balance"), ZERO))]),
            contract("owner_rules", "structure", [{"name": "self", "shape": {"fields": [
                {"path": [*paths[name], "balance"], "type": "I64"} for name in parents
            ]}}], [
                rule("invariant", "operation_exit", binary("le", at("left"), at("right"))),
                rule("transition", "write", binary("le", at("left", "after"),
                     binary("add", at("left", "before"), {"op": "int", "value": 20}))),
            ]),
            *bases, *branch, *owner,
            {"op": "put_function", "id": "parent_observer", "signature": f"(value: Structure<{PACKAGE}.ParentOwner>) -> I64",
             "canonical_body": f"{{ value.{fields['left']} }}", "provided_contract": local("plain"), **SCOPE},
        ]))
        ids = declared["identities"]
        observer, required = ids["parent_observer"], ids["plain"]
        authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], declared["revision"], "parent-write", [
            plain, *factory("parent_read", call_body(observer, required, 59), "() -> I64"),
            {"op": "put_export", "interface": local("parent_read_api"),
             "declaration": {"abi": TARGET["abi"], "symbol": "llmlang_c_exact_parent_read"}},
        ]))
        verified = client.call("verify_workspace", scope(authored))
        assert verified["report"]["ok"] and not verified["failures"], verified
        checks = verified["report"]["report"]["state_construction_checks"]
        observed = {tuple(row["component_path"]): row for row in checks if row["check_boundary"] == "observation"}
        types = {(): "owner", **{tuple(paths[name]): "parent" for name in parents}}
        if transitive:
            types.update({(name,): "branch" for name in parents})
        assert observed.keys() == types.keys(), observed
        for path, kind in types.items():
            row = observed[path]
            assert row["status"] == "VERIFIED" and row["implementation_hash"] == authored["identities"]["parent_read"], row
            assert row["type_hash"] == ids[f"{kind}_type"] and row["layout_hash"] == ids[f"{kind}_layout"], row
            assert row["contract_hash"] == ids[f"{kind}_rules"], row
            assert row["root_type_hash"] == ids["owner_type"] and row["root_layout_hash"] == ids["owner_layout"], row
            assert (row["callee_impl_hash"], row["required_contract_hash"]) == (observer, required), row
            assert row["step"] == 4 and row["reads"] == [write_path], row
        assert observed[()]["state"] == {fields["left"]: 59, fields["right"]: 60}, observed
        for name, balance in (("left", 59), ("right", 60)):
            assert observed[tuple(paths[name])]["state"] == {"balance": balance}, observed
            if transitive:
                assert observed[(name,)]["state"] == {"base.balance": balance}, observed
        mutation, = [row for row in checks if row["kind"] == "structure_mutation"]
        assert mutation["step"] == 3 and mutation["writes"] == [write_path], mutation
        assert mutation["before"] == {fields["left"]: 42, fields["right"]: 60}, mutation
        assert mutation["after"] == {fields["left"]: 59, fields["right"]: 60}, mutation
        committed = client.call("commit_workspace", scope(authored))

    source = root / "exact-parent-observation.c"
    source.write_text("#include <assert.h>\nint main(void) { assert(llmlang_c_exact_parent_read() == 59); }\n",
                      encoding="utf-8")
    with server(executable, root / "exact-parent-observation-import") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        if transitive:
            workspace = client.call("open_workspace", {"snapshot_id": snapshot})
            view = {"workspace_id": workspace["workspace_id"]}
            before = client.call("inspect_workspace", view)
            body = call_body(observer, required, 59).replace(
                "parent.balance = 59i64;",
                "let other = &mut value.left; parent.balance = 59i64; other.base.balance = 58i64;",
            )
            refused = client.call("apply_change_set", apply_request(view["workspace_id"], workspace["revision"], "overlap", [
                {"op": "set_version", "version": "overlap", "expected_version": "1"}, plain,
                *factory("overlap", body, "() -> I64"),
            ]), succeeds=False)
            assert "require an admitted state and cleanup model" in refused["message"], refused
            assert client.call("inspect_workspace", view) == before
        invariant_refusals = [(-1, paths["left"]), (61, [])]
        if transitive:
            invariant_refusals.append((55, ["left"]))
        for value, failed_path in invariant_refusals:
            workspace = client.call("open_workspace", {"snapshot_id": snapshot})
            view = {"workspace_id": workspace["workspace_id"]}
            version = {"op": "set_version", "version": f"bad-{value}", "expected_version": "1"}
            before = client.call("inspect_workspace", view)
            shared = client.call("apply_change_set", apply_request(view["workspace_id"], workspace["revision"], "shared", [
                version, plain, *factory("bad_parent", call_body(observer, required, value, mutable=False), "() -> I64"),
            ]), succeeds=False)
            assert "require an admitted state and cleanup model" in shared["message"], shared
            assert client.call("inspect_workspace", view) == before
            edited = client.call("apply_change_set", apply_request(view["workspace_id"], workspace["revision"], "bad-write", [
                version, plain, *factory("bad_parent", call_body(observer, required, value), "() -> I64"),
            ]))
            before = client.call("inspect_workspace", view)
            rejected = client.call("verify_workspace", scope(edited))
            failure, = rejected["failures"]
            assert failure["kind"] == "state-invariant-on-observation", failure
            row = failure["evidence"]
            assert row["implementation_hash"] == edited["identities"]["bad_parent"], row
            assert row["component_path"] == failed_path and row["writes"] == [write_path], row
            field_name = ".".join(write_path[len(failed_path):])
            assert row["before"][field_name] == 42 and row["state"][field_name] == value, row
            assert row["root_type_hash"] == ids["owner_type"] and row["callee_impl_hash"] == observer, row
            refused = client.call("commit_workspace", scope(edited), succeeds=False)
            assert refused["code"] == "VerificationFailed" and refused["verification"]["failures"] == [failure], refused
            assert client.call("inspect_workspace", view) == before and before["snapshot_id"] is None
        for level in (0, 3):
            built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": level == 3})
            probe = root / f"exact-parent-observation-O{level}"
            subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-include", built["header"],
                            source, built["artifact"], "-o", probe], check=True, timeout=30)
            subprocess.run([probe], check=True, timeout=10)


def check_exact_two_parent_observation(executable, root):
    root = Path(root)
    root.mkdir(parents=True, exist_ok=True)
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    base = record("parent", "Parent", [("balance", "I64")], attached=local("parent_rules"))
    owner = record("owner", "TwoParents", [], [(name, local("parent_layout")) for name in ("left", "right")],
                   attached=local("owner_rules"))
    owner[0]["parents"] = [{"name": name, "struct_impl_hash": local("parent")} for name in ("left", "right")]

    def at(parent, state="current"):
        return {**field("balance", state), "path": [parent, "balance"]}

    def body(ids, reverse=False, overlap=False, right_balance=5):
        left = "first.balance = 4i64;"
        right = f"second.balance = {right_balance}i64;"
        writes = f"{right} {left}" if reverse else f"{left} {right}"
        return f'''{{
            let mut value = record::{PACKAGE}::TwoParents {{
                left: record::{PACKAGE}::Parent {{ balance: 2i64 }},
                right: record::{PACKAGE}::Parent {{ balance: 3i64 }},
            }};
            let first = &mut value.left;
            let second = &mut value.{"left" if overlap else "right"};
            {writes}
            call("{ids["observer"]}", "{ids["plain"]}", value)
        }}'''

    with server(executable, root / "author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        declared = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "two-parents", [
            {"op": "set_version", "version": "1", "expected_version": None}, plain,
            contract("parent_rules", "structure", [{"name": "self", "shape": {"fields": [
                {"path": ["balance"], "type": "I64"},
            ]}}], [
                rule("invariant", "write", binary("ge", field("balance"), ZERO)),
                rule("transition", "write", binary("ge", field("balance", "after"), field("balance", "before"))),
            ]),
            contract("owner_rules", "structure", [{"name": "self", "shape": {"fields": [
                {"path": [name, "balance"], "type": "I64"} for name in ("left", "right")
            ]}}], [
                # The right write can reach five only after the left write has also run.
                rule("transition", "write", binary("or",
                    binary("eq", at("right", "before"), at("right", "after")),
                    binary("eq", at("left", "before"), {"op": "int", "value": 4}))),
                rule("invariant", "write", binary("ge", at("right"), ZERO)),
                rule("transition", "operation_exit", binary("eq", at("left", "after"),
                    binary("add", at("left", "before"), {"op": "int", "value": 2}))),
            ]),
            *base, *owner,
            {"op": "put_function", "id": "observer", "signature": f"(value: Structure<{PACKAGE}.TwoParents>) -> I64",
             "canonical_body": "{ value.right.balance }", "provided_contract": local("plain"), **SCOPE},
        ]))
        ids = declared["identities"]
        before = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        client.call("apply_change_set", apply_request(workspace["workspace_id"], declared["revision"], "overlap", [
            plain, *factory("overlap", body(ids, overlap=True), "() -> I64"),
        ]), succeeds=False)
        assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]}) == before
        authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], declared["revision"], "ordered", [
            plain, *factory("ordered", body(ids), "() -> I64"),
            {"op": "put_export", "interface": local("ordered_api"),
             "declaration": {"abi": TARGET["abi"], "symbol": "llmlang_c_exact_ordered_parents"}},
        ]))
        proof = client.call("verify_workspace", scope(authored))
        assert proof["report"]["ok"] and not proof["failures"], proof
        checks = proof["report"]["report"]["state_construction_checks"]
        transitions = [row for row in checks if row.get("rule_kind") == "transition"]
        before_state = {"left.balance": 2, "right.balance": 3}
        midpoint = {"left.balance": 4, "right.balance": 3}
        final_state = {"left.balance": 4, "right.balance": 5}
        adjacent = {row["step"]: (row["before"], row["after"], row["writes"]) for row in transitions
                    if row["check_boundary"] == "write" and row["component_path"] == []}
        assert adjacent == {4: (before_state, midpoint, [["left", "balance"]]),
                            5: (midpoint, final_state, [["right", "balance"]])}, adjacent
        exit_check, = [row for row in transitions if row["check_boundary"] == "operation_exit"]
        assert (exit_check["before"], exit_check["after"]) == (before_state, final_state), exit_check
        for step, parent, old_balance, new_balance in ((4, "left", 2, 4), (5, "right", 3, 5)):
            parent_checks = [row for row in checks if row["kind"] == "structure_mutation"
                             and row["component_path"] == [parent] and row["step"] == step]
            assert {row["rule_kind"] for row in parent_checks} == {"invariant", "transition"}, parent_checks
            for row in parent_checks:
                assert (row["type_hash"], row["layout_hash"]) == (ids["parent_type"], ids["parent_layout"]), row
            transition, = [row for row in parent_checks if row["rule_kind"] == "transition"]
            assert (transition["before"], transition["after"]) == ({"balance": old_balance}, {"balance": new_balance}), transition
        observation, = [row for row in checks if row["check_boundary"] == "observation" and row["component_path"] == []]
        assert (observation["step"], observation["state"], observation["reads"]) == (
            6, final_state, [["right", "balance"]]), observation
        committed = client.call("commit_workspace", scope(authored))

    source = root / "ordered-parents.c"
    source.write_text("#include <assert.h>\nint main(void) { assert(llmlang_c_exact_ordered_parents() == 5); }\n")
    with server(executable, root / "fresh") as client:
        loaded = client.call("import_package", {"path": committed["package_path"]})
        assert loaded["snapshot_id"] == committed["snapshot_id"], loaded
        opened = client.call("open_workspace", {"snapshot_id": loaded["snapshot_id"]})
        reversed_edit = client.call("apply_change_set", apply_request(opened["workspace_id"], opened["revision"], "reversed", [
            {"op": "set_version", "version": "2", "expected_version": "1"}, plain,
            *factory("reversed", body(ids, reverse=True), "() -> I64"),
        ]))
        view = {"workspace_id": opened["workspace_id"]}
        before = client.call("inspect_workspace", view)
        rejected = client.call("verify_workspace", scope(reversed_edit))
        failure, = [row for row in rejected["failures"]
                    if row["evidence"]["implementation_hash"] == reversed_edit["identities"]["reversed"]]
        evidence = failure["evidence"]
        assert failure["kind"] == "state-contract-on-mutation" and evidence["step"] == 4, failure
        assert evidence["before"] == before_state and evidence["after"] == {"left.balance": 2, "right.balance": 5}, failure
        assert evidence["root_type_hash"] == ids["owner_type"] and evidence["writes"] == [["right", "balance"]], failure
        failed = client.call("commit_workspace", scope(reversed_edit), succeeds=False)
        assert failed["code"] == "VerificationFailed" and client.call("inspect_workspace", view) == before, failed
        # The right parent alone refuses a decrease. Both enclosing transitions still hold.
        parent = client.call("open_workspace", {"snapshot_id": loaded["snapshot_id"]})
        declined = client.call("apply_change_set", apply_request(parent["workspace_id"], parent["revision"], "right-decrease", [
            {"op": "set_version", "version": "3", "expected_version": "1"}, plain,
            *factory("right_decrease", body(ids, right_balance=2), "() -> I64"),
        ]))
        view = {"workspace_id": parent["workspace_id"]}
        before = client.call("inspect_workspace", view)
        report = client.call("verify_workspace", scope(declined))
        failure, = report["failures"]
        row = failure["evidence"]
        assert failure["kind"] == "state-contract-on-mutation" and row["rule_kind"] == "transition", failure
        assert row["implementation_hash"] == declined["identities"]["right_decrease"], row
        assert (row["step"], row["component_path"], row["writes"]) == (5, ["right"], [["right", "balance"]]), row
        assert (row["before"], row["after"]) == ({"balance": 3}, {"balance": 2}), row
        assert (row["contract_hash"], row["type_hash"], row["layout_hash"], row["root_type_hash"]) == (
            ids["parent_rules"], ids["parent_type"], ids["parent_layout"], ids["owner_type"]), row
        enclosing = [check for check in report["report"]["report"]["state_construction_checks"]
                     if check["implementation_hash"] == row["implementation_hash"] and check["component_path"] == []]
        assert enclosing and all(check["status"] == "VERIFIED" for check in enclosing), enclosing
        failed = client.call("commit_workspace", scope(declined), succeeds=False)
        assert failed["code"] == "VerificationFailed" and failed["verification"]["failures"] == [failure], failed
        assert client.call("inspect_workspace", view) == before and before["snapshot_id"] is None
        for level in (0, 3):
            built = client.call("build_package", {"snapshot_id": loaded["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": level == 3})
            probe = root / f"ordered-parents-O{level}"
            subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-include", built["header"],
                            source, built["artifact"], "-o", probe], check=True, timeout=30)
            subprocess.run([probe], check=True, timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server_executable", type=Path)
    args = parser.parse_args()
    with run_timing.run("exact-private-observation"), TemporaryDirectory() as directory:
        check_exact_private_observation(args.server_executable.resolve(), Path(directory))
        check_exact_parent_observation(args.server_executable.resolve(), Path(directory))
        check_exact_transitive_parent_observation(args.server_executable.resolve(), Path(directory))
        check_exact_two_parent_observation(args.server_executable.resolve(), Path(directory) / "exact-two-parents")
