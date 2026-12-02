"""Check static invariants across exact composed structure revisions via MCP."""

import json
import os
from pathlib import Path
import subprocess

from associated_operations_target import EDITION, PLAIN, borrow, function, publish_as, version
from mcp_e2e import apply_request, local, scope, server
import run_timing


def invariant(name, path, comparison, mode="static"):
    return {
        "op": "put_state_contract", "id": name, "kind": "structure",
        "state_signature": {"compatibility": mode, "roles": [{"name": "self", "shape": {
            "fields": [{"path": path, "type": "I64"}],
        }}]},
        "rules": [{
            "kind": "invariant", "check_boundary": "operation_exit",
            "predicate": {
                "op": "binary", "operator": comparison,
                "left": {"op": "field", "role": "self", "path": path, "state": "current"},
                "right": {"op": "int", "value": 0},
            },
        }],
    }


def check_state_composition(client):
    for relation, comparison, mode, expected in (
        ("parent", "ge", "static", "VERIFIED"),
        ("parent", "lt", "static", "REJECTED"),
        ("embedded", "ge", "static", "VERIFIED"),
        ("embedded", "lt", "static", "REJECTED"),
        ("embedded", "lt", "runtime", None),
    ):
        package = f"composed_{relation}_{comparison}_{mode}"
        workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
        if relation == "parent":
            parents = [{"name": "part", "struct_impl_hash": local("base")}]
            fields = []
        else:
            parents = []
            fields = [{"name": "part", "type": {"struct_impl_hash": local("base")}}]
        authored = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], "compose-structure", [
                {"op": "set_version", "version": "1", "expected_version": None},
                invariant("base_rules", ["amount"], "ge"),
                invariant("outer_rules", ["part", "amount"], comparison, mode),
                {"op": "put_structure", "id": "base", "name": f"{package}.Base",
                 "copy_policy": "copyable", "parents": [], "fields": [{"name": "amount", "type": "I64"}],
                 "contract_hash": local("base_rules")},
                {"op": "put_structure", "id": "outer", "name": f"{package}.Outer",
                 "copy_policy": "copyable", "parents": parents, "fields": fields,
                 "contract_hash": local("outer_rules")},
            ],
        ))
        ids = authored["identities"]
        first = client.call("verify_workspace", scope(authored))
        second = client.call("verify_workspace", scope(authored))
        first_report = first["report"]["report"]
        report = second["report"]["report"]
        individual = {entry["contract_hash"]: entry for entry in report["state_compatibility_checks"]}
        assert individual[ids["base_rules"]]["status"] == "VERIFIED", report
        assert individual[ids["outer_rules"]]["status"] == (
            "VERIFIED" if mode == "static" else "DEFERRED"
        ), report
        checks = report["state_composition_checks"]
        assert checks == first_report["state_composition_checks"], report
        # The static component jobs are verified on the second request. Only
        # verified composition can contribute an additional cache hit.
        assert report["reused_state_checks"] == (2 if mode == "static" else 1) + (expected == "VERIFIED"), report
        if expected is None:
            assert not checks, checks
        else:
            check, = checks
            assert check["status"] == expected and check["struct_impl_hash"] == ids["outer"], check
            provenance = {
                (tuple(rule["component_path"]), rule["struct_impl_hash"], rule["contract_hash"])
                for rule in check.get("conflicts", check["rules"])
            }
            assert provenance == {
                ((), ids["outer"], ids["outer_rules"]),
                (("part",), ids["base"], ids["base_rules"]),
            }, check
            if expected == "VERIFIED":
                assert check["witness"]["part"]["amount"] >= 0, check

        with_export = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], authored["revision"], "add-export", [
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_function", "id": "zero", "signature": "() -> I64",
                 "canonical_body": "{ return 0; }", "provided_contract": local("plain")},
                {"op": "put_interface", "id": "public", "name": "zero", "public_contract": local("plain")},
                {"op": "bind", "interface": local("public"), "implementation": local("zero"),
                 "expected_implementation": None},
            ],
        ))
        if expected == "REJECTED":
            failure, = second["failures"]
            assert failure["kind"] == "incompatible-structure-invariants", failure
            assert failure["evidence"] == check, failure
            refused = client.call("commit_workspace", scope(with_export), succeeds=False)
            assert refused["code"] == "VerificationFailed", refused
            assert refused["verification"]["failures"] == [failure], refused
        else:
            assert second["report"]["ok"] and not second["failures"], second
            assert client.call("commit_workspace", scope(with_export))["snapshot_id"]


def check_composed_constructor(executable, root, python):
    with server(executable, root / "composed-constructor-author", python) as client:
        dependency = client.call("create_package", {"name": "constructor_part", "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(
            dependency["workspace_id"], 0, "part", [
                version("1"), PLAIN,
                invariant("part_rules", ["amount"], "ge"),
                {"op": "put_structure", "id": "part", "name": "constructor_part.Part",
                 "copy_policy": "copyable", "parents": [], "fields": [{"name": "amount", "type": "I64"}],
                 "contract_hash": local("part_rules")},
                {"op": "bind_structure", "name": "constructor_part.Part", "structure": local("part"),
                 "expected_structure": None},
                function("marker", "() -> I64", "{ return 0; }"), *publish_as("marker"),
            ],
        ))
        imported = client.call("commit_workspace", scope(edited))
        part = edited["identities"]["part"]
        part_rules = edited["identities"]["part_rules"]

        for variant, left, right, update, status, expected_path in (
            ("exact", "2i64", "0i64", None, "VERIFIED", None),
            ("component", "-1i64", "0i64", None, "REJECTED", ["left"]),
            ("enclosing", "2i64", "1i64", None, "REJECTED", []),
            ("computed", "1i64 + 1i64", "0i64", None, "UNSUPPORTED", None),
            ("updated", "0i64", "0i64", "self.left.amount = 1i64", "VERIFIED", None),
            ("update_component", "0i64", "0i64", "self.left.amount = -1i64", "REJECTED", ["left"]),
            ("update_enclosing", "0i64", "0i64", "self.right.amount = 1i64", "REJECTED", []),
            ("update_computed", "0i64", "0i64", "self.left.amount = 1i64 + 1i64", "UNSUPPORTED", None),
            ("update_transition", "0i64", "0i64", "self.left.amount = 1i64", "UNSUPPORTED", None),
        ):
            name = f"composed_constructor_{variant}"
            workspace = client.call("create_package", {"name": name, "language_version": EDITION})
            outer_rules = invariant("outer_rules", ["right", "amount"], "le")
            operations = []
            if update is not None:
                rule = outer_rules["rules"][0]
                rule["check_boundary"] = "write"
                shape = outer_rules["state_signature"]["roles"][0]["shape"]["fields"]
                shape.insert(0, {"path": ["left", "amount"], "type": "I64"})
                right_amount = rule["predicate"]["left"]
                left_amount = {**right_amount, "path": ["left", "amount"]}
                # A write of 1 to left is safe because the separate right component
                # establishes right.amount >= 0 at entry.
                rule["predicate"] = {"op": "binary", "operator": "and", "left": rule["predicate"], "right": {
                    "op": "binary", "operator": "le", "left": left_amount, "right": {
                        "op": "binary", "operator": "add", "left": right_amount,
                        "right": {"op": "int", "value": 1},
                    },
                }}
                if variant == "update_transition":
                    outer_rules["rules"].append({
                        "kind": "transition", "check_boundary": "operation_exit",
                        "predicate": {"op": "binary", "operator": "le",
                                      "left": {**left_amount, "state": "before"},
                                      "right": {**left_amount, "state": "after"}},
                    })
                receiver = json.dumps({"borrow": "exclusive", "type": f"Structure<{name}.Outer>"},
                                      separators=(",", ":"))
                operations = [function("update", f"(self: {receiver}) -> Unit", f"{{ {update}; }}"),
                              *publish_as("update")]
            authored = client.call("apply_change_set", apply_request(
                workspace["workspace_id"], 0, "construct", [
                    version("1"), PLAIN,
                    {"op": "pin_dependency", "name": "constructor_part", "version": imported["version"],
                     "expected_version": None},
                    outer_rules,
                    {"op": "put_structure", "id": "outer", "name": f"{name}.Outer", "copy_policy": "copyable",
                     "parents": [], "fields": [
                         {"name": field, "type": {"struct_impl_hash": part}} for field in ("left", "right")
                     ], "contract_hash": local("outer_rules")},
                    {"op": "bind_structure", "name": f"{name}.Outer", "structure": local("outer"),
                     "expected_structure": None},
                    function("make", f"() -> Structure<{name}.Outer>", f'''{{
                        record::{name}::Outer {{
                            left: record::constructor_part::Part {{ amount: {left} }},
                            right: record::constructor_part::Part {{ amount: {right} }},
                        }}
                    }}'''), *publish_as("make"), *operations,
                ],
            ))
            ids = authored["identities"]
            verified = client.call("verify_workspace", scope(authored))
            report = verified["report"]["report"]
            assert report["status"] == status, report
            if status == "VERIFIED":
                assert verified["report"]["ok"] and not verified["failures"], verified
                checks = report["state_construction_checks"]
                observed = {(tuple(row["component_path"]), row["struct_impl_hash"], row["contract_hash"])
                            for row in checks}
                assert observed == {((), ids["outer"], ids["outer_rules"]),
                                    (("left",), part, part_rules), (("right",), part, part_rules)}, checks
                assert len(checks) == 3 and all(row["status"] == "VERIFIED"
                                                and row["root_struct_impl_hash"] == ids["outer"]
                                                and row["implementation_hash"] == ids["make"]
                                                for row in checks), checks
                reused = client.call("verify_workspace", scope(authored))["report"]["report"]
                assert reused["state_construction_checks"] == checks and reused["reused_state_checks"] >= 3, reused
                mutation_checks = report["state_mutation_checks"]
                assert reused["state_mutation_checks"] == mutation_checks, reused
                if update is not None:
                    assert reused["reused_state_checks"] >= 6, reused
                    assert len(mutation_checks) == 3 and all(
                        row["status"] == "VERIFIED" and row["root_struct_impl_hash"] == ids["outer"]
                        and row["implementation_hash"] == ids["update"]
                        and row["writes"] == [["left", "amount"]] and row["reads"] == []
                        for row in mutation_checks), mutation_checks
                    assert {(tuple(row["component_path"]), row["struct_impl_hash"], row["contract_hash"])
                            for row in mutation_checks} == observed, mutation_checks
                    assert {(tuple(row["component_path"]), row["check_boundary"], row.get("step"))
                            for row in mutation_checks} == {
                        ((), "write", 1), (("left",), "operation_exit", None),
                        (("right",), "operation_exit", None),
                    }, mutation_checks
                snapshot = client.call("commit_workspace", scope(authored))
                if update is None:
                    published = snapshot
                else:
                    published_update = snapshot
                runs = [json.loads(path.read_text())
                        for path in (Path(snapshot["package_path"]) / "verification").glob("*.json")]
                receipts = [row for run in runs for row in run["outcomes"].values()
                            if "component_path" in row["context"]]
                assert {tuple(row["context"]["component_path"]) for row in receipts} == {(), ("left",), ("right",)}
                assert all(row["context"]["root_struct_impl_hash"] == ids["outer"] for row in receipts), receipts
                if update is not None:
                    mutation_receipts = [row for row in receipts if row["context"]["check_kind"] == "structure_mutation"]
                    assert {tuple(row["context"]["component_path"]) for row in mutation_receipts} == {
                        (), ("left",), ("right",),
                    }, mutation_receipts
                continue
            if status == "UNSUPPORTED":
                assert verified["failures"] and all(failure["kind"] == "unsupported-state-contract"
                           for failure in verified["failures"]), verified
            else:
                failure, = verified["failures"]
                assert failure["kind"] == ("state-invariant-on-construction" if update is None
                                           else "state-contract-on-mutation"), failure
                evidence = failure["evidence"]
                assert evidence["component_path"] == expected_path and evidence["root_struct_impl_hash"] == ids["outer"], evidence
                if expected_path:
                    assert evidence["struct_impl_hash"] == part and evidence["contract_hash"] == part_rules, evidence
                    if update is None:
                        assert evidence["state"] == {"amount": -1}, evidence
                    else:
                        assert evidence["writes"] == [["left", "amount"]], evidence
                        assert evidence["before"]["left.amount"] >= 0 and evidence["after"]["left.amount"] == -1, evidence
                else:
                    assert evidence["struct_impl_hash"] == ids["outer"], evidence
                    if update is None:
                        assert evidence["state"] == {"left.amount": 2, "right.amount": 1}, evidence
                    else:
                        assert evidence["writes"] == [["right", "amount"]], evidence
                        assert evidence["before"]["right.amount"] == 0 and evidence["after"]["right.amount"] == 1, evidence
            denied = client.call("commit_workspace", scope(authored), succeeds=False)
            assert denied["code"] == "VerificationFailed", denied
            assert denied["verification"]["failures"] == verified["failures"], denied

    with server(executable, root / "composed-constructor-import", python) as client:
        for snapshot in (imported, published, published_update):
            restored = client.call("import_package", {"path": snapshot["package_path"]})
            assert restored["snapshot_id"] == snapshot["snapshot_id"], restored
        source = root / "check-composed-constructor.rs"
        fixture = root / "check-composed-constructor"
        for optimize in (False, True):
            level = 3 if optimize else 0
            for snapshot, package, initial in ((published, "composed_constructor_exact", 2),
                                               (published_update, "composed_constructor_updated", 0)):
                with run_timing.step("scenario", f"composed {package} build O{level}"):
                    native = client.call("build_package", {
                        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                    })
                symbol = native["exports"][f"{package}.make"]
                updater = native["exports"].get(f"{package}.update")
                assert (updater is not None) == (initial == 0), native
                if updater:
                    action = f"llmlang_native::{updater}(&mut value); assert_eq!((value.left.amount, value.right.amount), (1, 0));"
                else:
                    action = ""
                binding = "mut value" if updater else "value"
                source.write_text(f"""fn main() {{
                    let {binding} = llmlang_native::{symbol}();
                    assert_eq!((value.left.amount, value.right.amount), ({initial}, 0));
                    {action}
                }}\n""")
                with run_timing.step("compiler", f"composed {package} probe rustc O{level}"):
                    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C",
                                    f"opt-level={level}", "--extern",
                                    f"llmlang_native={native['artifact']}", source, "-o", fixture],
                                   check=True, timeout=30)
                with run_timing.step("scenario", f"composed {package} execution O{level}"):
                    subprocess.run([fixture], check=True, timeout=10)


def check_composed_parent_observer(executable, root, python):
    for chained in (False, True):
        depth = 2 if chained else 1
        directory = root / f"parent-observer-depth-{depth}"
        directory.mkdir()
        with run_timing.step("scenario", f"parent observer depth {depth}"):
            _check_composed_parent_observer(executable, directory, python, chained)


def _check_composed_parent_observer(executable, root, python, chained):
    provider = "parent_observer_part"
    consumer = "parent_observer_owner"
    parent = f"{provider}.Part"
    owner = f"{consumer}.Owner"
    with server(executable, root / "parent-observer-author", python) as client:
        dependency = client.call("create_package", {"name": provider, "language_version": EDITION})
        edited = client.call("apply_change_set", apply_request(dependency["workspace_id"], 0, "part", [
            version("1"), PLAIN, invariant("part_rules", ["amount"], "ge"),
            {"op": "put_structure", "id": "part", "name": parent, "copy_policy": "copyable",
             "parents": [], "fields": [{"name": "amount", "type": "I64"}], "contract_hash": local("part_rules")},
            {"op": "bind_structure", "name": parent, "structure": local("part"), "expected_structure": None},
            function("read", f"(self: {borrow(f'Structure<{parent}>', 'shared')}) -> I64", "{ self.amount }"),
            *publish_as("read"),
        ]))
        with run_timing.step("scenario", "parent observer commit provider"):
            dependency = client.call("commit_workspace", scope(edited))
        part, part_rules, callee, required = (
            edited["identities"][key] for key in ("part", "part_rules", "read", "plain")
        )

        branch = f"{consumer}.Branch"
        projection_tail = ["base"] if chained else []
        read_path = ["left", *projection_tail, "amount"]
        receiver_path = ".".join(read_path[:-1])
        part_literal = f"record::{provider}::Part"

        def parent_literal(amount):
            base = f"{part_literal} {{ amount: {amount}i64 }}"
            if not chained:
                return base
            return (f"record::{consumer}::Branch {{ base: {base}, "
                    f"shadow: {part_literal} {{ amount: {amount + 2}i64 }} }}")

        branches = [
            invariant("branch_rules", ["base", "amount"], "ge"),
            {"op": "put_structure", "id": "branch", "name": branch, "copy_policy": "copyable",
             "parents": [{"name": "base", "struct_impl_hash": part}],
             "fields": [{"name": "shadow", "type": {"struct_impl_hash": part}}],
             "contract_hash": local("branch_rules")},
            {"op": "bind_structure", "name": branch, "structure": local("branch"), "expected_structure": None},
        ] if chained else []
        parent_pin = local("branch") if chained else part
        workspace = client.call("create_package", {"name": consumer, "language_version": EDITION})
        state = f"Structure<{owner}>"
        receiver = f"(self: {borrow(state, 'shared')}) -> I64"
        exact_call = f'call("{callee}", "{required}", '
        candidate = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "observe", [
            version("1"), PLAIN,
            {"op": "pin_dependency", "name": provider, "version": dependency["version"], "expected_version": None},
            *branches,
            invariant("owner_rules", ["right", *projection_tail, "amount"], "ge"),
            {"op": "put_structure", "id": "owner", "name": owner, "copy_policy": "copyable",
             "parents": [{"name": alias, "struct_impl_hash": parent_pin} for alias in ("left", "right")], "fields": [],
             "contract_hash": local("owner_rules")},
            {"op": "bind_structure", "name": owner, "structure": local("owner"), "expected_structure": None},
            function("make", f"() -> {state}", f"""{{ record::{consumer}::Owner {{
                left: {parent_literal(1)}, right: {parent_literal(2)},
            }} }}"""), *publish_as("make"),
            function("inspect", receiver, f"{{ {exact_call}&self.{receiver_path}) }}"),
            *publish_as("inspect"),
        ]))
        ids = candidate["identities"]
        with run_timing.step("scenario", "parent observer verify cold"):
            verified = client.call("verify_workspace", scope(candidate))
        report = verified["report"]["report"]
        assert verified["report"]["ok"] and not verified["failures"], verified
        checks = [row for row in report["state_mutation_checks"] if row["implementation_hash"] == ids["inspect"]]
        expected = {((), ids["owner"], ids["owner_rules"])}
        for side in ("left", "right"):
            expected.add(((side, *projection_tail), part, part_rules))
            if chained:
                expected.add(((side,), ids["branch"], ids["branch_rules"]))
                expected.add(((side, "shadow"), part, part_rules))
        projected = ([{"name": "left", "struct_impl_hash": ids["branch"]},
                      {"name": "base", "struct_impl_hash": part}] if chained
                     else [{"name": "left", "struct_impl_hash": part}])
        assert len(checks) == len(expected) and {
            (tuple(row["component_path"]), row["struct_impl_hash"], row["contract_hash"]) for row in checks
        } == expected, checks
        assert all(
            row["status"] == "VERIFIED" and row["check_boundary"] == "observation"
            and row["declared_boundary"] == "operation_exit" and row["step"] == 1
            and row["root_struct_impl_hash"] == ids["owner"] and row["callee_impl_hash"] == callee
            and row["required_contract_hash"] == required and row["reads"] == [read_path]
            and row["parent_projection"] == projected and row["writes"] == [] for row in checks
        ), checks
        with run_timing.step("scenario", "parent observer verify warm"):
            warm = client.call("verify_workspace", scope(candidate))["report"]["report"]
        assert warm["state_mutation_checks"] == report["state_mutation_checks"], warm
        total_state_checks = sum(len(warm[category]) for category in (
            "state_compatibility_checks", "state_construction_checks", "state_mutation_checks",
            "state_composition_checks",
        ))
        assert warm["reused_state_checks"] == total_state_checks > report["reused_state_checks"], warm
        with run_timing.step("scenario", "parent observer commit consumer"):
            published = client.call("commit_workspace", scope(candidate))
        runs = [json.loads(path.read_text())
                for path in (Path(published["package_path"]) / "verification").glob("*.json")]
        contexts = [row["context"] for run in runs for row in run["outcomes"].values()
                    if row["context"].get("callee_impl_hash") == callee and "component_path" in row["context"]]
        assert {(tuple(row["component_path"]), row["contract_hash"]) for row in contexts} == {
            (path, contract) for path, _, contract in expected
        }, contexts
        assert all(row["check_boundary"] == "observation" and row["required_contract_hash"] == required
                   and row["root_struct_impl_hash"] == ids["owner"] and row["reads"] == [read_path]
                   and row["parent_projection"] == projected for row in contexts), contexts

        if chained:
            unsupported_body = f"{{ {exact_call}&self.left.shadow) }}"
            unsupported_kind = "embedded field"
        else:
            unsupported_body = f"{{ let part = &self.left; {exact_call}part) }}"
            unsupported_kind = "local alias"
        workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
        unsupported = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], "unsupported-projection", [
                version("2", "1"), PLAIN,
                function("indirect", receiver, unsupported_body),
            ],
        ))
        with run_timing.step("scenario", f"parent observer reject {unsupported_kind}"):
            refused = client.call("commit_workspace", scope(unsupported), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        indirect = unsupported["identities"]["indirect"]
        report = refused["verification"]["report"]["report"]
        assert report["status"] == "UNSUPPORTED", report
        assert all(row["implementation_hash"] != indirect for row in report["state_mutation_checks"]), report
        assert any(
            row["kind"] == "unsupported-state-contract" and row["evidence"]["implementation_hash"] == indirect
            and row["evidence"]["struct_impl_hash"] == ids["owner"]
            for row in refused["verification"]["failures"]
        ), refused

    with server(executable, root / "parent-observer-import", python) as client:
        with run_timing.step("scenario", "parent observer fresh import"):
            for snapshot in (dependency, published):
                restored = client.call("import_package", {"path": snapshot["package_path"]})
                assert restored["snapshot_id"] == snapshot["snapshot_id"], restored
        source = root / "check-parent-observer.rs"
        fixture = root / "check-parent-observer"
        for optimize in (False, True):
            level = 3 if optimize else 0
            with run_timing.step("scenario", f"parent observer build O{level}"):
                native = client.call("build_package", {
                    "snapshot_id": published["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })
            create, inspect = (native["exports"][f"{consumer}.{name}"] for name in ("make", "inspect"))
            parent_suffix = ".base" if chained else ""
            other_reads = (
                "assert_eq!((value.left.shadow.amount, value.right.shadow.amount), (3, 4));"
                if chained else ""
            )
            source.write_text(f"""fn main() {{
                let value = llmlang_native::{create}();
                assert_eq!(llmlang_native::{inspect}(&value), 1);
                assert_eq!((value.left{parent_suffix}.amount, value.right{parent_suffix}.amount), (1, 2));
                {other_reads}
            }}
""")
            with run_timing.step("compiler", f"parent observer probe rustc O{level}"):
                subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
                                "--extern", f"llmlang_native={native['artifact']}", source, "-o", fixture],
                               check=True, timeout=30)
            with run_timing.step("scenario", f"parent observer execution O{level}"):
                subprocess.run([fixture], check=True, timeout=10)
