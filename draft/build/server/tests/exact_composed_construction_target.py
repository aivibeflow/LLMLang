"""Check enclosing and component invariants at exact record publication."""

import argparse
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from exact_construction_target import factory
from exact_layout_target import EDITION, TARGET
from exact_state_contract_target import PACKAGE, ZERO, contract, record, rule
from mcp_e2e import apply_request, local, published_verification_runs, scope, server
import run_timing
from state_mutation_target import binary, field


def envelope(left, right):
    return f"""{{ record::{PACKAGE}::Envelope {{
        right: record::{PACKAGE}::Account {{ balance: {right}i64, port: 0x5678u16 }},
        left: record::{PACKAGE}::Account {{ port: 0x1234u16, balance: {left}i64 }},
    }} }}"""


def check_observations(report, ids, implementation, left, right):
    checks = [row for row in report["state_construction_checks"] if row["implementation_hash"] == implementation]
    by_path = {tuple(row["component_path"]): row for row in checks}
    assert len(checks) == 3 and by_path.keys() == {(), ("left",), ("right",)}, checks
    for path, state in (((), {"left.balance": left, "left.port": 4660, "right.balance": right, "right.port": 22136}),
                        (("left",), {"balance": left, "port": 4660}), (("right",), {"balance": right, "port": 22136})):
        row = by_path[path]
        structure = "account" if path else "envelope"
        assert row["state"] == state and row["struct_impl_hash"] == ids[structure], row
        assert row["type_hash"] == ids[f"{structure}_type"] and row["layout_hash"] == ids[f"{structure}_layout"], row
        assert row["contract_hash"] == ids[f"{structure}_rules"], row
        assert row["root_struct_impl_hash"] == ids["envelope"] and row["root_type_hash"] == ids["envelope_type"], row
        assert row["root_layout_hash"] == ids["envelope_layout"], row
    return {path for path, row in by_path.items() if row["status"] == "REJECTED"}


def check_exact_composed_construction(executable, root):
    owned = f"() -> Structure<{PACKAGE}.Envelope>"
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    components = ("left", "right")
    accounts = record("account", "Account", [("balance", "I64"), ("port", "U16")], attached=local("account_rules"))
    accounts[1]["fields"] = [{"name": "port", "options": [{"byte_order": "net"}]}]
    with server(executable, root / "exact-composed-author") as client:
        workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
        authored = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "composed-constructor", [
            {"op": "set_version", "version": "1", "expected_version": None}, plain,
            contract("account_rules", "structure", [{"name": "self", "shape": {"fields": [
                {"path": ["balance"], "type": "I64"},
            ]}}], [rule("invariant", "operation_exit", binary("ge", field("balance"), ZERO))]),
            contract("envelope_rules", "structure", [{"name": "self", "shape": {"fields": [
                {"path": [name, "balance"], "type": "I64"} for name in components
            ]}}], [rule("invariant", "operation_exit", binary("le", {**field("balance"), "path": ["left", "balance"]},
                                                              {**field("balance"), "path": ["right", "balance"]}))]),
            *accounts,
            *record("envelope", "Envelope", [(name, {"struct_impl_hash": local("account")}) for name in components],
                    [(name, local("account_layout")) for name in components], attached=local("envelope_rules")),
            *factory("make", envelope(3, 5), owned),
            {"op": "put_export", "interface": local("make_api"),
             "declaration": {"abi": TARGET["abi"], "symbol": "llmlang_c_exact_envelope"}},
        ]))
        ids = authored["identities"]
        verified = client.call("verify_workspace", scope(authored))
        assert verified["report"]["ok"] and not verified["failures"], verified
        report = verified["report"]["report"]
        assert check_observations(report, ids, ids["make"], 3, 5) == set(), report
        committed = client.call("commit_workspace", scope(authored))
        receipts = {obligation["verificationContextHash"] for run, obligation in published_verification_runs(committed["package_path"])
                    if run["status"] == "VERIFIED" and obligation["kind"] == "structure_contract_check"
                    and obligation["callerImplHash"] == ids["make"]}
        assert len(receipts) == 3, receipts

        reopened = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        unmodeled = client.call("apply_change_set", apply_request(reopened["workspace_id"], reopened["revision"], "dynamic-child", [
            {"op": "set_version", "version": "2", "expected_version": "1"}, plain,
            *factory("dynamic_child", envelope(3, 5).replace("3i64", "input"),
                     f"(input: I64) -> Structure<{PACKAGE}.Envelope>"),
        ]), succeeds=False)
        assert "require an admitted state and cleanup model" in unmodeled["message"], unmodeled
        invalid = client.call("apply_change_set", apply_request(reopened["workspace_id"], reopened["revision"], "two-refusals", [
            {"op": "set_version", "version": "2", "expected_version": "1"}, plain,
            *factory("invalid_enclosure", envelope(9, 5), owned),
            *factory("invalid_component", envelope(-1, 5), owned),
        ]))
        rejected = client.call("commit_workspace", scope(invalid), succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        rejection = rejected["verification"]
        outcomes = {(row["evidence"]["implementation_hash"], tuple(row["evidence"]["component_path"]))
                    for row in rejection["failures"] if row["kind"] == "state-invariant-on-construction"}
        failed_ids = invalid["identities"]
        assert len(rejection["failures"]) == 2 and outcomes == {
            (failed_ids["invalid_enclosure"], ()), (failed_ids["invalid_component"], ("left",)),
        }, rejection
        report = rejection["report"]["report"]
        assert check_observations(report, ids, failed_ids["invalid_enclosure"], 9, 5) == {()}, report
        assert check_observations(report, ids, failed_ids["invalid_component"], -1, 5) == {("left",)}, report

    source = root / "exact-composed-constructor.c"
    source.write_text(r'''
#include <assert.h>

int main(void)
{
    struct ENVELOPE observed = llmlang_c_exact_envelope();
    assert(observed.llmlang_field_left.llmlang_field_balance == 3);
    assert(observed.llmlang_field_right.llmlang_field_balance == 5);
    unsigned char const *left = (unsigned char const *)&observed.llmlang_field_left.llmlang_field_port;
    unsigned char const *right = (unsigned char const *)&observed.llmlang_field_right.llmlang_field_port;
    assert(left[0] == 0x12 && left[1] == 0x34);
    assert(right[0] == 0x56 && right[1] == 0x78);
}
''', encoding="utf-8")
    with server(executable, root / "exact-composed-import") as client:
        imported = client.call("import_package", {"path": committed["package_path"]})
        assert imported["snapshot_id"] == committed["snapshot_id"], imported
        for optimize in (False, True):
            level = 3 if optimize else 0
            built = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                                                  "artifact_kind": "c_shared", "optimize": optimize})
            probe = root / f"exact-composed-constructor-O{level}"
            with run_timing.step("compiler", f"composed exact literal C probe O{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}", "-include", built["header"],
                                f'-DENVELOPE=llmlang_record_{ids["envelope_type"]}', source, built["artifact"], "-o", probe],
                               check=True, timeout=30)
            with run_timing.step("process", f"composed exact literal C observation O{level}"):
                subprocess.run([probe], check=True, timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server_executable", type=Path)
    args = parser.parse_args()
    with run_timing.run("exact-composed-constructor"), TemporaryDirectory() as directory:
        check_exact_composed_construction(args.server_executable.resolve(), Path(directory))
