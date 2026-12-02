"""Verify direct exclusive calls between flat contracted record operations."""

import json
import os
import subprocess

from mcp_e2e import apply_request, local, read_object, scope, server
from run_timing import step
from state_mutation_target import binary, bind, field, function


PACKAGE = "state_exclusive_call"
RECORD = f"{PACKAGE}.Bounds"
OWNED = f"Structure<{RECORD}>"
RECEIVER = json.dumps({"borrow": "exclusive", "type": OWNED}, separators=(",", ":"))
SIGNATURE = f"(self: {RECEIVER}) -> Unit"


def exact_write(implementation, contract):
    return f'call("{implementation}", "{contract}", &mut *self);'


def check_state_exclusive_call(executable, root, python):
    state = root / "state-exclusive-call-author"
    with server(executable, state, python) as client:
        published = author(client, state)

    with server(executable, root / "state-exclusive-call-builder", python) as client:
        imported = client.call("import_package", {"path": published["package_path"]})
        assert imported["snapshot_id"] == published["snapshot_id"], imported
        for optimize in (False, True):
            output = client.call("build_package", {
                "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            create, update = (output["exports"][f"{PACKAGE}.{name}"] for name in ("make", "advance"))
            source = root / "invoke-proven-exclusive-call.rs"
            executable_probe = root / "invoke-proven-exclusive-call"
            source.write_text(f"""
fn main() {{
    let mut bounds = llmlang_native::{create}();
    llmlang_native::{update}(&mut bounds);
    assert_eq!((bounds.lower, bounds.upper), (1, 1));
}}
""")
            with step("compiler", "exclusive-call probe rustc"):
                subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", source,
                                "--extern", f"llmlang_native={output['artifact']}", "-o", executable_probe],
                               check=True, timeout=30)
            with step("scenario", "exclusive-call probe execution"):
                subprocess.run([executable_probe], check=True, timeout=10)


def author(client, state):
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": "2.5.8.1.1"})
    fields = [{"name": name, "type": "I64"} for name in ("lower", "upper")]
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "bounds", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_state_contract", "id": "bounds", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {
             "fields": [{"path": [item["name"]], "type": "I64"} for item in fields],
         }}]},
         "rules": [
             {"kind": "invariant", "check_boundary": "operation_exit", "predicate": binary(
                 "and", binary("ge", field("lower"), {"op": "int", "value": 0}),
                 binary("le", field("lower"), field("upper")),
             )},
             {"kind": "invariant", "check_boundary": "write", "predicate":
              binary("le", field("upper"), {"op": "int", "value": 1})},
             {"kind": "transition", "check_boundary": "operation_exit", "predicate":
              binary("le", field("lower", "before"), field("lower", "after"))},
         ]},
        {"op": "put_structure", "id": "record", "name": RECORD, "parents": [], "fields": fields,
         "copy_policy": "forbidden", "contract_hash": local("bounds")},
        {"op": "bind_structure", "name": RECORD, "structure": local("record"),
         "expected_structure": None},
        function("make", f"() -> {OWNED}",
                 f"{{ record::{PACKAGE}::Bounds {{ lower: 0i64, upper: 0i64 }} }}"),
        *bind("make"),
        function("raise_lower", SIGNATURE, "{ self.lower = self.upper; self.lower = self.upper; }"),
    ]))
    leaf, plain = (edited["identities"][key] for key in ("raise_lower", "plain"))
    call = exact_write(leaf, plain)
    candidate = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], edited["revision"], "advance", [
            function("advance", SIGNATURE, f"{{ self.upper = 1i64; {call} }}", plain),
            {"op": "put_interface", "id": "advance_api", "name": "advance", "public_contract": plain},
            {"op": "bind", "interface": local("advance_api"), "implementation": local("advance"),
             "expected_implementation": None},
            function("delegate", SIGNATURE, f"{{ {call} }}", plain),
        ]))
    advance, delegate = (candidate["identities"][key] for key in ("advance", "delegate"))
    verification = client.call("verify_workspace", scope(candidate))
    warm = client.call("verify_workspace", scope(candidate))["report"]["report"]
    report = verification["report"]["report"]
    assert report["status"] == warm["status"] == "VERIFIED", verification
    checks = report["state_mutation_checks"]
    assert warm["state_mutation_checks"] == checks and warm["reused_state_checks"] > 0, warm
    calls = [check for check in checks if check["implementation_hash"] == advance
             and check.get("callee_impl_hash") == leaf]
    assert all(check["step"] == 2 and check["required_contract_hash"] == plain for check in calls), calls
    assert {check["callee_step"] for check in calls if check["check_boundary"] == "write"} == {1, 2}, calls
    assert any(check["implementation_hash"] == delegate
               and check["check_boundary"] == "operation_exit" for check in checks), checks
    transition, = [check for check in calls if check["rule_kind"] == "transition"]
    assert transition["writes"] == [["lower"], ["lower"]] and transition["reads"] == [["upper"], ["upper"]]
    outer, = [check for check in checks if check["implementation_hash"] == advance
              and check["rule_kind"] == "transition" and "callee_impl_hash" not in check]
    assert outer["writes"] == [["upper"], ["lower"], ["lower"]] and outer["reads"] == transition["reads"]

    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
    saved_steps = set()
    for run_id in verification["run_ids"]:
        run = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{run['obligation_hash']}")["row"]
        if obligation["kind"] == "structure_contract_check" and obligation["caller_impl_hash"] == advance:
            blob = json.loads((state / run["evidence_ref"]).read_text())
            context = blob["outcomes"][run["obligation_hash"]]["context"]
            if context.get("required_contract_hash") == plain and "callee_step" in context:
                saved_steps.add(context["callee_step"])
    assert saved_steps == {1, 2}, saved_steps

    published = client.call("commit_workspace", scope(candidate))
    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    bad = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "invalid-callee-transition", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            function("invalid_order", SIGNATURE,
                     f"{{ self.lower = 1i64; {call} self.upper = 1i64; self.lower = 1i64; }}", plain),
        ]))
    invalid_order = bad["identities"]["invalid_order"]
    refused = client.call("commit_workspace", scope(bad), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    failure, = [failure for failure in refused["verification"]["failures"]
                if failure["evidence"]["implementation_hash"] == invalid_order
                and failure["evidence"].get("rule_kind") == "transition"]
    evidence = failure["evidence"]
    assert evidence["callee_impl_hash"] == leaf and evidence["required_contract_hash"] == plain, evidence
    assert evidence["before"] == {"lower": 1, "upper": 0}, evidence
    assert evidence["after"] == {"lower": 0, "upper": 0}, evidence
    assert any(check["implementation_hash"] == invalid_order and check["rule_kind"] == "transition"
               and "callee_impl_hash" not in check and check["status"] == "VERIFIED"
               for check in refused["verification"]["report"]["report"]["state_mutation_checks"]), refused

    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    opaque = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "unmodeled-delegation", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            function("indirect", SIGNATURE, f"{{ {exact_write(delegate, plain)} }}", plain),
        ]))
    refused = client.call("commit_workspace", scope(opaque), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    assert any(failure["kind"] == "unsupported-state-contract"
               and failure["evidence"]["implementation_hash"] == opaque["identities"]["indirect"]
               for failure in refused["verification"]["failures"]), refused
    return published
