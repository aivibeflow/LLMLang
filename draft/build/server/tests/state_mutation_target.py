"""Verify exact structure transitions through MCP and execute the compiled providers."""

import json
import os
from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, read_object, scope, server


PACKAGE = "state_updates"
STRUCTURE = f"{PACKAGE}.Account"
OWNED = f"Structure<{STRUCTURE}>"
EXCLUSIVE = json.dumps({"borrow": "exclusive", "type": OWNED}, separators=(",", ":"))


def field(name, phase="current"):
    return {"op": "field", "role": "self", "state": phase, "path": [name]}


def binary(operator, left, right):
    return {"op": "binary", "operator": operator, "left": left, "right": right}


def function(name, signature, body, contract=local("plain")):
    return {"op": "put_function", "id": name, "signature": signature,
            "canonical_body": body, "provided_contract": contract}


def bind(name, public_name=None):
    return [
        {"op": "put_interface", "id": f"{name}_api", "name": public_name or name,
         "public_contract": local("plain")},
        {"op": "bind", "interface": local(f"{name}_api"),
         "implementation": local(name), "expected_implementation": None},
    ]


def check_state_mutations(executable, root):
    root = Path(root)
    # The author and builder blocks share the suite catalog: the builder
    # imports the packages the author committed into the same directory.
    with server(executable, root) as client:
        published, ids = author(client)
        check_rejections(client, published, ids)
        check_write_order(client)
        alias_published = check_alias_writes(client, published, ids)
        for snapshot in (published, alias_published):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"], imported
            for optimize in (False, True):
                artifact = client.call("build_package", {
                    "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                })
                run_provider(root, artifact)


def check_alias_writes(client, published, ids):
    signature = f"(self: {EXCLUSIVE}) -> Unit"

    def candidate(label, clear_body, keep_body=None):
        workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
        operations = [{"op": "set_version", "version": label, "expected_version": "1"}]
        for name, body in (("clear", clear_body), ("keep", keep_body)):
            if body is None:
                continue
            operations.extend((
                function(f"alias_{name}", signature, body, ids["plain"]),
                {"op": "bind", "interface": ids[f"{name}_api"],
                 "implementation": local(f"alias_{name}"), "expected_implementation": ids[name]},
            ))
        return client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], label, operations,
        ))

    accepted = candidate(
        "aliases",
        "{ let balance = &mut self.balance; *balance = 0i64; }",
        "{ let balance = &self.balance; self.balance = *balance; }",
    )
    initial = client.call("verify_workspace", scope(accepted))["report"]["report"]
    repeated = client.call("verify_workspace", scope(accepted))["report"]["report"]
    assert initial["status"] == repeated["status"] == "VERIFIED"
    assert repeated["reused_state_checks"] > initial["reused_state_checks"], repeated
    for name in ("clear", "keep"):
        checks = [row for row in repeated["state_mutation_checks"]
                  if row["implementation_hash"] == accepted["identities"][f"alias_{name}"]]
        assert len(checks) == 2, checks
        assert all(row["writes"] == [["balance"]] for row in checks), checks
        assert all(row["reads"] == ([["balance"]] if name == "keep" else []) for row in checks), checks
    committed = client.call("commit_workspace", scope(accepted))

    bad = candidate("negative-alias", "{ let balance = &mut self.balance; *balance = -1i64; }")
    refused = client.call("commit_workspace", scope(bad), succeeds=False)
    proof = refused["verification"]["report"]["report"]
    failure = next(row for row in proof["state_mutation_checks"] if row["status"] == "REJECTED")
    assert failure["implementation_hash"] == bad["identities"]["alias_clear"], failure
    assert failure["write"] == ["balance"] and failure["after"]["balance"] == -1, failure

    for label, body in (
        ("indirect-alias", "{ let first = &mut self.balance; let second = &mut *first; *second = 0i64; }"),
        ("overlapping-alias", """{
            let first = &mut self.balance;
            let second = &mut self.balance;
            *second = 0i64;
            *first = 0i64;
        }"""),
        ("shared-write", "{ let balance = &self.balance; *balance = 0i64; }"),
    ):
        unsupported = candidate(label, body)
        refused = client.call("commit_workspace", scope(unsupported), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        assert refused["verification"]["report"]["report"]["status"] == "UNSUPPORTED", refused
    return committed


def check_write_order(client):
    for boundary in ("write", "operation_exit"):
        package = f"state_order_{boundary}"
        record = f"{package}.Bounds"
        receiver = json.dumps({"borrow": "exclusive", "type": f"Structure<{record}>"},
                              separators=(",", ":"))
        signature = f"(self: {receiver}) -> Unit"
        fields = [{"name": name, "type": "I64"} for name in ("lower", "upper")]
        workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "write-order", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_state_contract", "id": "bounds", "kind": "structure",
             "state_signature": {"roles": [{"name": "self", "shape": {
                 "fields": [{"path": [item["name"]], "type": "I64"} for item in fields],
             }}]},
             "rules": [{"kind": "invariant", "check_boundary": boundary, "predicate": binary(
                 "and", binary("ge", field("lower"), {"op": "int", "value": 0}),
                 binary("and", binary("le", field("lower"), field("upper")),
                        binary("le", field("upper"), {"op": "int", "value": 1})),
             )}]},
            {"op": "put_structure", "id": "pair", "name": record, "parents": [], "fields": fields,
             "copy_policy": "forbidden",
             "contract_hash": local("bounds")},
            {"op": "bind_structure", "name": record, "structure": local("pair"),
             "expected_structure": None},
            function("lower_first", signature, "{ self.lower = 1i64; self.upper = self.lower; }"),
            function("upper_first", signature, "{ self.upper = 1i64; self.lower = self.upper; }"),
            function("repeat", signature, "{ self.upper = 1i64; self.upper = self.upper; }"),
            *bind("lower_first", f"{record}.lower_first"),
            *bind("upper_first", f"{record}.upper_first"),
            *bind("repeat", f"{record}.repeat"),
        ]))
        verification = client.call("verify_workspace", scope(edited))
        checks = verification["report"]["report"]["state_mutation_checks"]
        if boundary == "write":
            failure, = verification["failures"]
            rejected = failure["evidence"]
            assert rejected["implementation_hash"] == edited["identities"]["lower_first"], rejected
            assert rejected["step"] == 1 and rejected["write"] == ["lower"], rejected
            assert rejected["before"] == {"lower": 0, "upper": 0}, rejected
            assert rejected["after"] == {"lower": 1, "upper": 0}, rejected
            assert len(verification["run_ids"]) == 6, verification
            assert len(checks) == 6 and sum(row["status"] == "VERIFIED" for row in checks) == 5, checks
            refused = client.call("commit_workspace", scope(edited), succeeds=False)
            assert refused["code"] == "VerificationFailed", refused
        else:
            assert verification["report"]["ok"] and not verification["failures"], verification
            lower_first = next(row for row in checks if row["implementation_hash"] == edited["identities"]["lower_first"])
            assert lower_first["writes"] == [["lower"], ["upper"]], lower_first
            assert lower_first["reads"] == [["lower"]] and "step" not in lower_first, lower_first
            client.call("commit_workspace", scope(edited))


def author(client):
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": "2.5.8.1.1"})
    signature = f"(self: {EXCLUSIVE}) -> Unit"
    fields = [{"name": "balance", "type": "I64"}, {"name": "marked", "type": "Bool"}]
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "transition", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_state_contract", "id": "balance_rules", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {
             "fields": [{"path": [entry["name"]], "type": entry["type"]} for entry in fields],
         }}]},
         "rules": [
             {"kind": "invariant", "check_boundary": "write",
              "predicate": binary("ge", field("balance"), {"op": "int", "value": 0})},
             {"kind": "transition", "check_boundary": "operation_exit", "predicate": binary(
                 "and", binary("le", field("balance", "after"), field("balance", "before")),
                 binary("eq", field("marked", "after"), field("marked", "before")),
             )},
         ]},
        {"op": "put_structure", "id": "account", "name": STRUCTURE, "parents": [], "fields": fields,
         "copy_policy": "forbidden",
         "contract_hash": local("balance_rules")},
        {"op": "bind_structure", "name": STRUCTURE, "structure": local("account"),
         "expected_structure": None},
        function("make", f"() -> {OWNED}", f"{{ record::{PACKAGE}::Account {{ balance: 21i64, marked: true }} }}"),
        *bind("make"),
        function("clear", signature, "{ self.balance = 0i64; }"), *bind("clear", f"{STRUCTURE}.clear"),
        function("keep", signature, "{ self.balance = self.balance; }"), *bind("keep", f"{STRUCTURE}.keep"),
        function("restore", signature, """{
            let balance = self.balance;
            let mut saved = 17i64;
            saved = balance;
            self.balance = 0i64;
            let saved = saved;
            self.balance = saved;
            let marked = self.marked;
            self.marked = false;
            self.marked = marked;
        }"""), *bind("restore", f"{STRUCTURE}.restore"),
    ]))
    ids = edited["identities"]
    verification = client.call("verify_workspace", scope(edited))
    report = verification["report"]["report"]
    assert report["status"] == "VERIFIED", verification
    construction, = report["state_construction_checks"]
    assert construction["state"] == {"balance": 21, "marked": True}, construction
    mutations = report["state_mutation_checks"]
    assert len(mutations) == 9, report
    assert {row["implementation_hash"] for row in mutations} == {ids["clear"], ids["keep"], ids["restore"]}, mutations
    assert {(row["rule_kind"], row["check_boundary"]) for row in mutations} == {
        ("invariant", "write"), ("transition", "operation_exit"),
    }, mutations
    assert all(row["status"] == "VERIFIED" for row in mutations), mutations
    direct = [row for row in mutations if row["implementation_hash"] != ids["restore"]]
    assert all(row["write"] == ["balance"] for row in direct), direct
    assert all(row["reads"] == ([["balance"]] if row["implementation_hash"] == ids["keep"] else [])
               for row in direct), direct
    restore = [row for row in mutations if row["implementation_hash"] == ids["restore"]]
    exit_check, = [row for row in restore if row["check_boundary"] == "operation_exit"]
    assert exit_check["reads"] == [["balance"], ["marked"]], exit_check
    assert exit_check["writes"] == [["balance"], ["balance"], ["marked"], ["marked"]], exit_check
    write_checks = [row for row in restore if row["check_boundary"] == "write"]
    assert [row["step"] for row in write_checks] == [4, 6, 8, 9], write_checks
    assert all(row["reads"] == [] for row in write_checks), write_checks
    assert len(verification["run_ids"]) == 10, verification
    return client.call("commit_workspace", scope(edited)), ids


def check_rejections(client, published, ids):
    for label, body, parameters, rule_kind in (
        ("negative", "self.balance = -1i64;", "", "invariant"),
        ("increase", "self.balance = 1i64;", "", "transition"),
        ("integer-argument", "self.balance = next;", ", next: I64", "invariant"),
        ("negative-local", "let mut saved = self.balance; saved = -1i64; self.balance = saved;",
         "", "invariant"),
    ):
        workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
        operations = [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            function("replacement", f"(self: {EXCLUSIVE}{parameters}) -> Unit",
                     f"{{ {body} }}", ids["plain"]),
        ]
        if not parameters:
            operations.append({"op": "bind", "interface": ids["clear_api"],
                               "implementation": local("replacement"), "expected_implementation": ids["clear"]})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                            label, operations))
        refused = client.call("commit_workspace", scope(edited), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        verification = refused["verification"]
        assert verification["report"]["report"]["status"] == "REJECTED", verification
        evidence = next(failure["evidence"] for failure in verification["failures"]
                        if failure["evidence"]["rule_kind"] == rule_kind)
        assert evidence["implementation_hash"] == edited["identities"]["replacement"], evidence
        assert evidence["struct_impl_hash"] == ids["account"] and evidence["write"] == ["balance"], evidence
        assert evidence["before"]["balance"] >= 0, evidence
        assert evidence["before"]["marked"] == evidence["after"]["marked"], evidence
        if rule_kind == "transition":
            assert evidence["before"]["balance"] < evidence["after"]["balance"] == 1, evidence
        else:
            assert evidence["after"]["balance"] < 0, evidence
        if parameters:
            assert evidence["arguments"]["next"] == evidence["after"]["balance"], evidence
        else:
            assert evidence["arguments"] == {}, evidence
        if label == "negative-local":
            assert evidence["after"]["balance"] == -1 and evidence["step"] == 3, evidence
        prefix = f"llmlang://workspace/{edited['workspace_id']}/object"
        runs = [read_object(client, f"{prefix}/verification_runs/{run_id}")["row"]
                for run_id in verification["run_ids"]]
        assert any(run["status"] == "REJECTED" for run in runs), runs


def run_provider(root, artifact):
    exports = artifact["exports"]
    make = exports[f"{PACKAGE}.make"]
    clear = exports[f"{STRUCTURE}.clear"]
    keep = exports[f"{STRUCTURE}.keep"]
    restore = exports[f"{STRUCTURE}.restore"]
    source = root / "invoke-proven-transition.rs"
    executable = root / "invoke-proven-transition"
    source.write_text(f"""fn main() {{
        let mut account = llmlang_native::{make}();
        llmlang_native::{keep}(&mut account);
        assert_eq!(account.balance, 21);
        llmlang_native::{restore}(&mut account);
        assert_eq!(account.balance, 21);
        assert!(account.marked);
        llmlang_native::{clear}(&mut account);
        assert_eq!(account.balance, 0);
        assert!(account.marked);
    }}
""")
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", source,
                    "--extern", f"llmlang_native={artifact['artifact']}", "-o", executable],
                   check=True, timeout=30)
    subprocess.run([executable], check=True, timeout=10)
