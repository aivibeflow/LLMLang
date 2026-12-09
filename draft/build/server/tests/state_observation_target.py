"""Check an exact shared projection during a flat contracted update."""

import json
import os
from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, published_verification_runs, read_object, scope, server
from state_mutation_target import binary, bind, field, function


PACKAGE = "state_observation"
RECORD = f"{PACKAGE}.Bounds"
OWNED = f"Structure<{RECORD}>"


def receiver(mode):
    return json.dumps({"borrow": mode, "type": OWNED}, separators=(",", ":"))


def exact_read(implementation, contract):
    return f'call("{implementation}", "{contract}", &*self);'


def check_state_observation(executable, root):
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
    saved_obligations = set()
    for run_id in positive["run_ids"]:
        run = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
        obligation = read_object(client, f"{uri}/verification_obligations/{run['obligation_hash']}")["row"]
        if obligation["kind"] == "structure_contract_check" and obligation["caller_impl_hash"] == advance:
            assert run["status"] == "VERIFIED", run
            saved_obligations.add(run["obligation_hash"])
    assert len(saved_obligations) == sum(check["implementation_hash"] == advance for check in checks)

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


def check_staged_projected_observation(executable, root):
    from associated_operations_target import EDITION, PLAIN, borrow, version
    from state_exclusive_call_target import (
        projected_record, projected_state_contract, projected_state_rule,
    )

    package = "staged_projected_observation"
    inner = f"Structure<{package}.Leaf>"
    outer = f"Structure<{package}.Owner>"
    place = "self.left.base"
    sibling_type = f"Structure<{package}.Audit>"
    sibling_read = ["right", "stamp"]
    lower, upper = ([*place.split(".")[1:], name] for name in ("lower", "upper"))
    audit = [*place.split(".")[1:], "audit"]
    zero, one = ({"op": "int", "value": value} for value in (0, 1))

    def projected(path):
        return {**field(path[-1]), "path": path}

    leaf_rules = {**projected_state_contract([["lower"], ["upper"]], [
        projected_state_rule("invariant", "write", binary("le", field("upper"), one)),
        projected_state_rule("invariant", "operation_exit", binary("ge", field("lower"), zero)),
        projected_state_rule("transition", "operation_exit", binary("le", field("lower", "before"),
                                                                    field("lower", "after"))),
    ]), "id": "leaf_rules"}
    owner_rules = {**projected_state_contract([lower, upper], [
        projected_state_rule("invariant", "operation_exit", binary("le", projected(lower), projected(upper))),
    ]), "id": "owner_rules"}

    with server(executable, root) as client:
        workspace = client.call("create_package", {"name": package, "language_version": EDITION})
        base = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "declare", [
            version("1"), PLAIN, leaf_rules, owner_rules,
            *projected_record("leaf", f"{package}.Leaf", [("lower", "I64"), ("upper", "I64"), ("audit", "I64")],
                              contract=local("leaf_rules")),
            *projected_record("branch", f"{package}.Branch", [("base", {"struct_impl_hash": local("leaf")})]),
            *projected_record("audit", f"{package}.Audit", [("stamp", "I64")]),
            *projected_record("owner", f"{package}.Owner", [], [
                {"name": "left", "struct_impl_hash": local("branch")},
                {"name": "right", "struct_impl_hash": local("audit")},
            ], local("owner_rules")),
            function("make", f"() -> {outer}", f"""{{ record::{package}::Owner {{
                left: record::{package}::Branch {{ base: record::{package}::Leaf {{ lower: 0i64, upper: 0i64, audit: 7i64 }} }},
                right: record::{package}::Audit {{ stamp: 29i64 }},
            }} }}"""), *bind("make"),
            function("inspect", f"(self: {borrow(inner, 'shared')}) -> I64", "{ self.upper }"), *bind("inspect"),
            function("inspect_lower", f"(self: {borrow(inner, 'shared')}) -> I64", "{ self.lower }"),
            *bind("inspect_lower"),
            function("inspect_audit", f"(self: {borrow(inner, 'shared')}) -> I64", "{ self.audit }"),
            *bind("inspect_audit"),
            function("inspect_sibling", f"(self: {borrow(sibling_type, 'shared')}) -> I64", "{ self.stamp }"),
            *bind("inspect_sibling"),
        ]))
        ids = base["identities"]
        published = client.call("commit_workspace", scope(base))
        published_path = Path(published["package_path"])
        published_bytes = {path.name: path.read_bytes() for path in published_path.iterdir() if path.is_file()}
        accepted = {}

        def observe(callee, argument=place):
            return f'call("{callee}", "{ids["plain"]}", &{argument});'

        def write(path):
            return f"self.{'.'.join(path)} = 1i64;"

        signature = f"(self: {borrow(outer, 'exclusive')}) -> Unit"
        projection = [{"name": name, "struct_impl_hash": ids[pin]} for name, pin in (
            ("left", "branch"), ("base", "leaf"),
        )]

        cases = ("single", "good", "bad", "opaque", "disjoint", "disjoint-opaque", "disjoint-invalid",
                 "sibling", "sibling-opaque", "sibling-invalid")
        for kind in cases:
            branch = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
            invalid_midpoint = kind == "bad" or kind.endswith("-invalid")
            disjoint = kind.startswith("disjoint")
            sibling = kind.startswith("sibling")
            opaque_reader = kind == "opaque" or kind.endswith("-opaque")
            first, second = (lower, upper) if invalid_midpoint else (upper, lower)
            first_observer, first_read, first_place = "inspect", upper, place
            if disjoint:
                first_observer, first_read = "inspect_audit", audit
            if sibling:
                first_observer, first_read, first_place = "inspect_sibling", sibling_read, "self.right"
            first_call = observe(ids[first_observer], first_place)
            last_call = observe(ids["inspect_lower"])
            if opaque_reader:
                field_name = first_read[-1]
                observer_type = sibling_type if sibling else inner
                opaque = client.call("apply_change_set", apply_request(
                    branch["workspace_id"], branch["revision"], "opaque-reader", [
                        PLAIN,
                        function("opaque", f"(self: {borrow(observer_type, 'shared')}) -> I64",
                                 f"{{ let copy = self.{field_name}; copy }}"),
                    ]))
                branch = opaque
                opaque_call = observe(opaque["identities"]["opaque"], first_place)
                if disjoint or sibling:
                    first_call = opaque_call
                else:
                    last_call = opaque_call

            writes_in_order = [first, second]
            statements = [write(first), first_call, write(second)]
            expected_observations = [(2, first_observer, first_read)]
            expected_write_steps = [1, 3]
            if kind in {"good", "bad", "opaque"}:
                # The last two calls see the same state but have distinct source positions.
                statements += [last_call, last_call, write(second)]
                writes_in_order.append(second)
                expected_observations += [(4, "inspect_lower", lower), (5, "inspect_lower", lower)]
                expected_write_steps.append(6)

            candidate = client.call("apply_change_set", apply_request(
                branch["workspace_id"], branch["revision"], kind, [
                    version(f"2-{kind}", "1"), PLAIN,
                    function("advance", signature, "{ " + " ".join(statements) + " }"),
                    *bind("advance"),
                ]))
            implementation = candidate["identities"]["advance"]
            verified = client.call("verify_workspace", scope(candidate))
            report = verified["report"]["report"]
            checks = [item for item in report["state_mutation_checks"]
                      if item["implementation_hash"] == implementation]
            if invalid_midpoint or opaque_reader:
                state_input = {"workspace_id": candidate["workspace_id"]}
                before_refusal = client.call("inspect_workspace", state_input)
                refused = client.call("commit_workspace", scope(candidate), succeeds=False)
                assert refused["code"] == "VerificationFailed", refused
                assert refused["verification"]["failures"] == verified["failures"], refused
                assert client.call("inspect_workspace", state_input) == before_refusal
                assert not (published_path.parent / f"2-{kind}").exists()

            if opaque_reader:
                assert report["status"] == "UNSUPPORTED" and not checks, verified
                assert any(failure["kind"] == "unsupported-state-contract"
                           and failure["evidence"]["implementation_hash"] == implementation
                           for failure in refused["verification"]["failures"]), refused
                continue

            assert report["status"] == ("REJECTED" if invalid_midpoint else "VERIFIED"), verified
            observations = [item for item in checks if item["check_boundary"] == "observation"]
            assert [item["step"] for item in observations] == [
                step for step, _, _ in expected_observations for _ in range(3)
            ], observations
            for step, callee, read_path in expected_observations:
                entries = [item for item in observations if item["step"] == step]
                assert all(item["reads"] == [read_path] and item["writes"] == []
                           and item["root_struct_impl_hash"] == ids["owner"]
                           and item["callee_impl_hash"] == ids[callee]
                           and item["required_contract_hash"] == ids["plain"]
                           for item in entries), entries
                if sibling:
                    assert all(item["parent_projection"] == [
                        {"name": "right", "struct_impl_hash": ids["audit"]},
                    ] for item in entries), entries
                else:
                    assert all(item["component_projection"] == projection for item in entries), entries
                assert {(tuple(item["component_path"]), item["struct_impl_hash"], item["contract_hash"])
                        for item in entries} == {
                    ((), ids["owner"], ids["owner_rules"]),
                    (("left", "base"), ids["leaf"], ids["leaf_rules"]),
                }, entries
            assert [item["step"] for item in checks if "step" in item] == sorted(
                item["step"] for item in checks if "step" in item
            ), checks
            writes = [item for item in checks if item["check_boundary"] == "write"]
            assert [(item["step"], item["writes"], item["status"]) for item in writes] == [
                (step, [path], "VERIFIED") for step, path in zip(expected_write_steps, writes_in_order)
            ], writes
            exits = [item for item in checks if item["check_boundary"] == "operation_exit"]
            assert len(exits) == 3 and {item["rule_kind"] for item in exits} == {"invariant", "transition"}, exits
            assert all(item["writes"] == writes_in_order and item["status"] == "VERIFIED" for item in exits), exits

            if not invalid_midpoint:
                assert all(item["status"] == "VERIFIED" for item in observations), observations
                committed = client.call("commit_workspace", scope(candidate))
                if kind in {"good", "disjoint", "sibling"}:
                    accepted[kind] = committed
                    saved = {(run["obligationHash"], run["status"])
                             for run, obligation in published_verification_runs(committed["package_path"])
                             if obligation["kind"] == "structure_contract_check"
                             and obligation["callerImplHash"] == implementation}
                    assert len(saved) == len(checks), saved
                    assert all(status == "VERIFIED" for _, status in saved), saved
            else:
                failure, = verified["failures"]
                evidence = failure["evidence"]
                assert failure["kind"] == "state-invariant-on-observation" and evidence in observations, failure
                assert evidence["step"] == 2 and evidence["component_path"] == [], evidence
                assert evidence["reads"] == [first_read], evidence
                assert evidence["contract_hash"] == ids["owner_rules"], evidence
                assert all(item["status"] == "VERIFIED" for item in observations if item != evidence), observations
                assert evidence["rule_hash"] == failure["contract"]["rules"][0]["rule_hash"], failure
                assert evidence["before"] == evidence["after"] == {"left.base.lower": 1, "left.base.upper": 0}, evidence
        assert {path.name: path.read_bytes() for path in published_path.iterdir() if path.is_file()} == published_bytes

    for label, committed in accepted.items():
        with server(executable, root / f"staged-projected-{label}-built") as builder:
            restored = builder.call("import_package", {"path": committed["package_path"]})
            assert restored["snapshot_id"] == committed["snapshot_id"], restored
            for optimize in (False, True):
                output = builder.call("build_package", {
                    "snapshot_id": restored["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })
                make, advance = (output["exports"][f"{package}.{name}"] for name in ("make", "advance"))
                probe = root / "staged-projected-observation.rs"
                binary_path = root / "staged-projected-observation"
                probe.write_text(f"""fn main() {{
    let mut owner = llmlang_native::{make}();
    assert_eq!((owner.left.base.lower, owner.left.base.upper), (0, 0));
    llmlang_native::{advance}(&mut owner);
    assert_eq!((owner.left.base.lower, owner.left.base.upper, owner.left.base.audit), (1, 1, 7));
    assert_eq!(owner.right.stamp, 29);
}}
""")
                subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", probe,
                                "--extern", f"llmlang_native={output['artifact']}", "-o", binary_path],
                               check=True, timeout=30)
                subprocess.run([binary_path], check=True, timeout=10)
