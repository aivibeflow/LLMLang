"""Prove a closed literal managed update and reject weaker evidence."""

import json
import os
from pathlib import Path
import subprocess
from unittest.mock import patch

from associated_operations_target import EDITION, PLAIN, function, publish_as, version
from mcp_e2e import apply_request, local, published_verification_runs, scope, server
import run_timing


def check_published_region_runs(published, ids, expected_count):
    runs = [run for run, obligation in published_verification_runs(published["package_path"])
            if obligation["kind"] == "structure_contract_check"
            and obligation["callerImplHash"] == ids["probe"] and obligation["structImplHash"] == ids["record"]]
    assert len({run["obligationHash"] for run in runs}) == expected_count, runs
    assert all(run["status"] == "VERIFIED" for run in runs), runs


def author(client, variant, initial=9, credit=7, arithmetic=False, *,
           input_range=None, unguarded=False, altered_request=False,
           transfer=False, opening_credit=4, wrong_field=False, repetitions=1, cancel=False):
    name = f"static_region_{variant}"
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]

    def field(role, phase="current"):
        return {"op": "field", "role": role, "state": phase, "path": ["balance"]}

    def binary(operator, left, right):
        return {"op": "binary", "operator": operator, "left": left, "right": right}

    def total(phase):
        return binary("add", field("source", phase), field("destination", phase))

    invariant = (
        binary("ge", field("source"), {"op": "int", "value": 0}) if transfer
        else binary("ge" if input_range else "eq", total("current"), {"op": "int", "value": 13})
    )
    transition = (
        binary("eq", total("before"), total("after")) if transfer
        else binary("ge", field("destination", "after"), field("destination", "before"))
    )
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
             {"kind": "invariant", "check_boundary": "transaction_commit", "predicate": invariant},
             {"kind": "transition", "check_boundary": "transaction_commit", "predicate": transition},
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
        inside = [f"{name}::probe({value}i64)" for value in (low, (low + high) // 2, high)]
        outside = [f"!{name}::probe({value}i64)" for value in (low - 1, high + 1)]
        invocation = " && ".join(inside + outside)
    if transfer:
        debit = f"draft.{'right' if wrong_field else 'left'}.balance - request"
        credit_value = "draft.right.balance + request"
    assignments = [f"draft.left.balance = {debit};", f"draft.right.balance = {credit_value};"]
    if repetitions > 1:
        following = (["draft.left.balance = draft.left.balance + request;",
                      "draft.right.balance = draft.right.balance - request;"] if cancel else assignments)
        assignments = assignments + following * (repetitions - 1)
    writes = "\n                ".join(assignments)
    body = f'''{{
        {guard}
        match region_admit("{ids['domain']}", "{ids['record']}", record::{name}::Ledger {{
            left: record::{name}::Account {{ balance: {initial}i64 }},
            right: record::{name}::Account {{ balance: {opening_credit}i64 }},
        }}, [("source", "left"), ("destination", "right")]) {{
            Some(mut region) => region_update(&mut region, {request}, |draft, request| {{
                {writes}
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


def check_region_static_proof(executable, root):
    # The author and import blocks share the suite catalog; the proofs reused
    # by the repeated verifies belong to the same workspaces.
    with server(executable, root) as client:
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
                check_published_region_runs(published, ids, len(evidence))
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

    # The solver-free catalog needs a daemon that inherited the unavailable
    # Z3 at startup.
    with patch.dict(os.environ, Z3=str(root / "unavailable-z3")):
        with server(executable, root / "managed-static-no-solver") as client:
            reloaded = client.call("import_package", {"path": published["package_path"]})
            rejected = client.call("build_package", {
                "snapshot_id": reloaded["snapshot_id"], "target": "linux-x86_64",
            }, succeeds=False)
            assert rejected["code"] == "ToolError" and "Z3 is required" in rejected["message"], rejected

    with server(executable, root) as client:
        reloaded = client.call("import_package", {"path": published["package_path"]})
        assert reloaded["snapshot_id"] == published["snapshot_id"], reloaded
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": reloaded["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            with run_timing.step("scenario", "static managed publication execution"):
                subprocess.run([built["artifact"]], check=True, timeout=10)



def check_region_symbolic_proof(executable, root):
    # The author and import blocks share the suite catalog; the proofs reused
    # by the repeated verifies belong to the same workspaces.
    with server(executable, root) as client:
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
                check_published_region_runs(published, ids, len(evidence))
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

    with server(executable, root) as client:
        imported = client.call("import_package", {"path": published["package_path"]})
        assert imported["snapshot_id"] == published["snapshot_id"], imported
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            with run_timing.step("scenario", "symbolic managed publication execution"):
                subprocess.run([built["artifact"]], check=True, timeout=10)


def _solver_calls():
    journal = os.environ.get(run_timing.JOURNAL)
    if journal is None:
        return None
    return sum(row.get("category") == "solver" and row.get("step") == "Z3"
               for row in map(json.loads, Path(journal).read_text().splitlines()))


def check_region_checked_transfer(executable, root):
    maximum = 2**63 - 1
    accepted = []
    # The author block shares the suite catalog; its transfer publications use
    # package names unique across the suite, so no version keys are needed.
    with server(executable, root) as client:
        for variant, options, status in (
            ("transfer_exact", {"input_range": (1, 3)}, "VERIFIED"),
            ("transfer_overflow", {"input_range": (1, 2), "opening_credit": maximum - 1}, "REJECTED"),
            ("transfer_contract", {"input_range": (1, 10)}, "REJECTED"),
            ("transfer_other_field", {"input_range": (1, 3), "wrong_field": True}, "UNSUPPORTED"),
            ("chained_exact", {"input_range": (1, 3), "repetitions": 2}, "VERIFIED"),
            ("chained_overflow", {"input_range": (1, 2), "repetitions": 2,
                                  "opening_credit": maximum - 2}, "REJECTED"),
            ("chained_cancel", {"input_range": (1, 2), "repetitions": 2, "cancel": True,
                                "opening_credit": maximum - 1}, "REJECTED"),
            ("chained_contract", {"input_range": (1, 5), "repetitions": 2}, "REJECTED"),
            ("chained_three", {"input_range": (1, 2), "repetitions": 3}, "UNSUPPORTED"),
        ):
            program, ids = author(client, variant, transfer=True, **options)
            verified = client.call("verify_workspace", scope(program))
            report = verified["report"]["report"]
            assert report["status"] == status, report
            if status == "VERIFIED":
                evidence = report["managed_region_checks"]
                steps = [row for row in evidence if row["phase"] == "arithmetic"]
                repeats = options.get("repetitions", 1)
                expected_steps = [
                    (2 * index + offset, [[field, "balance"]], operator)
                    for index in range(repeats)
                    for offset, field, operator in ((1, "left", "sub"), (2, "right", "add"))
                ]
                assert len(evidence) == 2 * repeats + 3, evidence
                assert all(row["status"] == "VERIFIED" and row["implementation_hash"] == ids["probe"]
                           for row in evidence), evidence
                assert [(row["step"], row["writes"], row["arithmetic"]["operator"]) for row in steps] == expected_steps
                if repeats == 2:
                    assert steps[2]["arithmetic"]["base"] == steps[0]["arithmetic"], steps
                    assert steps[3]["arithmetic"]["base"] == steps[1]["arithmetic"], steps
                accepted.append((variant, len(evidence), client.call("commit_workspace", scope(program))))
                continue

            failure, = verified["failures"]
            row = failure["evidence"]
            assert row["implementation_hash"] == ids["probe"], row
            if variant in ("transfer_overflow", "chained_overflow", "chained_cancel"):
                assert failure["kind"] == "managed-arithmetic-out-of-range", failure
                second = variant == "chained_overflow"
                assert row["phase"] == "arithmetic" and row["step"] == (4 if second else 2), row
                assert row["arguments"] == {"value": 2} and row["writes"] == [["right", "balance"]], row
                first = {"operator": "add", "base": options["opening_credit"], "parameter": "value"}
                assert row["arithmetic"] == ({**first, "base": first} if second else first), row
                assert row["operands"] == {"base": maximum if second else maximum - 1, "request": 2}, row
                assert row["before"] == {"left.balance": 9, "right.balance": options["opening_credit"]}, row
                assert "after" not in row, row
            elif variant in ("transfer_contract", "chained_contract"):
                assert failure["kind"] == "managed-publication-rejected", failure
                failing_input = 5 if variant == "chained_contract" else 10
                assert row["phase"] == "publication" and row["arguments"] == {"value": failing_input}, row
                assert row["after"] == {"left.balance": -1, "right.balance": 14}, row
            else:
                assert failure["kind"] == "unsupported-managed-publication", failure
            rejected = client.call("commit_workspace", scope(program), succeeds=False)
            assert rejected["code"] == "VerificationFailed", rejected
            assert rejected["verification"]["failures"] == [failure], rejected

    # The import block counts solver calls during each build: the first
    # (unoptimized) build must re-verify the imported proofs, so it needs a
    # catalog without receipts for these obligations. It shares the proof-free
    # reload catalog with the other proof-free import blocks.
    with server(executable, root / "reload") as client:
        for variant, proof_count, published in accepted:
            imported = client.call("import_package", {"path": published["package_path"]})
            assert imported["snapshot_id"] == published["snapshot_id"], imported
            for optimize in (False, True):
                before = _solver_calls()
                with run_timing.step("scenario", f"{variant} build O{3 if optimize else 0}"):
                    built = client.call("build_package", {
                        "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                    })
                if before is not None:
                    # O3 changes code generation and reuses the successful proof in the same store.
                    calls = _solver_calls() - before
                    assert calls == (0 if optimize else proof_count), (variant, optimize, calls)
                with run_timing.step("scenario", f"{variant} execution"):
                    subprocess.run([built["artifact"]], check=True, timeout=10)
