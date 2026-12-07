"""Verify and run a managed transfer pinned to an exact host layout."""

import runpy
import subprocess
from pathlib import Path

from managed_layout_migration import EXACT_EDITION, PACKAGE, legacy_shapes, migration_operations
from mcp_e2e import apply_request, local, read_object, scope, server
from run_timing import step


def runtime_transfer(name, body, plain):
    interface = f"{name}_api"
    return [
        {"op": "put_function", "id": name, "provided_contract": plain, "arch": "x86_64", "os": "linux",
         "signature": f"(source: U64, destination: U64, amount: U64, inject_failure: Bool) -> Structure<{PACKAGE}.TransferResult>",
         "canonical_body": body},
        {"op": "put_interface", "id": interface, "name": f"{PACKAGE}.transfer_{name}", "public_contract": plain},
        {"op": "bind", "interface": local(interface), "implementation": local(name),
         "expected_implementation": None, "arch": "x86_64", "os": "linux"},
        {"op": "put_export", "interface": local(interface),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_exact_managed_transfer_{name}"}},
    ]


def author(client, managed, shapes, credit):
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EXACT_EDITION})
    identifier = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(identifier, 0, "exact-ledger", [
        *migration_operations("2.0.0", shapes),
    ]))
    ids = declarations["identities"]
    domains = []
    for guarded in (True, False):
        domain = managed["transfer_contract"](guarded=guarded)
        prefix = "Guarded" if guarded else ""
        for role in domain["state_signature"]["roles"]:
            component = "Journal" if role["name"] == "journal" else "Account"
            role["shape"]["struct_impl_hash"] = ids[prefix + component]
        domains.append(domain)
    runtime = domains[-1]
    limited_domain = {**runtime, "id": "limited_domain", "rules": [*runtime["rules"], {
        "kind": "transition", "check_boundary": "transaction_commit",
        "predicate": managed["binary"]("le", managed["field"]("destination", "balance", "after"), managed["integer"](75)),
    }]}
    contract = client.call("apply_change_set", apply_request(identifier, declarations["revision"], "logical-domain", [
        *domains, limited_domain, {"op": "put_contract", "id": "plain", "rules": []},
    ]))
    domain_hash = contract["identities"]["guarded_domain"]
    runtime_domain = contract["identities"]["domain"]
    limited = contract["identities"]["limited_domain"]
    plain = contract["identities"]["plain"]
    configured = client.call("apply_change_set", apply_request(identifier, contract["revision"], "checked-transfer", [
        {"op": "put_function", "id": "transfer", "signature": "(amount: I64) -> Bool",
         "canonical_body": managed["guarded_transfer_body"](domain_hash, ids["GuardedLedger_type"], credit),
         "provided_contract": plain, "arch": "x86_64", "os": "linux"},
        {"op": "put_interface", "id": "api", "name": f"{PACKAGE}.transfer", "public_contract": plain},
        {"op": "bind", "interface": local("api"), "implementation": local("transfer"),
         "expected_implementation": None, "arch": "x86_64", "os": "linux"},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_exact_managed_transfer"}},
        *runtime_transfer("runtime", managed["transfer_body"](runtime_domain, ids["Ledger_type"]), plain),
        *runtime_transfer("limited", managed["transfer_body"](limited, ids["Ledger_type"]), plain),
    ]))
    return configured, {**ids, **configured["identities"], "domain": domain_hash,
                        "runtime_domain": runtime_domain, "limited_domain": limited}


def assert_pins(row, ids):
    assert row["implementation_hash"] == ids["transfer"], row
    assert row["struct_impl_hash"] == ids["GuardedLedger"], row
    assert row["type_hash"] == ids["GuardedLedger_type"], row
    assert row["layout_hash"] == ids["GuardedLedger_layout"], row
    assert row["contract_hash"] == ids["domain"], row


def check_exact_managed_transfer(executable, root):
    from native_build_e2e import check_balance_transfer, read_package
    from run_timing import scenario

    root = root / "exact-managed-transfer"
    root.mkdir()
    example = Path(__file__).resolve().parents[3] / "examples" / "0010-balance-transfer" / "managed.py"
    managed = runpy.run_path(str(example))
    _, shapes = legacy_shapes(executable, root)
    with server(executable, root / "exact-transfer-author") as client:
        authored, ids = author(client, managed, shapes, "request")
        proof = client.call("verify_workspace", scope(authored))["report"]
        assert proof["ok"], proof
        checks = proof["report"]["managed_region_checks"]
        assert {row["phase"] for row in checks} == {"admission", "arithmetic", "publication"}, checks
        for check in checks:
            assert check["status"] == "VERIFIED", check
            assert_pins(check, ids)
        compatibility = proof["report"]["state_compatibility_checks"]
        deferred = {row["contract_hash"] for row in compatibility if row["status"] == "DEFERRED"}
        assert deferred == {ids["runtime_domain"], ids["limited_domain"]}, compatibility
        committed = client.call("commit_workspace", scope(authored))

    with server(executable, root / "exact-transfer-refusal") as client:
        authored, incorrect = author(client, managed, shapes, "0i64")
        result = client.call("verify_workspace", scope(authored))
        failures = result["failures"]
        assert len(failures) == 2, failures
        for failure in failures:
            assert failure["kind"] == "managed-publication-rejected", failure
            row = failure["evidence"]
            assert_pins(row, incorrect)
            amount = row["arguments"]["amount"]
            assert 1 <= amount <= 100 and row["before"]["journal.entries"] == 0, row
            assert row["after"] == {"source.balance": 100 - amount, "destination.balance": 50 + amount,
                                    "journal.entries": 1, "journal.debit": amount, "journal.credit": 0}, row
        refused = client.call("commit_workspace", scope(authored), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        assert refused["verification"]["failures"] == failures, refused

    source = root / "exact-managed-transfer.c"
    source.write_text(r'''
#include <assert.h>

int main(void)
{
    for (int64_t amount = 1; amount <= 100; ++amount)
        assert(llmlang_c_exact_managed_transfer(amount));
    assert(!llmlang_c_exact_managed_transfer(INT64_MIN));
    assert(!llmlang_c_exact_managed_transfer(0));
    assert(!llmlang_c_exact_managed_transfer(101));
    assert(!llmlang_c_exact_managed_transfer(INT64_MAX));

    struct TRANSFER_RESULT committed = llmlang_c_exact_managed_transfer_runtime(100, 50, 30, false);
    assert(committed.llmlang_field_status == 0);
    assert(committed.llmlang_field_source == 70 && committed.llmlang_field_destination == 80);
    assert(committed.llmlang_field_entries == 1);
    assert(committed.llmlang_field_debit == 30 && committed.llmlang_field_credit == 30);

    struct TRANSFER_RESULT rolled_back = llmlang_c_exact_managed_transfer_runtime(100, 50, 30, true);
    assert(rolled_back.llmlang_field_status == 4);
    assert(rolled_back.llmlang_field_source == 100 && rolled_back.llmlang_field_destination == 50);
    assert(rolled_back.llmlang_field_entries == 0);
    assert(rolled_back.llmlang_field_debit == 0 && rolled_back.llmlang_field_credit == 0);

    struct TRANSFER_RESULT at_limit = llmlang_c_exact_managed_transfer_limited(100, 50, 25, false);
    assert(at_limit.llmlang_field_status == 0 && at_limit.llmlang_field_entries == 1);
    assert(at_limit.llmlang_field_source == 75 && at_limit.llmlang_field_destination == 75);
    assert(at_limit.llmlang_field_debit == 25 && at_limit.llmlang_field_credit == 25);

    struct TRANSFER_RESULT ordinary = llmlang_c_exact_managed_transfer_runtime(100, 50, 26, false);
    assert(ordinary.llmlang_field_status == 0 && ordinary.llmlang_field_entries == 1);
    assert(ordinary.llmlang_field_source == 74 && ordinary.llmlang_field_destination == 76);
    assert(ordinary.llmlang_field_debit == 26 && ordinary.llmlang_field_credit == 26);
    struct TRANSFER_RESULT above_limit = llmlang_c_exact_managed_transfer_limited(100, 50, 26, false);
    assert(above_limit.llmlang_field_status == 4 && above_limit.llmlang_field_entries == 0);
    assert(above_limit.llmlang_field_source == 100 && above_limit.llmlang_field_destination == 50);
    assert(above_limit.llmlang_field_debit == 0 && above_limit.llmlang_field_credit == 0);
}
''', encoding="utf-8")
    package = Path(committed["package_path"])
    original = read_package(package)
    with server(executable, root / "exact-transfer-fresh") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        function = read_object(client, f'llmlang://snapshot/{snapshot}/object/functions/{ids["transfer"]}')
        assert any(edge["uri"].endswith(f'/structure_types/{ids["GuardedLedger_type"]}')
                   for edge in function["outgoing"]), function
        limited = read_object(client, f'llmlang://snapshot/{snapshot}/object/functions/{ids["limited"]}')
        assert {edge["uri"].rsplit("/object/", 1)[-1] for edge in limited["outgoing"]} >= {
            f'contracts/{ids["limited_domain"]}', f'structure_types/{ids["Ledger_type"]}',
        }, limited
        for optimize in (False, True):
            level = 3 if optimize else 0
            built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            binary = root / f"exact-managed-transfer-O{level}"
            cli = root / f"exact-managed-cli-O{level}"
            compile_args = ["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                            "-include", built["header"], f'-DTRANSFER_RESULT=llmlang_record_{ids["TransferResult_type"]}',
                            "-Dllmlang_c_managed_transfer=llmlang_c_exact_managed_transfer_runtime"]
            for input_path, output_path in ((source, binary), (example.with_name("managed_cli.c"), cli)):
                with step("compiler", f"independent {input_path.name} O{level}"):
                    subprocess.run([*compile_args, input_path, built["artifact"], "-o", output_path],
                                   check=True, timeout=30)
            with step("process", f"independent exact managed transfer C O{level}"):
                subprocess.run([binary], check=True, timeout=10)
            scenario(check_balance_transfer, cli)
    assert read_package(package) == original
