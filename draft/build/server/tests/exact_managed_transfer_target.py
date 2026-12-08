"""Verify and run a managed transfer pinned to an exact host layout."""

import runpy
import subprocess
from pathlib import Path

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
            workspace["workspace_id"], workspace["expected_revision"], "limited-destination", [domain, sequence_domain(managed, ids)],
        ))
        limit = contract["identities"]["limited_domain"]
        sequence = contract["identities"]["sequence_domain"]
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
        refused = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], contract["revision"], "unproved-scalar", [
                {"op": "put_contract", "id": "unproved", "rules": [
                    {"kind": "ensures", "predicate": "result == 7"},
                ]},
                {**scalar, "provided_contract": local("unproved")},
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
            ],
        ))
        proof = client.call("verify_workspace", scope(authored))["report"]
        assert proof["ok"], proof
        compatibility = proof["report"]["state_compatibility_checks"]
        deferred = {row["contract_hash"] for row in compatibility if row["status"] == "DEFERRED"}
        assert deferred == {ids["domain"], limit, sequence}, compatibility
        limited, repeated, balance = (authored["identities"][key] for key in ("limited", "sequence", "scalar_balance"))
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
}
''', encoding="utf-8")
    package = Path(committed["package_path"])
    original = read_package(package)
    with server(executable, root / "exact-transfer-fresh") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        for implementation, domain in ((limited, limit), (repeated, sequence), (balance, ids["domain"])):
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
