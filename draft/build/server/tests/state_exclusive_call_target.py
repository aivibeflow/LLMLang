"""Verify exact exclusive calls between contracted record operations."""

import json
import os
import subprocess

from associated_operations_target import EDITION, PLAIN, borrow, version
from mcp_e2e import apply_request, local, published_verification_runs, read_object, scope, server
from run_timing import step
from state_mutation_target import binary, bind, field, function


PACKAGE = "state_exclusive_call"
RECORD = f"{PACKAGE}.Bounds"
OWNED = f"Structure<{RECORD}>"
RECEIVER = json.dumps({"borrow": "exclusive", "type": OWNED}, separators=(",", ":"))
SIGNATURE = f"(self: {RECEIVER}) -> Unit"


def exact_write(implementation, contract):
    return f'call("{implementation}", "{contract}", &mut *self);'


def check_state_exclusive_call(executable, root):
    # The author and builder blocks share the suite catalog: the builder
    # imports the package the author committed into the same directory.
    with server(executable, root) as client:
        published = author(client)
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


def projected_state_rule(kind, boundary, predicate):
    return {"kind": kind, "check_boundary": boundary, "predicate": predicate}


def projected_state_contract(fields, rules):
    return {"op": "put_state_contract", "id": "rules", "kind": "structure",
            "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                {"path": path, "type": "I64"} for path in fields
            ]}}]}, "rules": rules}


def projected_record(id, name, fields, parents=(), contract=None):
    record = {"op": "put_structure", "id": id, "name": name, "copy_policy": "copyable",
              "parents": list(parents), "fields": [{"name": name, "type": kind} for name, kind in fields]}
    if contract is not None:
        record["contract_hash"] = contract
    return [record, {"op": "bind_structure", "name": name, "structure": local(id), "expected_structure": None}]


def check_projected_exclusive_call(executable, root):
    provider = "projected_exclusive_provider"
    leaf_type = f"Structure<{provider}.Leaf>"
    leaf_signature = f"(self: {borrow(leaf_type, 'exclusive')}) -> Unit"
    lower_path = ["left", "base", "lower"]
    upper_path = ["left", "base", "upper"]
    with server(executable, root / "projected-author") as client:
        workspace = client.call("create_package", {"name": provider, "language_version": EDITION})
        leaf_candidate = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "leaf", [
            version("1"), PLAIN,
            projected_state_contract([["lower"], ["upper"]], [
                projected_state_rule("invariant", "operation_exit", binary("and",
                    binary("ge", field("lower"), {"op": "int", "value": 0}),
                    binary("le", field("lower"), field("upper")))),
                projected_state_rule("invariant", "write", binary("le", field("upper"), {"op": "int", "value": 2})),
                projected_state_rule("transition", "operation_exit", binary("le", field("upper", "before"),
                                                                            field("upper", "after"))),
            ]),
            *projected_record("leaf", f"{provider}.Leaf", [("lower", "I64"), ("upper", "I64")], contract=local("rules")),
            function("advance", leaf_signature, "{ self.upper = 2i64; self.lower = 1i64; }"), *bind("advance"),
        ]))
        dependency = client.call("commit_workspace", scope(leaf_candidate))
        leaf, leaf_rules, callee, required = (leaf_candidate["identities"][key] for key in ("leaf", "rules", "advance", "plain"))
        for allowed in (False, True):
            maximum = int(allowed)
            consumer = f"projected_exclusive_{'valid' if allowed else 'invalid'}"
            owner_type = f"Structure<{consumer}.Owner>"
            signature = f"(self: {borrow(owner_type, 'exclusive')}) -> Unit"
            exact = f'call("{callee}", "{required}", &mut self.left.base);'
            alias = f'let slot = &mut self.left.base; call("{callee}", "{required}", slot);'
            workspace = client.call("create_package", {"name": consumer, "language_version": EDITION})
            staged = [function("staged", signature, f"{{ self.left.base.upper = 1i64; {exact} self.left.base.upper = 2i64; }}"),
                      *bind("staged"), function("aliased", signature, f"{{ {alias} }}"),
                      *bind("aliased")] if allowed else []
            candidate = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "call", [
                version("1"), PLAIN,
                {"op": "pin_dependency", "name": provider, "version": dependency["version"], "expected_version": None},
                projected_state_contract([lower_path, upper_path], [
                    projected_state_rule("invariant", "write", binary("le", {**field("lower"), "path": lower_path},
                                                                      {"op": "int", "value": maximum})),
                    projected_state_rule("transition", "operation_exit", binary("le",
                        {**field("lower", "before"), "path": lower_path},
                        {**field("lower", "after"), "path": lower_path})),
                ]),
                *projected_record("branch", f"{consumer}.Branch", [("base", {"struct_impl_hash": leaf})]),
                *projected_record("owner", f"{consumer}.Owner", [("reserve", "I64")],
                                  parents=[{"name": "left", "struct_impl_hash": local("branch")}], contract=local("rules")),
                function("make", f"() -> {owner_type}", f"""{{ record::{consumer}::Owner {{
                    left: record::{consumer}::Branch {{ base: record::{provider}::Leaf {{ lower: 0i64, upper: 0i64 }} }},
                    reserve: 7i64,
                }} }}"""), *bind("make"),
                function("update", signature, f"{{ {exact} }}"), *bind("update"),
                *staged,
            ]))
            ids = candidate["identities"]
            with step("scenario", f"projected exclusive verify ({allowed})"):
                verified = client.call("verify_workspace", scope(candidate))
            report = verified["report"]["report"]
            assert report["status"] == ("VERIFIED" if allowed else "REJECTED"), verified
            checks = [row for row in report["state_mutation_checks"] if row["implementation_hash"] == ids["update"]]
            projection = [{"name": "left", "struct_impl_hash": ids["branch"]}, {"name": "base", "struct_impl_hash": leaf}]
            assert checks and all(row["callee_impl_hash"] == callee and row["required_contract_hash"] == required
                                  and row["component_projection"] == projection and row["step"] == 1 for row in checks), checks
            observation = [row for row in checks if row["check_boundary"] == "observation"]
            assert len(observation) == 3 and all(not row["writes"] and row["status"] == "VERIFIED" for row in observation)
            writes = [row for row in checks if row["check_boundary"] == "write"]
            assert len(writes) == 4 and all(row["writes"] == [[upper_path, lower_path][row["callee_step"] - 1]]
                                            for row in writes), writes
            exits = [row for row in checks if row["check_boundary"] == "operation_exit"]
            assert len(exits) == 3 and all(row["status"] == "VERIFIED" and row["writes"] == [upper_path, lower_path]
                                           for row in exits), exits
            assert {(tuple(row["component_path"]), row["contract_hash"]) for row in exits} == {
                ((), ids["rules"]), (("left", "base"), leaf_rules),
            }, exits
            if not allowed:
                failure, = verified["failures"]
                evidence = failure["evidence"]
                assert evidence["component_path"] == [] and evidence["callee_step"] == 2, evidence
                assert evidence["before"]["left.base.lower"] == 0 and evidence["after"]["left.base.lower"] == 1, evidence
                assert evidence["before"]["left.base.upper"] == evidence["after"]["left.base.upper"] == 2, evidence
                denied = client.call("commit_workspace", scope(candidate), succeeds=False)
                assert denied["code"] == "VerificationFailed" and denied["verification"]["failures"] == verified["failures"], denied
                continue
            alias_checks = [row for row in report["state_mutation_checks"]
                            if row["implementation_hash"] == ids["aliased"]]
            assert alias_checks == [{**row, "implementation_hash": ids["aliased"]} for row in checks], alias_checks
            warm = client.call("verify_workspace", scope(candidate))["report"]["report"]
            assert warm["state_mutation_checks"] == report["state_mutation_checks"] and warm["reused_state_checks"] > 0, warm
            staged_checks = [row for row in report["state_mutation_checks"] if row["implementation_hash"] == ids["staged"]]
            observed = [row for row in staged_checks if row["check_boundary"] == "observation"]
            assert len(observed) == 3 and all(row["step"] == 2 and row["callee_impl_hash"] == callee for row in observed), observed
            staged_writes = [row for row in staged_checks if row["check_boundary"] == "write"]
            assert {(row["step"], row.get("callee_step")) for row in staged_writes} == {(1, None), (2, 1), (2, 2), (3, None)}
            call_exits = [row for row in staged_checks if row["check_boundary"] == "operation_exit"
                          and row.get("callee_impl_hash") == callee]
            assert len(call_exits) == 2 and all(row["component_path"] == ["left", "base"] and row["step"] == 2
                                                and row["writes"] == [upper_path, lower_path] for row in call_exits), call_exits
            caller_exits = [row for row in staged_checks if row["check_boundary"] == "operation_exit"
                            and "callee_impl_hash" not in row]
            assert len(caller_exits) == 3 and all(row["writes"] == [upper_path, upper_path, lower_path, upper_path]
                                                  for row in caller_exits), caller_exits
            published = client.call("commit_workspace", scope(candidate))
            saved = [(run, obligation) for run, obligation in published_verification_runs(published["package_path"])
                     if obligation["kind"] == "structure_contract_check" and obligation["callerImplHash"] == ids["update"]]
            assert all(run["status"] == "VERIFIED" for run, _ in saved), saved
            assert len({run["obligationHash"] for run, _ in saved}) == len(checks), saved
            assert len({obligation["verificationContextHash"] for _, obligation in saved}) == len(checks), saved

        workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
        invalid = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"], "midpoint", [
            version("2", "1"), PLAIN,
            function("midpoint", signature, f"{{ self.left.base.lower = 1i64; {exact} self.left.base.upper = 2i64; }}"),
            function("caller_exit", signature, f"{{ self.left.base.upper = 1i64; {exact} self.left.base.upper = 1i64; }}"),
        ]))
        denied = client.call("commit_workspace", scope(invalid), succeeds=False)
        assert denied["code"] == "VerificationFailed", denied
        failures = denied["verification"]["failures"]
        assert len(failures) == 2, failures
        failure, = [row for row in failures if row["evidence"]["implementation_hash"] == invalid["identities"]["midpoint"]]
        assert failure["kind"] == "state-invariant-on-observation", failure
        evidence = failure["evidence"]
        assert evidence["component_path"] == ["left", "base"] and evidence["step"] == 2, evidence
        assert evidence["callee_impl_hash"] == callee and evidence["writes"] == [], evidence
        assert evidence["before"] == evidence["after"] == {"left.base.lower": 1, "left.base.upper": 0}, evidence
        midpoint = [row for row in denied["verification"]["report"]["report"]["state_mutation_checks"]
                    if row["implementation_hash"] == invalid["identities"]["midpoint"]]
        assert all(row["status"] == "VERIFIED" for row in midpoint if row["check_boundary"] == "operation_exit"), midpoint
        failure, = [row for row in failures if row["evidence"]["implementation_hash"] == invalid["identities"]["caller_exit"]]
        evidence = failure["evidence"]
        assert evidence["rule_kind"] == "transition" and evidence["check_boundary"] == "operation_exit", evidence
        assert evidence["component_path"] == ["left", "base"] and "callee_impl_hash" not in evidence, evidence
        assert evidence["before"]["left.base.upper"] == 2 and evidence["after"]["left.base.upper"] == 1, evidence
        call_exit, = [row for row in denied["verification"]["report"]["report"]["state_mutation_checks"]
                      if row["implementation_hash"] == invalid["identities"]["caller_exit"]
                      and row["rule_kind"] == "transition" and row.get("callee_impl_hash") == callee]
        assert call_exit["status"] == "VERIFIED" and call_exit["writes"] == [upper_path, lower_path], call_exit

        workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
        indirect = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"], "alias", [
            version("2", "1"), PLAIN,
            function("staged_alias", signature, f"{{ self.left.base.upper = 1i64; {alias} }}"),
            function("repeated", signature, f"{{ {exact} {exact} }}"),
            function("repeated_alias", signature, f"{{ {alias} {exact} }}"),
            function("guarded", signature, f"{{ if self.left.base.lower == 0i64 {{ {exact} }} }}"),
        ]))
        denied = client.call("commit_workspace", scope(indirect), succeeds=False)
        assert denied["code"] == "VerificationFailed", denied
        unsupported = {row["evidence"]["implementation_hash"] for row in denied["verification"]["failures"]
                       if row["kind"] == "unsupported-state-contract" and row["evidence"].get("callee_impl_hash") == callee
                       and row["evidence"].get("required_contract_hash") == required}
        assert unsupported == {indirect["identities"][name]
                               for name in ("staged_alias", "repeated", "repeated_alias", "guarded")}, denied

    with server(executable, root / "projected-import") as client:
        for snapshot in (dependency, published):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"], imported
        source = root / "projected.rs"
        probe = root / "projected-probe"
        for optimize in (False, True):
            level = 3 if optimize else 0
            output = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                    "target": "linux-x86_64", "optimize": optimize})
            make, update, staged, aliased = (output["exports"][f"{consumer}.{name}"]
                                             for name in ("make", "update", "staged", "aliased"))
            source.write_text(f"""fn main() {{
                let mut value = llmlang_native::{make}();
                llmlang_native::{update}(&mut value);
                assert_eq!((value.left.base.lower, value.left.base.upper, value.reserve), (1, 2, 7));
                let mut value = llmlang_native::{make}();
                llmlang_native::{aliased}(&mut value);
                assert_eq!((value.left.base.lower, value.left.base.upper, value.reserve), (1, 2, 7));
                let mut value = llmlang_native::{make}();
                llmlang_native::{staged}(&mut value);
                assert_eq!((value.left.base.lower, value.left.base.upper, value.reserve), (1, 2, 7));
            }}""")
            with step("compiler", f"projected exclusive probe rustc O{level}"):
                subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}", source,
                                "--extern", f"llmlang_native={output['artifact']}", "-o", probe], check=True, timeout=30)
            with step("scenario", f"projected exclusive probe execution O{level}"):
                subprocess.run([probe], check=True, timeout=10)


def author(client):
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
    saved_obligations = set()
    for run_id in verification["run_ids"]:
        run = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{run['obligation_hash']}")["row"]
        if obligation["kind"] == "structure_contract_check" and obligation["caller_impl_hash"] == advance:
            assert run["status"] == "VERIFIED", run
            saved_obligations.add(run["obligation_hash"])
    assert len(saved_obligations) == sum(check["implementation_hash"] == advance for check in checks)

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
