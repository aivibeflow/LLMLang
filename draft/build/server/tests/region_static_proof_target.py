"""Prove a closed literal managed update and reject weaker evidence."""

import json
import os
from pathlib import Path
import subprocess
from unittest.mock import patch

from associated_operations_target import EDITION, PLAIN, function, publish_as, version
from mcp_e2e import apply_request, local, scope, server
import run_timing


def author(client, variant, initial=9, credit=7, arithmetic=False, *,
           input_range=None, unguarded=False, altered_request=False):
    name = f"static_region_{variant}"
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]

    def field(role, phase="current"):
        return {"op": "field", "role": role, "state": phase, "path": ["balance"]}

    def binary(operator, left, right):
        return {"op": "binary", "operator": operator, "left": left, "right": right}

    declarations = client.call("apply_change_set", apply_request(workspace_id, 0, "static-region", [
        version("1"), PLAIN,
        {"op": "put_structure", "id": "account", "name": f"{name}.Account", "parents": [],
         "fields": [{"name": "balance", "type": "I64"}], "copy_policy": "copyable"},
        {"op": "put_structure", "id": "record", "name": f"{name}.Ledger", "parents": [],
         "fields": [{"name": member, "type": {"struct_impl_hash": local("account")}}
                    for member in ("left", "right")], "copy_policy": "copyable"},
        *({"op": "bind_structure", "name": f"{name}.{record}", "structure": local(key),
           "expected_structure": None} for key, record in (("account", "Account"), ("record", "Ledger"))),
        {"op": "put_state_contract", "id": "domain", "kind": "domain",
         "state_signature": {"compatibility": "static", "roles": [
             {"name": role, "shape": {"struct_impl_hash": local("account")}}
             for role in ("source", "destination")
         ]},
         "rules": [
             {"kind": "invariant", "check_boundary": "transaction_commit", "predicate": binary(
                 "ge" if input_range else "eq", binary("add", field("source"), field("destination")),
                 {"op": "int", "value": 13},
             )},
             {"kind": "transition", "check_boundary": "transaction_commit", "predicate": binary(
                 "ge", field("destination", "after"), field("destination", "before"),
             )},
         ]},
    ]))
    ids = declarations["identities"]
    signature = "() -> Bool"
    guard = ""
    request = "0i64"
    debit = "draft.left.balance - 3i64" if arithmetic else "6i64"
    credit_value = f"{credit}i64"
    invocation = f"{name}::probe()"
    if input_range is not None:
        low, high = input_range
        signature = "(value: I64) -> Bool"
        request = "0i64" if altered_request else "value"
        debit = "9i64"
        credit_value = "request"
        if not unguarded:
            guard = f"if value < {low}i64 || value > {high}i64 {{ return false; }}"
        invocation = (f"{name}::probe({low}i64) && {name}::probe({high}i64)"
                      f" && {name}::probe(5i64) && !{name}::probe(3i64) && !{name}::probe(8i64)")
    body = f'''{{
        {guard}
        match region_admit("{ids['domain']}", "{ids['record']}", record::{name}::Ledger {{
            left: record::{name}::Account {{ balance: {initial}i64 }},
            right: record::{name}::Account {{ balance: 4i64 }},
        }}, [("source", "left"), ("destination", "right")]) {{
            Some(mut region) => region_update(&mut region, {request}, |draft, request| {{
                draft.left.balance = {debit};
                draft.right.balance = {credit_value};
                true
            }}),
            None => false,
        }}
    }}'''
    program = client.call("apply_change_set", apply_request(
        workspace_id, declarations["revision"], "managed-update", [
            function("probe", signature, body, ids["plain"]),
            *publish_as("probe", contract=ids["plain"]),
            function("main", "() -> ExitStatus", f"{{ if {invocation} {{ 0 }} else {{ 1 }} }}", ids["plain"]),
            *publish_as("main", contract=ids["plain"]),
        ],
    ))
    return program, {**ids, **program["identities"]}


def check_region_static_proof(executable, root, python):
    with server(executable, root / "managed-static-author", python) as client:
        for variant, options, status, phase in (
            ("good", {}, "VERIFIED", None),
            ("bad_publish", {"credit": 6}, "REJECTED", "publication"),
            ("bad_admit", {"initial": 8}, "REJECTED", "admission"),
            ("unknown_edit", {"arithmetic": True}, "UNSUPPORTED", None),
        ):
            program, ids = author(client, variant, **options)
            verification = client.call("verify_workspace", scope(program))
            report = verification["report"]["report"]
            assert report["status"] == status, report
            if status == "VERIFIED":
                assert verification["report"]["ok"]
                assert ids["probe"] not in report["no_behavioral_obligations"], report
                evidence = report["managed_region_checks"]
                assert len(evidence) == 3, evidence
                assert {check["phase"] for check in evidence} == {"admission", "publication"}, evidence
                assert all(check["status"] == "VERIFIED" and check["implementation_hash"] == ids["probe"]
                           and check["struct_impl_hash"] == ids["record"] and check["contract_hash"] == ids["domain"]
                           and check["role_mapping"] == {"source": "left", "destination": "right"}
                           for check in evidence), evidence
                repeated = client.call("verify_workspace", scope(program))["report"]["report"]
                assert repeated["managed_region_checks"] == evidence and repeated["reused_state_checks"] >= 3, repeated
                published = client.call("commit_workspace", scope(program))
                runs = [json.loads(path.read_text())
                        for path in (Path(published["package_path"]) / "verification").glob("*.json")]
                receipts = [outcome for run in runs for outcome in run["outcomes"].values()
                            if outcome["check"].get("kind") == "managed_region_update"]
                assert {(receipt["check"]["phase"], receipt["check"]["rule_hash"]) for receipt in receipts} == {
                    (check["phase"], check["rule_hash"]) for check in evidence
                }, receipts
                assert all(receipt["status"] == "VERIFIED"
                           and receipt["context"]["phase"] == receipt["check"]["phase"]
                           for receipt in receipts), receipts
            else:
                failure, = verification["failures"]
                assert failure["evidence"]["implementation_hash"] == ids["probe"], failure
                if phase:
                    assert failure["kind"] == "managed-publication-rejected", failure
                    assert failure["evidence"]["phase"] == phase, failure
                    assert failure["evidence"]["before"] == {
                        "left.balance": options.get("initial", 9), "right.balance": 4,
                    }, failure
                    assert failure["evidence"]["after"] == {
                        "left.balance": 6, "right.balance": options.get("credit", 7),
                    }, failure
                else:
                    assert failure["kind"] == "unsupported-managed-publication", failure
                    assert not report.get("managed_region_checks"), report
                rejected = client.call("commit_workspace", scope(program), succeeds=False)
                assert rejected["code"] == "VerificationFailed", rejected
                assert rejected["verification"]["failures"] == [failure], rejected

    with patch.dict(os.environ, Z3=str(root / "unavailable-z3")):
        with server(executable, root / "managed-static-no-solver", python) as client:
            reloaded = client.call("import_package", {"path": published["package_path"]})
            rejected = client.call("build_package", {
                "snapshot_id": reloaded["snapshot_id"], "target": "linux-x86_64",
            }, succeeds=False)
            assert rejected["code"] == "ToolError" and "Z3 is required" in rejected["message"], rejected

    with server(executable, root / "managed-static-import", python) as client:
        reloaded = client.call("import_package", {"path": published["package_path"]})
        assert reloaded["snapshot_id"] == published["snapshot_id"], reloaded
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": reloaded["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            with run_timing.step("scenario", "static managed publication execution"):
                subprocess.run([built["artifact"]], check=True, timeout=10)



def check_region_symbolic_proof(executable, root, python):
    with server(executable, root / "managed-symbolic-author", python) as client:
        for variant, options, status in (
            ("symbolic_good", {"input_range": (4, 7)}, "VERIFIED"),
            ("symbolic_weak", {"input_range": (3, 7)}, "REJECTED"),
            ("symbolic_unguarded", {"input_range": (4, 7), "unguarded": True}, "UNSUPPORTED"),
            ("symbolic_altered", {"input_range": (4, 7), "altered_request": True}, "UNSUPPORTED"),
            ("symbolic_empty", {"input_range": (7, 4)}, "UNSUPPORTED"),
        ):
            program, ids = author(client, variant, **options)
            verified = client.call("verify_workspace", scope(program))
            report = verified["report"]["report"]
            assert report["status"] == status, report
            if status == "VERIFIED":
                evidence = report["managed_region_checks"]
                bounds = {"parameter": "value", "minimum": 4, "maximum": 7}
                assert len(evidence) == 3, evidence
                assert all(check["input_range"] == bounds for check in evidence), evidence
                repeated = client.call("verify_workspace", scope(program))["report"]["report"]
                assert repeated["managed_region_checks"] == evidence and repeated["reused_state_checks"] >= 3, repeated
                published = client.call("commit_workspace", scope(program))
                runs = [json.loads(path.read_text())
                        for path in (Path(published["package_path"]) / "verification").glob("*.json")]
                receipts = [outcome for run in runs for outcome in run["outcomes"].values()
                            if outcome["check"].get("kind") == "managed_region_update"]
                assert receipts and all(receipt["context"]["input_range"] == bounds for receipt in receipts), receipts
                continue

            failures = verified["failures"]
            assert failures and all(failure["evidence"]["implementation_hash"] == ids["probe"]
                                    for failure in failures), failures
            if status == "REJECTED":
                assert len(failures) == 2, failures
                for failure in failures:
                    assert failure["kind"] == "managed-publication-rejected", failure
                    row = failure["evidence"]
                    assert row["phase"] == "publication" and row["arguments"] == {"value": 3}, row
                    assert row["input_range"] == {"parameter": "value", "minimum": 3, "maximum": 7}, row
                    assert row["before"] == {"left.balance": 9, "right.balance": 4}, row
                    assert row["after"] == {"left.balance": 9, "right.balance": 3}, row
            else:
                failure, = failures
                assert failure["kind"] == "unsupported-managed-publication", failure
                assert not report.get("managed_region_checks"), report
            rejected = client.call("commit_workspace", scope(program), succeeds=False)
            assert rejected["code"] == "VerificationFailed", rejected
            assert rejected["verification"]["failures"] == failures, rejected

    with server(executable, root / "managed-symbolic-import", python) as client:
        imported = client.call("import_package", {"path": published["package_path"]})
        assert imported["snapshot_id"] == published["snapshot_id"], imported
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            with run_timing.step("scenario", "symbolic managed publication execution"):
                subprocess.run([built["artifact"]], check=True, timeout=10)
