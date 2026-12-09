"""Verify and run a managed transfer pinned to an exact host layout."""

import json
import runpy
import subprocess
from pathlib import Path

from exact_layout_target import exported
from managed_layout_migration import PACKAGE
from mcp_e2e import apply_request, local, read_object, scope, server
from run_timing import step


def sequence_domain(managed, ids):
    domain = managed["transfer_contract"]()
    domain["id"] = "sequence_domain"
    for role in domain["state_signature"]["roles"]:
        role["shape"]["struct_impl_hash"] = ids["journal" if role["name"] == "journal" else "account"]
    binary, integer, field = (managed[key] for key in ("binary", "integer", "field"))

    def balance(role, state):
        return field(role, "balance", state)

    def journal(name, state="current"):
        return field("journal", name, state)

    def rule(kind, predicate):
        return {"kind": kind, "check_boundary": "transaction_commit", "predicate": predicate}

    domain["rules"] = [
        rule("invariant", binary("eq", journal("debit"), journal("credit"))),
        rule("invariant", binary("or",
            binary("and", binary("eq", journal("entries"), integer(0)),
                   binary("eq", journal("debit"), integer(0))),
            binary("and", binary("ge", journal("entries"), integer(1)),
                   binary("and", binary("le", journal("entries"), integer(2)),
                          binary("gt", journal("debit"), integer(0)))))),
        rule("transition", binary("eq", journal("entries", "after"),
                                  binary("add", journal("entries", "before"), integer(1)))),
        rule("transition", binary("eq", journal("debit", "after"),
                                  binary("sub", balance("source", "before"), balance("source", "after")))),
        rule("transition", binary("eq", journal("credit", "after"),
                                  binary("sub", balance("destination", "after"), balance("destination", "before")))),
        rule("transition", binary("eq",
            binary("add", balance("source", "before"), balance("destination", "before")),
            binary("add", balance("source", "after"), balance("destination", "after")))),
    ]
    return domain


def sequence_body(domain, ledger):
    read = """region_read(&region, |view| (
        view.source.balance, view.destination.balance, view.journal.entries, view.journal.debit, view.journal.credit,
    ))"""
    return f'''{{
        match region_admit("{domain}", "{ledger}", record::{PACKAGE}::Ledger {{
            source: record::{PACKAGE}::Account {{ balance: 9u64 }},
            destination: record::{PACKAGE}::Account {{ balance: 4u64 }},
            journal: record::{PACKAGE}::Journal {{ entries: 0i64, debit: 0u64, credit: 0u64 }},
            amount: 2u64,
            journal_credit: if inject_failure {{ 0u64 }} else {{ 2u64 }},
        }}, [("source", "source"), ("destination", "destination"), ("journal", "journal")]) {{
            Some(mut region) => {{
                let first = region_update(&mut region, 1i64, |draft, entries| {{
                    draft.source.balance = draft.source.balance - 3u64;
                    draft.destination.balance = draft.destination.balance + 3u64;
                    draft.journal.entries = entries;
                    draft.journal.debit = 3u64;
                    draft.journal.credit = 3u64;
                    true
                }});
                let (first_source, first_destination, first_entries, first_debit, first_credit) = {read};
                if !first || first_source != 6u64 || first_destination != 7u64
                    || first_entries != 1i64 || first_debit != 3u64 || first_credit != 3u64
                {{
                    return record::{PACKAGE}::TransferResult {{
                        status: 5i32, source: first_source, destination: first_destination,
                        entries: first_entries, debit: first_debit, credit: first_credit,
                    }};
                }}
                let second = region_update(&mut region, 2i64, |draft, entries| {{
                    draft.source.balance = draft.source.balance - draft.amount;
                    draft.destination.balance = draft.destination.balance + draft.amount;
                    draft.journal.entries = entries;
                    draft.journal.debit = draft.amount;
                    draft.journal.credit = draft.journal_credit;
                    true
                }});
                let (source, destination, entries, debit, credit) = {read};
                record::{PACKAGE}::TransferResult {{
                    status: if second {{ 0i32 }} else {{ 4i32 }},
                    source: source, destination: destination, entries: entries, debit: debit, credit: credit,
                }}
            }},
            None => record::{PACKAGE}::TransferResult {{
                status: 5i32, source: 9u64, destination: 4u64, entries: 0i64, debit: 0u64, credit: 0u64,
            }},
        }}
    }}'''


def scalar_balance_body(domain, ledger):
    return f"""{{
        match region_admit("{domain}", "{ledger}", record::{PACKAGE}::Ledger {{
            source: record::{PACKAGE}::Account {{ balance: 9u64 }},
            destination: record::{PACKAGE}::Account {{ balance: 4u64 }},
            journal: record::{PACKAGE}::Journal {{ entries: 0i64, debit: 0u64, credit: 0u64 }},
            amount: 3u64,
            journal_credit: if inject_failure {{ 0u64 }} else {{ 3u64 }},
        }}, [("source", "source"), ("destination", "destination"), ("journal", "journal")]) {{
            Some(mut region) => {{
                region_update(&mut region, 1i64, |draft, entries| {{
                    draft.source.balance = draft.source.balance - draft.amount;
                    draft.destination.balance = draft.destination.balance + draft.amount;
                    draft.journal.entries = entries;
                    draft.journal.debit = draft.amount;
                    draft.journal.credit = draft.journal_credit;
                    true
                }});
                region_read(&region, |view| view.destination.balance)
            }},
            None => 0u64,
        }}
    }}"""


def journal_only_domain(managed, ids):
    domain = managed["transfer_contract"]()
    domain["id"] = "journal_only_domain"
    field, binary = managed["field"], managed["binary"]
    for role in domain["state_signature"]["roles"]:
        role["shape"]["struct_impl_hash"] = ids["journal" if role["name"] == "journal" else "account"]
    domain["rules"] = [
        {"kind": "invariant", "check_boundary": "transaction_commit",
         "predicate": binary("eq", field("journal", "debit"), field("journal", "credit"))},
        *({"kind": "transition", "check_boundary": "transaction_commit",
           "predicate": binary("eq", field(role, "balance", "before"), field(role, "balance", "after"))}
          for role in ("source", "destination")),
    ]
    return domain


def journal_only_body(domain, ledger, *, observe_journal=False):
    update = """region_update(&mut region, 1i64, |draft, entries| {
        draft.journal.entries = entries;
        draft.journal.debit = 1u64;
        draft.journal.credit = draft.journal_credit;
        true
    })"""
    outcome = f"{{ {update}; region_read(&region, |view| view.journal.debit) }}" if observe_journal else update
    refused = "0u64" if observe_journal else "false"
    return f"""{{ match region_admit("{domain}", "{ledger}", record::{PACKAGE}::Ledger {{
        source: record::{PACKAGE}::Account {{ balance: 9u64 }},
        destination: record::{PACKAGE}::Account {{ balance: 4u64 }},
        journal: record::{PACKAGE}::Journal {{ entries: 0i64, debit: 0u64, credit: 0u64 }},
        amount: 0u64,
        journal_credit: if inject_failure {{ 0u64 }} else {{ 1u64 }},
    }}, [("source", "source"), ("destination", "destination"), ("journal", "journal")]) {{
        Some(mut region) => {outcome},
        None => {refused},
    }} }}"""


def signed_journal_body(domain, ledger):
    # The credit mismatch refuses the update after staging the positive entry count.
    return (journal_only_body(domain, ledger, observe_journal=True)
            .replace("view.journal.debit", "view.journal.entries")
            .replace("entries: 0i64", "entries: -7i64")
            .replace("None => 0u64", "None => -8i64"))


def alternative_journal_layout(ids, abi):
    # Keep both declarations and all role bindings identical, but change one nested encoding.
    return [
        {"op": "put_structure_layout", "id": "network_journal_layout", "structure": ids["journal"],
         "target_abi_profile": abi, "fields": [{"name": "debit", "options": [{"byte_order": "net"}]}]},
        {"op": "put_structure_type", "id": "network_journal_type", "layout": local("network_journal_layout")},
        {"op": "put_structure_layout", "id": "network_ledger_layout", "structure": ids["ledger"],
         "target_abi_profile": abi, "fields": [
             {"name": member, "options": [{"layout_hash": layout}]}
             for member, layout in (("source", ids["account_layout"]), ("destination", ids["account_layout"]),
                                    ("journal", local("network_journal_layout")))
         ]},
        {"op": "put_structure_type", "id": "network_ledger_type", "layout": local("network_ledger_layout")},
    ]


def check_imported_managed_view_pins(client, snapshot, ids, alternate, source):
    objects = f"llmlang://snapshot/{snapshot}/object"
    host_type, network_type = ids["ledger_type"], alternate["network_ledger_type"]
    assert host_type != network_type
    for kind, type_hash, layout_hash, journal_layout in (
        ("host", host_type, ids["ledger_layout"], ids["journal_layout"]),
        ("network", network_type, alternate["network_ledger_layout"], alternate["network_journal_layout"]),
    ):
        row = read_object(client, f"{objects}/structure_types/{type_hash}")["row"]
        assert row == {"type_hash": type_hash, "layout_hash": layout_hash}, (kind, row)
        layout = read_object(client, f"{objects}/structure_layouts/{layout_hash}")["row"]
        assert layout["struct_impl_hash"] == ids["ledger"], (kind, layout)
        assert layout["layout_descriptor"]["fields"]["journal"]["layout_hash"] == journal_layout, (kind, layout)

    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    view = {"workspace_id": workspace["workspace_id"]}
    before = client.call("inspect_workspace", view)
    other_pin = source.replace(host_type, network_type, 1)
    matching_candidate = (other_pin
                          .replace(f"record::{PACKAGE}::Ledger", f"Record_{network_type}")
                          .replace(f"record::{PACKAGE}::Journal", f'Record_{alternate["network_journal_type"]}'))
    for key, body, diagnostic in (
        ("imported-mismatched-layout", other_pin, "managed admission requires an inline candidate of its exact record revision"),
        ("imported-network-layout", matching_candidate, "exact managed regions require host byte order throughout the record"),
        ("imported-escaping-view", source.replace("|view| view.journal.entries", "|view| &view.journal"),
         "runtime managed reads require an inline field projection"),
    ):
        assert body != source
        rejected = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], key, [
                {"op": "put_function", "id": "unpublished_probe", "arch": "x86_64", "os": "linux",
                 "provided_contract": ids["plain"], "signature": "(inject_failure: Bool) -> I64",
                 "canonical_body": body},
            ],
        ), succeeds=False)
        assert diagnostic in rejected["message"], rejected
        assert client.call("inspect_workspace", view) == before


def check_exact_managed_transfer(executable, root):
    from native_build_e2e import read_package

    root = root / "exact-managed-transfer"
    root.mkdir()
    example = Path(__file__).resolve().parents[3] / "examples" / "0010-balance-transfer" / "managed.py"
    managed = runpy.run_path(str(example))
    with server(executable, root / "exact-transfer-author") as client:
        workspace, ids = managed["author"](client.call, exact=True)
        domain = managed["transfer_contract"]()
        for role in domain["state_signature"]["roles"]:
            role["shape"]["struct_impl_hash"] = ids["journal" if role["name"] == "journal" else "account"]
        destination = managed["field"]("destination", "balance", "after")
        domain["rules"].append({
            "kind": "transition", "check_boundary": "transaction_commit",
            "predicate": managed["binary"]("le", destination, managed["integer"](75)),
        })
        domain["id"] = "limited_domain"
        contract = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["expected_revision"], "runtime-domains",
            [domain, sequence_domain(managed, ids), journal_only_domain(managed, ids),
             *alternative_journal_layout(ids, managed["SYSTEM_V"])],
        ))
        limit = contract["identities"]["limited_domain"]
        sequence = contract["identities"]["sequence_domain"]
        journal = contract["identities"]["journal_only_domain"]
        decision_body = journal_only_body(journal, ids["ledger_type"])
        decision = exported("managed_committed", "(inject_failure: Bool) -> Bool",
                            decision_body, ids["plain"], owner=PACKAGE)
        journal_debit = exported("managed_journal_debit", "(inject_failure: Bool) -> U64",
                                 journal_only_body(journal, ids["ledger_type"], observe_journal=True),
                                 ids["plain"], owner=PACKAGE)
        signed_journal = exported(
            "managed_journal_entries", "(inject_failure: Bool) -> I64",
            signed_journal_body(journal, ids["ledger_type"]), ids["plain"], owner=PACKAGE,
        )
        target = {"arch": "x86_64", "os": "linux"}
        transfer = {"op": "put_function", "id": "sequence", "provided_contract": ids["plain"], **target,
                    "signature": f"(inject_failure: Bool) -> Structure<{PACKAGE}.TransferResult>",
                    "canonical_body": sequence_body(sequence, ids["ledger_type"])}
        escaping = {**transfer, "canonical_body": transfer["canonical_body"].replace(
            "view.source.balance", "&view.source.balance", 1)}
        rejected = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], contract["revision"], "borrowed-tuple-field", [escaping],
        ), succeeds=False)
        assert "runtime managed reads require an inline field projection" in rejected["message"], rejected
        scalar = {"op": "put_function", "id": "scalar_balance", "signature": "(inject_failure: Bool) -> U64",
                  "provided_contract": ids["plain"], "canonical_body": scalar_balance_body(ids["domain"], ids["ledger_type"]),
                  **target}
        view = {"workspace_id": workspace["workspace_id"]}
        before_refusals = client.call("inspect_workspace", view)
        for key, bad_path, diagnostic in (
            ("escaping-scalar", "&view.destination.balance", "runtime managed reads require an inline field projection"),
            ("signed-scalar", "view.journal.entries", "expected `u64`, found `i64`"),
        ):
            bad = {**scalar, "canonical_body": scalar["canonical_body"].replace("view.destination.balance", bad_path)}
            refused = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], contract["revision"], key, [bad],
            ), succeeds=False)
            assert diagnostic in refused["message"], refused
        for key, callback, diagnostic in (
            ("escaping-signed", "|view| &view.journal.entries",
             "runtime managed reads require an inline field projection"),
            ("suspending-signed", "async |view| view.journal.entries",
             "runtime managed reads require an inline field projection"),
            ("wrong-signed-field", "|view| view.journal.debit", "expected `i64`, found `u64`"),
            ("unknown-signed-field", "|view| view.journal.missing", "no field `missing`"),
        ):
            bad = {**signed_journal[0], "canonical_body": signed_journal[0]["canonical_body"].replace(
                "|view| view.journal.entries", callback)}
            refused = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], contract["revision"], key, [bad],
            ), succeeds=False)
            assert diagnostic in refused["message"], refused
        shared_handle = json.dumps({"managed_region": {
            "mode": "shared", "domain_contract_hash": journal,
            "record": {"struct_impl_hash": ids["ledger"]},
            "role_mapping": {"source": "source", "destination": "destination", "journal": "journal"},
        }}, sort_keys=True, separators=(",", ":"))
        journal_body = signed_journal[0]["canonical_body"]
        projection = "region_read(&region, |view| view.journal.entries)"
        for key, override, diagnostic in (
            ("shared-handle-signature", {
                "signature": f"(handle: {shared_handle}) -> I64",
                "canonical_body": "{ region_read(handle, |view| view.journal.entries) }",
            }, "a managed region read requires a synchronous projection of one region to a scalar or record"),
            ("local-shared-update", {
                "canonical_body": journal_body.replace("region_update(&mut region", "region_update_shared(&region"),
            }, "unsupported call in a runtime managed body"),
            ("held-view-body", {
                "canonical_body": journal_body.replace(projection, "region_read(&region, |view| { "
                    "let first = view.source.balance; view.journal.entries })"),
            }, "runtime managed reads require an inline field projection"),
        ):
            assert override["canonical_body"] != journal_body, key
            refused = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], contract["revision"], key, [{**signed_journal[0], **override}],
            ), succeeds=False)
            assert diagnostic in refused["message"], refused
        refused = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], contract["revision"], "unproved-scalar", [
                {"op": "put_contract", "id": "unproved", "rules": [
                    {"kind": "ensures", "predicate": "result == 7"},
                ]},
                {**scalar, "provided_contract": local("unproved")},
            ],
        ), succeeds=False)
        assert "exact-layout function proof rules require a supported body" in refused["message"], refused
        wrong_result = {**decision[0], "canonical_body": decision_body.replace("None => false", "None => 0u64")}
        refused = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], contract["revision"], "wrong-decision-type", [wrong_result],
        ), succeeds=False)
        assert "expected `bool`, found `u64`" in refused["message"], refused
        refused = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], contract["revision"], "unproved-decision", [
                {"op": "put_contract", "id": "claim", "rules": [
                    {"kind": "ensures", "predicate": "result == true"},
                ]},
                {**decision[0], "provided_contract": local("claim")},
            ],
        ), succeeds=False)
        assert "exact-layout function proof rules require a supported body" in refused["message"], refused
        assert client.call("inspect_workspace", view) == before_refusals
        authored = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], contract["revision"], "limited-transfer", [
                {"op": "put_function", "id": "limited", "provided_contract": ids["plain"], **target,
                 "signature": f"(source: U64, destination: U64, amount: U64, inject_failure: Bool) -> Structure<{PACKAGE}.TransferResult>",
                 "canonical_body": managed["transfer_body"](limit, ids["ledger_type"])},
                {"op": "put_interface", "id": "limited_api", "name": "transfer_limited", "public_contract": ids["plain"]},
                {"op": "bind", "interface": local("limited_api"), "implementation": local("limited"),
                 "expected_implementation": None, **target},
                {"op": "put_export", "interface": local("limited_api"),
                 "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer_limited"}},
                transfer,
                {"op": "put_interface", "id": "sequence_api", "name": "transfer_sequence",
                 "public_contract": ids["plain"]},
                {"op": "bind", "interface": local("sequence_api"), "implementation": local("sequence"),
                 "expected_implementation": None, **target},
                {"op": "put_export", "interface": local("sequence_api"),
                 "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer_sequence"}},
                scalar,
                {"op": "put_interface", "id": "scalar_api", "name": "transfer_balance", "public_contract": ids["plain"]},
                {"op": "bind", "interface": local("scalar_api"), "implementation": local("scalar_balance"),
                 "expected_implementation": None, **target},
                {"op": "put_export", "interface": local("scalar_api"),
                 "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer_balance"}},
                *decision, *journal_debit, *signed_journal,
            ],
        ))
        proof = client.call("verify_workspace", scope(authored))["report"]
        assert proof["ok"], proof
        compatibility = proof["report"]["state_compatibility_checks"]
        deferred = {row["contract_hash"] for row in compatibility if row["status"] == "DEFERRED"}
        assert deferred == {ids["domain"], limit, sequence, journal}, compatibility
        implementations = {
            authored["identities"][name]: domain for name, domain in (
                ("limited", limit), ("sequence", sequence), ("scalar_balance", ids["domain"]),
                ("managed_committed", journal), ("managed_journal_debit", journal), ("managed_journal_entries", journal),
            )
        }
        committed = client.call("commit_workspace", scope(authored))

    source = root / "exact-managed-transfer.c"
    source.write_text(r'''
#include <assert.h>

int main(void)
{
    struct TRANSFER_RESULT at_limit = llmlang_c_managed_transfer_limited(100, 50, 25, false);
    assert(at_limit.llmlang_field_status == 0 && at_limit.llmlang_field_entries == 1);
    assert(at_limit.llmlang_field_source == 75 && at_limit.llmlang_field_destination == 75);
    assert(at_limit.llmlang_field_debit == 25 && at_limit.llmlang_field_credit == 25);

    struct TRANSFER_RESULT ordinary = llmlang_c_managed_transfer(100, 50, 26, false);
    assert(ordinary.llmlang_field_status == 0 && ordinary.llmlang_field_entries == 1);
    assert(ordinary.llmlang_field_source == 74 && ordinary.llmlang_field_destination == 76);
    assert(ordinary.llmlang_field_debit == 26 && ordinary.llmlang_field_credit == 26);
    struct TRANSFER_RESULT above_limit = llmlang_c_managed_transfer_limited(100, 50, 26, false);
    assert(above_limit.llmlang_field_status == 4 && above_limit.llmlang_field_entries == 0);
    assert(above_limit.llmlang_field_source == 100 && above_limit.llmlang_field_destination == 50);
    assert(above_limit.llmlang_field_debit == 0 && above_limit.llmlang_field_credit == 0);

    struct TRANSFER_RESULT twice = llmlang_c_managed_transfer_sequence(false);
    assert(twice.llmlang_field_status == 0 && twice.llmlang_field_entries == 2);
    assert(twice.llmlang_field_source == 4 && twice.llmlang_field_destination == 9);
    assert(twice.llmlang_field_debit == 2 && twice.llmlang_field_credit == 2);

    struct TRANSFER_RESULT rollback = llmlang_c_managed_transfer_sequence(true);
    assert(rollback.llmlang_field_status == 4 && rollback.llmlang_field_entries == 1);
    assert(rollback.llmlang_field_source == 6 && rollback.llmlang_field_destination == 7);
    assert(rollback.llmlang_field_debit == 3 && rollback.llmlang_field_credit == 3);

    assert(llmlang_c_managed_transfer_balance(false) == 7);
    assert(llmlang_c_managed_transfer_balance(true) == 4);

    assert(llmlang_c_exact_managed_committed(false));
    assert(!llmlang_c_exact_managed_committed(true));
    assert(llmlang_c_exact_managed_journal_debit(false) == 1);
    assert(llmlang_c_exact_managed_journal_debit(true) == 0);
    assert(llmlang_c_exact_managed_journal_entries(false) == 1);
    assert(llmlang_c_exact_managed_journal_entries(true) == -7);
}
''', encoding="utf-8")
    package = Path(committed["package_path"])
    original = read_package(package)
    with server(executable, root / "exact-transfer-fresh") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        check_imported_managed_view_pins(
            client, snapshot, ids, contract["identities"], signed_journal[0]["canonical_body"],
        )
        for implementation, domain in implementations.items():
            row = read_object(client, f"llmlang://snapshot/{snapshot}/object/functions/{implementation}")
            assert {edge["uri"].rsplit("/object/", 1)[-1] for edge in row["outgoing"]} >= {
                f"contracts/{domain}", f'structure_types/{ids["ledger_type"]}',
            }, row
        for optimize in (False, True):
            level = 3 if optimize else 0
            built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            binary = root / f"exact-managed-transfer-O{level}"
            with step("compiler", f"independent exact managed transfer C O{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                                "-include", built["header"], f'-DTRANSFER_RESULT=llmlang_record_{ids["result_type"]}',
                                source, built["artifact"], "-o", binary], check=True, timeout=30)
            with step("process", f"independent exact managed transfer C O{level}"):
                subprocess.run([binary], check=True, timeout=10)
    assert read_package(package) == original


def check_exact_account_invariant(executable, root):
    from native_build_e2e import read_package

    root = root / "exact-account-invariant"
    root.mkdir()
    example = Path(__file__).resolve().parents[3] / "examples" / "0010-balance-transfer" / "managed.py"
    managed = runpy.run_path(str(example))
    records = [op for op in managed["declarations"](exact=True)
               if (op.get("id") or op.get("name", "").rsplit(".", 1)[-1]).startswith(("guarded_", "Guarded"))]
    account = next(op for op in records if op.get("id") == "guarded_account")
    account["contract_hash"] = local("account_invariant")
    invariant = {
        "op": "put_state_contract", "id": "account_invariant", "kind": "structure",
        "state_signature": {"compatibility": "static", "roles": [{
            "name": "self", "shape": {"fields": [{"path": ["balance"], "type": "I64"}]},
        }]},
        "rules": [{"kind": "invariant", "check_boundary": "transaction_commit", "predicate":
                   managed["binary"]("le", managed["field"]("self", "balance"), managed["integer"](150))}],
    }
    target = {"arch": "x86_64", "os": "linux"}
    with server(executable, root / "author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": managed["EXACT_EDITION"]})
        authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "account-invariant", [
            {"op": "set_version", "version": "1", "expected_version": None},
            invariant, *records, managed["transfer_contract"](guarded=True),
            {"op": "put_contract", "id": "behavior", "rules": [
                {"kind": "ensures", "predicate": "result == (amount >= 1 and amount <= 100)"},
            ]},
        ]))
        ids = authored["identities"]
        transfer = {
            "op": "put_function", "id": "transfer", "signature": "(amount: I64) -> Bool",
            "provided_contract": ids["behavior"], **target,
            "canonical_body": managed["guarded_transfer_body"](ids["guarded_domain"], ids["guarded_ledger_type"], "request"),
        }
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], authored["revision"], "transfer", [
            transfer,
            {"op": "put_interface", "id": "api", "name": "transfer_guarded", "public_contract": ids["behavior"]},
            {"op": "bind", "interface": local("api"), "implementation": local("transfer"),
             "expected_implementation": None, **target},
            {"op": "put_export", "interface": local("api"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer_guarded"}},
        ]))
        ids.update(edited["identities"])
        verified = client.call("verify_workspace", scope(edited))
        assert verified["report"]["ok"] and not verified["failures"], verified
        committed = client.call("commit_workspace", scope(edited))

    pins = {
        "contract_hash": ids["account_invariant"], "struct_impl_hash": ids["guarded_account"],
        "type_hash": ids["guarded_account_type"], "layout_hash": ids["guarded_account_layout"],
        "root_struct_impl_hash": ids["guarded_ledger"], "root_type_hash": ids["guarded_ledger_type"],
        "root_layout_hash": ids["guarded_ledger_layout"],
    }
    package = Path(committed["package_path"])
    before = read_package(package)
    dump = root / "dump"
    dump.mkdir()
    for name, data in before.items():
        if name.endswith((".dump", ".index.json")) or name in {"manifest.json", "package.json"}:
            (dump / name).write_bytes(data)
    dump_before = read_package(dump)
    probe = root / "account.c"
    probe.write_text(
        "#include <assert.h>\n"
        "int main(void) {\n"
        "    for (int amount = 1; amount <= 100; ++amount)\n"
        "        assert(llmlang_c_managed_transfer_guarded(amount));\n"
        "    assert(!llmlang_c_managed_transfer_guarded(0));\n"
        "    assert(!llmlang_c_managed_transfer_guarded(101));\n"
        "}\n", encoding="utf-8",
    )
    with server(executable, root / "fresh") as client:
        imported = client.call("import_package", {"path": str(dump)})
        assert imported["snapshot_id"] == committed["snapshot_id"], imported
        workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        replay = client.call("verify_workspace", scope(workspace))
        for proof in (verified, replay):
            report = proof["report"]["report"]
            assert proof["report"]["ok"] and not proof["failures"], proof
            checks = [row for row in report["managed_region_checks"] if row.get("component_path")]
            assert len(checks) == 4 and {(row["component_path"][0], row["phase"]) for row in checks} == {
                (member, phase) for member in ("source", "destination") for phase in ("admission", "publication")
            }, checks
            for row in checks:
                assert row["status"] == "VERIFIED" and row["implementation_hash"] == ids["transfer"], row
                assert {key: row[key] for key in pins} == pins, row
            body, = report["checks"]
            assert body["body"] == body["refinement"] == "verified" and body["managed_publication"]["verified"], body
        bad = {**transfer, "canonical_body": transfer["canonical_body"].replace("balance: 50i64", "balance: 51i64", 1)}
        assert bad["canonical_body"] != transfer["canonical_body"]
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"], "bad", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            bad,
            {"op": "bind", "interface": ids["api"], "implementation": local("transfer"),
             "expected_implementation": ids["transfer"], **target},
        ]))
        rejected = client.call("verify_workspace", scope(edited))
        report = rejected["report"]["report"]
        assert report["status"] == "REJECTED", rejected
        failure, = rejected["failures"]
        assert failure["kind"] == "managed-publication-rejected", failure
        row = failure["evidence"]
        assert row["implementation_hash"] == edited["identities"]["transfer"], row
        assert {key: row[key] for key in pins} == pins, row
        assert row["phase"] == "publication" and row["component_path"] == ["destination"], row
        assert row["arguments"] == {"amount": 100}, row
        assert row["before"] == {"source.balance": 100, "destination.balance": 51,
                                 "journal.entries": 0, "journal.debit": 0, "journal.credit": 0}, row
        assert row["after"] == {"source.balance": 0, "destination.balance": 151,
                                "journal.entries": 1, "journal.debit": 100, "journal.credit": 100}, row
        body, = [check for check in report["checks"]
                 if report["identities"][check["function"]]["implementation_hash"] == row["implementation_hash"]]
        assert body["body"] == "conditional" and not body["managed_publication"]["verified"], body
        refused = client.call("commit_workspace", scope(edited), succeeds=False)
        assert refused["code"] == "VerificationFailed" and refused["verification"]["failures"] == [failure], refused
        state = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert state["state"] == "open" and state["revision"] == edited["revision"], state
        assert state["snapshot_id"] is None, state

        for level in (0, 3):
            built = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": level == 3})
            binary = root / f"account-O{level}"
            subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-include", built["header"],
                            probe, built["artifact"], "-o", binary], check=True, timeout=30)
            subprocess.run([binary], check=True, timeout=10)
    assert read_package(dump) == dump_before and read_package(package) == before
