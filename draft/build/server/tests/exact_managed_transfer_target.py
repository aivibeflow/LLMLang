"""Verify and run a managed transfer pinned to an exact host layout."""

import runpy
import subprocess
from pathlib import Path

from managed_layout_migration import PACKAGE
from mcp_e2e import apply_request, local, read_object, scope, server
from run_timing import step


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
            workspace["workspace_id"], workspace["expected_revision"], "limited-destination", [domain],
        ))
        limit = contract["identities"]["limited_domain"]
        target = {"arch": "x86_64", "os": "linux"}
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
            ],
        ))
        proof = client.call("verify_workspace", scope(authored))["report"]
        assert proof["ok"], proof
        compatibility = proof["report"]["state_compatibility_checks"]
        deferred = {row["contract_hash"] for row in compatibility if row["status"] == "DEFERRED"}
        assert deferred == {ids["domain"], limit}, compatibility
        limited = authored["identities"]["limited"]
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
}
''', encoding="utf-8")
    package = Path(committed["package_path"])
    original = read_package(package)
    with server(executable, root / "exact-transfer-fresh") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        snapshot = imported["snapshot_id"]
        assert snapshot == committed["snapshot_id"], imported
        row = read_object(client, f"llmlang://snapshot/{snapshot}/object/functions/{limited}")
        assert {edge["uri"].rsplit("/object/", 1)[-1] for edge in row["outgoing"]} >= {
            f"contracts/{limit}", f'structure_types/{ids["ledger_type"]}',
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
