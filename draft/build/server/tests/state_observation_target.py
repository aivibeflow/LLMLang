"""Check an exact shared projection during a flat contracted update."""

import json
import os
import subprocess

from mcp_e2e import apply_request, local, read_object, scope, server
from state_mutation_target import binary, bind, field, function


PACKAGE = "state_observation"
RECORD = f"{PACKAGE}.Bounds"
OWNED = f"Structure<{RECORD}>"


def receiver(mode):
    return json.dumps({"borrow": mode, "type": OWNED}, separators=(",", ":"))


def exact_read(implementation, contract):
    return f'call("{implementation}", "{contract}", &*self);'


def check_state_observation(executable, root, python):
    state = root / "state-observation-author"
    with server(executable, state, python) as client:
        published = author(client, state)

    with server(executable, root / "state-observation-builder", python) as client:
        imported = client.call("import_package", {"path": published["package_path"]})
        assert imported["snapshot_id"] == published["snapshot_id"], imported
        for optimize in (False, True):
            output = client.call("build_package", {
                "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            create, update, inspect = (output["exports"][f"{PACKAGE}.{name}"]
                                       for name in ("make", "advance", "inspect"))
            source = root / "invoke-proven-observation.rs"
            binary = root / "invoke-proven-observation"
            source.write_text(f"""
fn main() {{
    let mut bounds = llmlang_native::{create}();
    assert_eq!(llmlang_native::{inspect}(&bounds), 0);
    llmlang_native::{update}(&mut bounds);
    assert_eq!((bounds.lower, llmlang_native::{inspect}(&bounds)), (1, 1));
}}
""")
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", source,
                            "--extern", f"llmlang_native={output['artifact']}", "-o", binary],
                           check=True, timeout=30)
            subprocess.run([binary], check=True, timeout=10)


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
                 binary("and", binary("le", field("lower"), field("upper")),
                        binary("le", field("upper"), {"op": "int", "value": 1})),
             )},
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
        function("inspect", f"(self: {receiver('shared')}) -> I64", "{ self.upper }"),
        *bind("inspect"),
    ]))
    inspect, plain = (edited["identities"][key] for key in ("inspect", "plain"))
    read = exact_read(inspect, plain)
    signature = f"(self: {receiver('exclusive')}) -> Unit"
    candidate = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], edited["revision"], "advance", [
            function("advance", signature, f"{{ self.upper = 1i64; {read} self.lower = self.upper; }}",
                     plain),
            {"op": "put_interface", "id": "advance_api", "name": "advance", "public_contract": plain},
            {"op": "bind", "interface": local("advance_api"), "implementation": local("advance"),
             "expected_implementation": None},
        ]))
    advance = candidate["identities"]["advance"]
    positive = client.call("verify_workspace", scope(candidate))
    repeated = client.call("verify_workspace", scope(candidate))
    report = positive["report"]["report"]
    warm = repeated["report"]["report"]
    assert report["status"] == warm["status"] == "VERIFIED", positive
    checks = report["state_mutation_checks"]
    observation, = [check for check in checks if check.get("callee_impl_hash") == inspect]
    assert observation["implementation_hash"] == advance, observation
    assert observation["check_boundary"] == "observation" and observation["step"] == 2, observation
    assert observation["declared_boundary"] == "operation_exit", observation
    assert observation["required_contract_hash"] == plain and observation["reads"] == [["upper"]], observation
    assert warm["state_mutation_checks"] == checks and warm["reused_state_checks"] > 0, warm
    assert all(check["check_boundary"] == "observation"
               for check in checks if check["implementation_hash"] == inspect), checks

    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
    contexts = []
    for run_id in positive["run_ids"]:
        run = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{run['obligation_hash']}")["row"]
        if obligation["kind"] == "structure_contract_check" and obligation["caller_impl_hash"] == advance:
            blob = json.loads((state / run["evidence_ref"]).read_text())
            contexts.append(blob["outcomes"][run["obligation_hash"]]["context"])
    assert any(context.get("required_contract_hash") == plain for context in contexts), contexts

    published = client.call("commit_workspace", scope(candidate))
    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    bad = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "invalid-midpoint", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            function("invalid_order", signature, f"{{ self.lower = 1i64; {read} self.upper = self.lower; }}",
                     plain),
        ]))
    invalid_order = bad["identities"]["invalid_order"]
    refused = client.call("commit_workspace", scope(bad), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    failure, = refused["verification"]["failures"]
    assert failure["kind"] == "state-invariant-on-observation", failure
    evidence = failure["evidence"]
    assert evidence["implementation_hash"] == invalid_order and evidence["callee_impl_hash"] == inspect, evidence
    assert evidence["before"] == evidence["after"] == {"lower": 1, "upper": 0}, evidence
    bad_checks = refused["verification"]["report"]["report"]["state_mutation_checks"]
    assert {check["rule_kind"] for check in bad_checks if check["implementation_hash"] == invalid_order
            and check["check_boundary"] == "operation_exit" and check["status"] == "VERIFIED"
            } == {"invariant", "transition"}, bad_checks

    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    opaque = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "unmodeled-observer", [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            function("opaque", f"(self: {receiver('shared')}) -> I64",
                     "{ let copy = self.upper; copy }", plain),
        ]))
    opaque_read = exact_read(opaque["identities"]["opaque"], plain)
    unsupported = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], opaque["revision"], "unknown-call", [
            function("unsupported", signature,
                     f"{{ self.lower = 1i64; {opaque_read} self.upper = self.lower; }}", plain),
        ]))
    refused = client.call("commit_workspace", scope(unsupported), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    assert any(failure["kind"] == "unsupported-state-contract"
               and failure["evidence"]["implementation_hash"] == unsupported["identities"]["unsupported"]
               for failure in refused["verification"]["failures"]), refused
    return published
