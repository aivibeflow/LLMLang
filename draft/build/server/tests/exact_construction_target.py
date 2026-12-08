"""Prove and execute a complete exact-layout record literal through MCP."""

import argparse
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from exact_layout_target import EDITION, SCOPE, TARGET
from exact_state_contract_target import PACKAGE, ZERO, contract, record, rule
from mcp_e2e import apply_request, local, published_verification_runs, scope, server
import run_timing
from state_mutation_target import binary, field


def factory(name, body, signature=None):
    return [
        {"op": "put_function", "id": name, "signature": signature or f"() -> Structure<{PACKAGE}.Account>",
         "canonical_body": body, "provided_contract": local("plain"), **SCOPE},
        {"op": "put_interface", "id": f"{name}_api", "name": name, "public_contract": local("plain")},
        {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
         "expected_implementation": None, **SCOPE},
    ]


def check_exact_construction(executable, root):
    with server(executable, root / "exact-constructor-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        workspace_id = workspace["workspace_id"]
        fields = [("balance", "I64"), ("port", "U16"), ("ready", "Bool")]
        records = record("account", "Account", fields, attached=local("rules"))
        records[1]["fields"] = [{"name": "port", "options": [{"byte_order": "net"}]}]
        put_plain = {"op": "put_contract", "id": "plain", "rules": []}
        make = f"record::{PACKAGE}::Account"
        authored = client.call("apply_change_set", apply_request(workspace_id, 0, "literal", [
            {"op": "set_version", "version": "1", "expected_version": None}, put_plain,
            contract("rules", "structure", [{"name": "self", "shape": {"fields": [
                {"path": [name], "type": kind} for name, kind in fields
            ]}}], [
                rule("invariant", "operation_exit", binary("and", field("ready"), binary("and",
                    binary("ge", field("balance"), ZERO), binary("eq", field("port"), {"op": "int", "value": 4660})))),
                rule("transition", "operation_exit", binary("le", field("balance", "before"), field("balance", "after"))),
            ]),
            *records,
            *factory("make", f"{{ {make} {{ ready: true, port: 0x1234u16, balance: 42i64 }} }}"),
            {"op": "put_export", "interface": local("make_api"),
             "declaration": {"abi": TARGET["abi"], "symbol": "llmlang_c_exact_account"}},
        ]))
        ids = authored["identities"]
        checked = client.call("verify_workspace", scope(authored))
        assert checked["report"]["ok"] and not checked["failures"], checked
        proof, = checked["report"]["report"]["state_construction_checks"]
        assert proof["status"] == "VERIFIED" and proof["kind"] == "structure_construction", proof
        assert proof["struct_impl_hash"] == ids["account"] and proof["type_hash"] == ids["account_type"], proof
        assert proof["layout_hash"] == ids["account_layout"] and proof["contract_hash"] == ids["rules"], proof
        assert proof["state"] == {"balance": 42, "port": 4660, "ready": True}, proof
        assert checked["report"]["report"]["state_mutation_checks"] == [], checked
        committed = client.call("commit_workspace", scope(authored))
        receipts = [obligation for run, obligation in published_verification_runs(committed["package_path"])
                    if run["status"] == "VERIFIED" and obligation["kind"] == "structure_contract_check"
                    and obligation["callerImplHash"] == ids["make"]]
        assert receipts and all(row["structImplHash"] == ids["account"] for row in receipts), receipts

        reopened = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        refused = client.call("apply_change_set", apply_request(reopened["workspace_id"], reopened["revision"], "dynamic", [
            {"op": "set_version", "version": "2", "expected_version": "1"}, put_plain,
            *factory("dynamic", f"{{ {make} {{ balance: amount, port: 0x1234u16, ready: true }} }}",
                     f"(amount: I64) -> Structure<{PACKAGE}.Account>"),
        ]), succeeds=False)
        assert "require an admitted state and cleanup model" in refused["message"], refused
        invalid = client.call("apply_change_set", apply_request(reopened["workspace_id"], reopened["revision"], "negative", [
            {"op": "set_version", "version": "2", "expected_version": "1"}, put_plain,
            *factory("negative", f"{{ {make} {{ balance: -1i64, port: 0x1234u16, ready: true }} }}"),
        ]))
        failure = client.call("commit_workspace", scope(invalid), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        rejected, = failure["verification"]["failures"]
        evidence = rejected["evidence"]
        assert rejected["kind"] == "state-invariant-on-construction" and evidence["status"] == "REJECTED", rejected
        assert evidence["implementation_hash"] == invalid["identities"]["negative"], evidence
        assert evidence["struct_impl_hash"] == ids["account"] and evidence["type_hash"] == ids["account_type"], evidence
        assert evidence["layout_hash"] == ids["account_layout"] and evidence["contract_hash"] == ids["rules"], evidence
        assert evidence["state"] == {"balance": -1, "port": 4660, "ready": True}, evidence

    source = root / "exact-constructor.c"
    source.write_text(r'''
#include <assert.h>
#include <stdint.h>

int main(void)
{
    struct ACCOUNT account = llmlang_c_exact_account();
    assert(account.llmlang_field_balance == 42 && account.llmlang_field_ready);
    unsigned char const *bytes = (unsigned char const *)&account.llmlang_field_port;
    assert(bytes[0] == 0x12 && bytes[1] == 0x34);
}
''', encoding="utf-8")
    with server(executable, root / "exact-constructor-import") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        assert imported["snapshot_id"] == committed["snapshot_id"], imported
        for optimize in (False, True):
            level = 3 if optimize else 0
            build = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            probe = root / f"exact-constructor-O{level}"
            with run_timing.step("compiler", f"exact literal C probe O{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-include", build["header"],
                                f'-DACCOUNT=llmlang_record_{ids["account_type"]}', source, build["artifact"], "-o", probe],
                               check=True, timeout=30)
            with run_timing.step("process", f"exact literal C execution O{level}"):
                subprocess.run([probe], check=True, timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server_executable", type=Path)
    args = parser.parse_args()
    with run_timing.run("exact-constructor"), TemporaryDirectory() as directory:
        check_exact_construction(args.server_executable.resolve(), Path(directory))
