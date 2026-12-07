"""Verify and run a managed transfer pinned to an exact host layout."""

import runpy
import subprocess
from pathlib import Path

from managed_layout_migration import EXACT_EDITION, PACKAGE, legacy_shapes, migration_operations
from mcp_e2e import apply_request, local, read_object, scope, server
from run_timing import step


def author(client, managed, shapes, credit):
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EXACT_EDITION})
    identifier = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(identifier, 0, "exact-ledger", [
        *migration_operations("2.0.0", shapes),
    ]))
    ids = declarations["identities"]
    domain = managed["transfer_contract"](guarded=True)
    for role in domain["state_signature"]["roles"]:
        shape = "GuardedJournal" if role["name"] == "journal" else "GuardedAccount"
        role["shape"]["struct_impl_hash"] = ids[shape]
    contract = client.call("apply_change_set", apply_request(identifier, declarations["revision"], "logical-domain", [
        domain, {"op": "put_contract", "id": "plain", "rules": []},
    ]))
    domain_hash = contract["identities"]["guarded_domain"]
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
    ]))
    return configured, {**ids, "domain": domain_hash, "transfer": configured["identities"]["transfer"]}


def assert_pins(row, ids):
    assert row["implementation_hash"] == ids["transfer"], row
    assert row["struct_impl_hash"] == ids["GuardedLedger"], row
    assert row["type_hash"] == ids["GuardedLedger_type"], row
    assert row["layout_hash"] == ids["GuardedLedger_layout"], row
    assert row["contract_hash"] == ids["domain"], row


def check_exact_managed_transfer(executable, root):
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
}
''', encoding="utf-8")
    with server(executable, root / "exact-transfer-fresh") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        function = read_object(client, f'llmlang://snapshot/{snapshot}/object/functions/{ids["transfer"]}')
        assert any(edge["uri"].endswith(f'/structure_types/{ids["GuardedLedger_type"]}')
                   for edge in function["outgoing"]), function
        for optimize in (False, True):
            level = 3 if optimize else 0
            built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            binary = root / f"exact-managed-transfer-O{level}"
            with step("compiler", f"independent exact managed transfer C O{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                                "-include", built["header"], source, built["artifact"], "-o", binary],
                               check=True, timeout=30)
            with step("process", f"independent exact managed transfer C O{level}"):
                subprocess.run([binary], check=True, timeout=10)
