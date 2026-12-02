"""Exercise llmlang-server through its MCP stdio protocol.

Run with the built server executable as the first argument. The server process
inherits the verifier and compiler tool paths from the test environment.
"""

import argparse
import hashlib
from contextlib import contextmanager
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import tempfile

CLIENT = Path(__file__).resolve().parents[1] / "mcp_client.py"
DRAFT = CLIENT.parents[2]
sys.path.insert(0, str(CLIENT.parent))
from mcp_client import RpcError, connect


class TestSession:
    def __init__(self, client):
        self.client = client
        self.request = client.request

    def call(self, name, arguments, *, succeeds=True):
        result = self.client.call_tool(name, arguments)
        assert result.get("isError", False) == (not succeeds), (name, result)
        if succeeds:
            assert "structuredContent" in result, result
            return result["structuredContent"]
        if "structuredContent" in result:
            return result["structuredContent"]
        return json.loads(result["content"][0]["text"])


@contextmanager
def server(executable, state_dir, python):
    with connect([executable, "--state-dir", state_dir, "--python", python]) as client:
        assert {"tools", "resources"} <= client.server["capabilities"].keys(), client.server
        assert client.request("ping") == {}
        yield TestSession(client)


def local(name):
    return {"local": name}


SIGNATURE = "() -> I64"


def implementation(name, body, contract):
    return {
        "op": "put_function",
        "id": name,
        "signature": SIGNATURE,
        "canonical_body": [["return", body]],
        "provided_contract": contract,
    }


def constant(value):
    return ["i64", value]


def contract(name, value):
    return {
        "op": "put_contract",
        "id": name,
        "rules": [{"kind": "ensures", "predicate": f"result == {value}"}],
    }


def call_expression(callee, required):
    return {
        "callee_impl_hash": callee,
        "required_contract_hash": required,
        "arguments": [],
    }


def first_operations(result=42, promised=42):
    c, helper, main, interface = map(local, ("contract", "add", "main", "public"))
    return [
        {"op": "set_version", "version": "1.0.0", "expected_version": None},
        contract("contract", promised),
        implementation("add", constant(result), c),
        implementation("main", call_expression(helper, c), c),
        {"op": "put_interface", "id": "public", "name": "main", "public_contract": c},
        {"op": "bind", "interface": interface, "implementation": main, "expected_implementation": None},
        {"op": "set_entry_point", "implementation": main, "expected_implementation": None},
    ]


def create(client, name):
    return client.call("create_package", {
        "name": name, "language_version": "0.1.0.0.0",
    })


def apply_request(workspace_id, expected_revision, key, operations):
    return {
        "workspace_id": workspace_id,
        "expected_revision": expected_revision,
        "idempotency_key": key,
        "operations": operations,
    }


def scope(workspace, revision=None):
    return {
        "workspace_id": workspace["workspace_id"],
        "expected_revision": workspace["revision"] if revision is None else revision,
    }


def second_operations(previous, content_hashes):
    c, helper, main = map(local, ("contract_v2", "add_v2", "main_v2"))
    return [
        {"op": "set_version", "version": "2.0.0", "expected_version": "1.0.0"},
        contract("contract_v2", 43),
        {
            **implementation("add_v2", constant(43), c),
            "previous": previous["add"], "expected_hash": content_hashes["add"],
        },
        {
            **implementation("main_v2", call_expression(helper, c), c),
            "previous": previous["main"], "expected_hash": content_hashes["main"],
        },
        {"op": "put_interface", "id": "public_v2", "name": "main", "public_contract": c},
        {
            "op": "bind", "interface": local("public_v2"), "implementation": main,
            "expected_implementation": previous["main"],
        },
        {
            "op": "set_entry_point", "implementation": main,
            "expected_implementation": previous["main"],
        },
    ]


def check_rejected_edits(client, workspace, accepted, request):
    stale = {**request, "idempotency_key": "stale-revision"}
    error = client.call("apply_change_set", stale, succeeds=False)
    assert error["code"] == "StaleRevision", error
    changed_retry = {**request, "operations": first_operations(result=41)}
    error = client.call("apply_change_set", changed_retry, succeeds=False)
    assert error["code"] == "Conflict", error
    cases = {
        "invalid-signature": [
            {**implementation("bad-signature", constant(42), accepted["identities"]["contract"]),
             "signature": "() -> i64"},
        ],
        "invalid-type": [implementation(
            "wrong-type", ["bool", True], accepted["identities"]["contract"],
        )],
        "missing-callee": [implementation(
            "wrong-callee", call_expression("f" * 64, accepted["identities"]["contract"]),
            accepted["identities"]["contract"],
        )],
        "missing-dependency": [{
            "op": "pin_dependency", "name": "unavailable", "snapshot_id": "e" * 64,
            "expected_snapshot_id": None,
        }],
        "stale-hash": [{
            "op": "remove_object", "table": "functions", "identity": accepted["identities"]["add"],
            "expected_hash": "f" * 64,
        }],
    }
    for label, operations in cases.items():
        args = apply_request(workspace["workspace_id"], accepted["revision"], label, operations)
        client.call("apply_change_set", args, succeeds=False)
        view = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert view["revision"] == accepted["revision"], (label, view)


def check_scalar_builtin_access(client):
    failure = {
        **implementation("failure", constant(0), local("contract")),
        "canonical_body": [["if", ["bool", True], [["fail", "DivisionByZero"]],
                            [["return", constant(0)]]]],
    }
    declared_error = {
        **contract("contract", 0),
        "rules": [{"kind": "error_declaration", "error_label": "DivisionByZero"}],
    }
    operations = [declared_error, failure]
    for package in ("builtin.extra", "stdlib", "builtin"):
        workspace = create(client, package)
        request = apply_request(workspace["workspace_id"], workspace["revision"],
                                "builtin-access", operations)
        allowed = package == "builtin"
        result = client.call("apply_change_set", request, succeeds=allowed)
        if allowed:
            assert "failure" in result["identities"], result
        else:
            assert result["code"] == "ValidationFailed", result
            assert result["message"] == (
                f"builtin__fail may only be used in package builtin (found in package {package})"
            ), result
            current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
            assert current["revision"] == workspace["revision"], current


def read_object(client, uri):
    result = client.request("resources/read", uri=uri)
    assert result["contents"][0]["uri"] == uri, result
    return json.loads(result["contents"][0]["text"])


def check_scalar_source(client):
    workspace = create(client, "source")
    workspace_id = workspace["workspace_id"]
    signature = "(value: I64) -> I64"
    body = "{\n    let shifted = value + 1;\n    if value == 0 { return 1; }\n    return shifted;\n}"
    function = {
        "op": "put_function", "id": "step", "signature": signature,
        "provided_contract": local("contract"), "canonical_body": body,
    }
    first = client.call("apply_change_set", apply_request(workspace_id, 0, "source", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "contract", "rules": [
            {"kind": "requires", "predicate": "0 <= value <= 10"},
            {"kind": "ensures", "predicate": "result == value + 1"},
        ]},
        function,
    ]))
    callee, required = (first["identities"][name] for name in ("step", "contract"))
    caller_body = f'{{ return call("{callee}", "{required}", value); }}'
    second = client.call("apply_change_set", apply_request(workspace_id, 1, "caller", [
        {**function, "id": "caller", "canonical_body": caller_body, "provided_contract": required},
        {"op": "put_interface", "id": "public", "name": "source.step", "public_contract": required},
        {"op": "bind", "interface": local("public"), "implementation": local("caller"),
         "expected_implementation": None},
    ]))
    caller = second["identities"]["caller"]
    base = f"llmlang://workspace/{workspace_id}/object/functions/"
    assert read_object(client, base + callee)["row"]["canonical_body"] == body
    saved = read_object(client, base + caller)
    assert saved["row"]["canonical_body"] == caller_body
    assert {"relation": "Callee", "uri": base + callee} in saved["outgoing"]
    verification = client.call("verify_workspace", scope(workspace, 2))
    assert verification["failures"] == []
    verified = verification["report"]
    assert verified["ok"], verified
    proof = verified["report"]
    assert {"caller_impl_hash": caller, "callee_impl_hash": callee,
            "required_contract_hash": required} in proof["calls"]
    ir = proof["contract_ir"][callee][required]
    assert ir["schema"] == "llmlang-contract-ir/scalar-v1" and ir["requires"][0]["op"] == "and"
    assert ir["ensures"][0]["args"][1]["args"][1] == {"op": "literal", "type": "Int", "value": "1"}

    unsupported = client.call("apply_change_set", apply_request(workspace_id, 2, "unsupported", [
        {**function, "provided_contract": required, "canonical_body": "{\n    loop {}\n}"},
    ]), succeeds=False)
    assert "line 2, column 5" in unsupported["message"], unsupported
    missing = client.call("apply_change_set", apply_request(workspace_id, 2, "missing", [
        {**function, "provided_contract": required,
         "canonical_body": f'{{ return call("{"0" * 64}", "{required}", value); }}'},
    ]), succeeds=False)
    assert missing["code"] == "ValidationFailed", missing
    unchanged = client.call("inspect_workspace", {"workspace_id": workspace_id})
    assert unchanged["revision"] == 2, unchanged

    changed = client.call("apply_change_set", apply_request(workspace_id, 2, "counterexample", [
        {**function, "provided_contract": required, "canonical_body": "{ return value + 2; }",
         "previous": callee, "expected_hash": read_object(client, base + callee)["content_hash"]},
    ]))
    assert caller in changed["affected_functions"], changed
    commit = client.call("commit_workspace", scope(workspace, 3), succeeds=False)
    assert commit["code"] == "VerificationFailed", commit
    verification = commit["verification"]
    assert verification["workspace_id"] == workspace_id and verification["revision"] == 3
    assert client.call("inspect_workspace", {"workspace_id": workspace_id})["state"] == "open"
    rejected = verification["report"]
    assert not rejected["ok"] and rejected["report"]["status"] == "REJECTED", rejected
    failure, = verification["failures"]
    assert failure["kind"] == "body-postcondition" and failure["contract_role"] == "provided"
    failed_function = failure["function"]
    assert failed_function["impl_hash"] == changed["identities"]["step"]
    assert failed_function["canonical_body"] == "{ return value + 2; }"
    assert failed_function["function_signature"]["function_signature_content"] == signature
    assert failed_function["function_signature"]["typed_signature"] == {
        "parameters": [{"name": "value", "type": "I64"}], "result": "I64",
    }
    assert "typed_signature" not in failure["contract"]
    assert failed_function["provided_contract"] == failure["contract"]
    assert failure["contract"]["contract_hash"] == required and failure["contract"]["ir"] == ir
    assert any(rule.get("predicate") == "result == value + 1" for rule in failure["contract"]["rules"])
    assert failure["evidence"]["status"] == "confirmed-source"

    related = client.call("apply_change_set", apply_request(workspace_id, 3, "related-contracts", [
        {"op": "put_contract", "id": "wider", "rules": [
            {"kind": "requires", "predicate": "value == -1"},
            {"kind": "ensures", "predicate": "result == value + 1"},
        ]},
        {**function, "id": "bad_caller", "canonical_body": caller_body,
         "provided_contract": local("wider")},
        {"op": "put_interface", "id": "bad_interface", "name": "source.wider",
         "public_contract": local("wider")},
        {"op": "bind", "interface": local("bad_interface"), "implementation": callee,
         "expected_implementation": None},
    ]))
    commit = client.call("commit_workspace", scope(workspace, 4), succeeds=False)
    assert commit["code"] == "VerificationFailed", commit
    verification = commit["verification"]
    by_kind = {item["kind"]: item for item in verification["failures"]}
    failed_call = by_kind["callee-precondition"]
    assert failed_call["function"]["impl_hash"] == related["identities"]["bad_caller"]
    assert failed_call["contract_role"] == "required" and failed_call["contract"]["contract_hash"] == required
    assert failed_call["callee"]["impl_hash"] == callee
    assert failed_call["evidence"]["invalid_call"]["arguments"] == {"value": -1}
    refinement = by_kind["provider-precondition"]
    assert refinement["function"]["impl_hash"] == callee
    assert refinement["contract"]["contract_hash"] == required
    assert refinement["comparison_contract"]["contract_hash"] == related["identities"]["wider"]


def check_contract_reuse(client):
    workspace = create(client, "contract_reuse")
    workspace_id = workspace["workspace_id"]
    spec = {"op": "put_contract", "id": "spec", "rules": [
        {"kind": "ensures", "predicate": "result >= 0"},
    ]}
    no_args = implementation("constant", constant(1), local("spec"))
    one_arg = {**no_args, "id": "with_arg", "signature": "(value: I64) -> I64"}
    with_arg = {**spec, "id": "needs_arg", "rules": [
        {"kind": "ensures", "predicate": "result >= value"},
    ]}
    applied = client.call("apply_change_set", apply_request(workspace_id, 0, "reuse", [
        {"op": "set_version", "version": "1", "expected_version": None},
        spec, no_args, one_arg, with_arg, {**spec, "id": "same_spec"},
        {"op": "put_interface", "id": "api", "name": "contract_reuse.get",
         "public_contract": local("spec")},
        {"op": "put_interface", "id": "api_with_arg", "name": "contract_reuse.needs_arg",
         "public_contract": local("needs_arg")},
        {"op": "bind", "interface": local("api"), "implementation": local("constant"),
         "expected_implementation": None},
        {"op": "bind", "interface": local("api"), "implementation": local("with_arg"),
         "arch": "aarch64", "os": "linux", "expected_implementation": None},
    ]))
    identities = applied["identities"]
    assert identities["spec"] == identities["same_spec"]
    exports = client.call("inspect_workspace", {"workspace_id": workspace_id})["exports"]
    assert {row["interface_hash"] for row in exports} == {identities["api"]}
    assert {row["impl_hash"] for row in exports} == {identities["constant"], identities["with_arg"]}
    verification = client.call("verify_workspace", scope(workspace, 1))
    assert verification["report"]["ok"], verification
    typed = verification["report"]["report"]["contract_ir"]
    assert typed[identities["constant"]][identities["spec"]]["parameters"] == []
    assert typed[identities["with_arg"]][identities["spec"]]["parameters"][0]["name"] == "value"
    rejected = client.call("apply_change_set", apply_request(workspace_id, 1, "missing_param", [
        {"op": "bind", "interface": identities["api_with_arg"],
         "implementation": identities["constant"], "expected_implementation": None},
    ]), succeeds=False)
    assert rejected["code"] == "ValidationFailed" and "value" in rejected["message"], rejected
    assert identities["constant"] in rejected["message"], rejected
    rejected = client.call("apply_change_set", apply_request(workspace_id, 1, "wrong_result_type", [
        {**no_args, "signature": "() -> Bool", "canonical_body": "{ return true; }",
         "provided_contract": identities["spec"]},
    ]), succeeds=False)
    assert rejected["code"] == "ValidationFailed", rejected
    assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == 1


def check_source_arithmetic(client):
    workspace = create(client, "arithmetic")
    ops = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name, body, rules in [
        ("truncate", "{ return -5 / 2; }", [{"kind": "ensures", "predicate": "result == -2"}]),
        ("zero", "{ return 1 / 0; }", [
            {"kind": "ensures", "predicate": False},
            {"kind": "error_declaration", "error_label": "DivisionByZero"},
        ]),
        ("overflow", "{ return -9223372036854775808 / -1; }", [
            {"kind": "ensures", "predicate": False},
            {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
        ]),
    ]:
        contract_id = f"{name}_contract"
        ops.extend([
            {"op": "put_contract", "id": contract_id, "rules": rules},
            {"op": "put_function", "id": name, "signature": SIGNATURE,
             "provided_contract": local(contract_id), "canonical_body": body},
        ])
    client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "arithmetic", ops))
    verified = client.call("verify_workspace", scope(workspace, 1))["report"]
    assert verified["ok"], verified


STRUCTURE_ACCOUNT_DECLARATION = {
    "name": "bank.Account",
    "fields": [{"name": "balance", "type": "I64"}],
    "parents": [],
    "field_access": "owner",
    "copy_policy": "structural",
}

STRUCTURE_STATE_SIGNATURE = {
    "roles": [{"name": "self", "shape": {"fields": [{"name": "balance", "type": "I64"}]}}],
    "compatibility": "static",
}


def structure_operations():
    """One atomic batch: state contract, declaration, name binding, and an
    ordinary scalar function, with no runtime instances (C02 acceptance)."""
    return [
        {"op": "set_version", "version": "1.0.0", "expected_version": None},
        {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
         "state_signature": STRUCTURE_STATE_SIGNATURE,
         "rules": [{"kind": "invariant", "predicate": "self.balance >= 0",
                    "check_boundary": "operation_exit"}]},
        {"op": "put_structure", "id": "account",
         "declaration": STRUCTURE_ACCOUNT_DECLARATION,
         "contract_hash": local("account_contract"),
         "representation_requirements": {}},
        {"op": "bind_structure", "name": "bank.Account", "structure": local("account"),
         "expected_structure": None},
        contract("fn_contract", 42),
        implementation("answer", constant(42), local("fn_contract")),
        {"op": "put_interface", "id": "public", "name": "bank.answer",
         "public_contract": local("fn_contract")},
        {"op": "bind", "interface": local("public"), "implementation": local("answer"),
         "expected_implementation": None},
    ]


def object_uri(scope, table, key):
    from urllib.parse import quote
    return f"{scope}/object/{table}/{quote(key, safe='-._~')}"


def check_structure_authoring(executable, root, python):
    # A dedicated state directory: the positive case commits the bank package
    # and other exercise checks assert that the author state stays uncommitted.
    state = root / "structure-state"
    with server(executable, state, python) as client:
        run_structure_authoring(client, executable, root, python)


def run_structure_authoring(client, executable, root, python):
    workspace = client.call("create_package", {"name": "bank", "language_version": "1.5.8.0.0"})
    workspace_id = workspace["workspace_id"]
    applied = client.call("apply_change_set",
                          apply_request(workspace_id, 0, "structures", structure_operations()))
    identities = applied["identities"]
    assert set(identities) == {"account", "account_contract", "answer", "fn_contract", "public"}, identities
    account = identities["account"]
    assert account.startswith("sha256:") and re.fullmatch(r"sha256:[0-9a-f]{64}", account), account
    state_contract = identities["account_contract"]
    assert applied["structures"] == {"bank.Account": account}, applied
    assert applied["affected_functions"] == [], applied

    # Canonical objects and dependency edges through MCP resources.
    uri = f"llmlang://workspace/{workspace_id}"
    structure = read_object(client, object_uri(uri, "structures", account))
    assert structure["row"]["canonical_declaration"] == {
        **STRUCTURE_ACCOUNT_DECLARATION, "contract_hash": state_contract,
    }, structure
    assert structure["row"]["contract_hash"] == state_contract, structure
    outgoing = {(link["relation"], link["uri"]) for link in structure["outgoing"]}
    assert any(relation == "OwningContract"
               and link == object_uri(uri, "contracts", state_contract)
               for relation, link in outgoing), structure
    assert any(relation == "StructureType" for relation, _ in outgoing), structure
    contract_view = read_object(client, object_uri(uri, "contracts", state_contract))
    assert contract_view["row"]["contract_kind"] == "structure", contract_view
    assert contract_view["row"]["state_signature"] == STRUCTURE_STATE_SIGNATURE, contract_view
    assert any(link["relation"] == "OwningContract"
               and link["uri"] == object_uri(uri, "structures", account)
               for link in contract_view["incoming"]), contract_view
    rule_views = [link["uri"] for link in contract_view["incoming"]
                  if "/contract_rules/" in link["uri"]]
    assert len(rule_views) == 1, contract_view
    rule = read_object(client, rule_views[0])
    assert rule["row"]["kind"] == "invariant" and rule["row"]["predicate"] == "self.balance >= 0", rule
    assert rule["row"]["check_boundary"] == "operation_exit", rule

    verified = client.call("verify_workspace", scope(workspace, applied["revision"]))
    assert verified["report"]["ok"] and verified["failures"] == [], verified
    committed = client.call("commit_workspace", scope(workspace, applied["revision"]))

    # Round-trip: import the dump into a fresh server and compare the exact
    # selection and identity.
    with server(executable, root / "structure-import", python) as fresh:
        loaded = fresh.call("import_package", {"path": committed["package_path"]})
        assert loaded["snapshot_id"] == committed["snapshot_id"]
        reopened = fresh.call("open_workspace", {"snapshot_id": loaded["snapshot_id"]})
        fresh_id = reopened["workspace_id"]
        assert reopened["revision"] == 0 and reopened["structures"] == {"bank.Account": account}, reopened
        imported = read_object(fresh, object_uri(f"llmlang://snapshot/{loaded['snapshot_id']}", "structures", account))
        assert imported["row"] == structure["row"], imported
        assert imported["content_hash"] == structure["content_hash"], imported
        fresh_uri = f"llmlang://workspace/{fresh_id}"

        # Each negative case fails its ChangeSet and leaves the prior
        # revision (and selection) intact.
        other = {
            "name": "bank.Other",
            "fields": [{"name": "balance", "type": "I64"}],
            "parents": [], "field_access": "owner", "copy_policy": "structural",
        }
        domain_signature = {
            "roles": [
                {"name": "left", "shape": {"fields": [{"name": "balance", "type": "I64"}]}},
                {"name": "right", "shape": {"fields": [{"name": "balance", "type": "I64"}]}},
            ],
            "compatibility": "static",
        }
        cases = {
            "mismatched-contract-kind": [
                {"op": "put_state_contract", "id": "attached", "kind": "domain",
                 "state_signature": domain_signature, "rules": []},
                {"op": "put_structure", "id": "wrong", "declaration": other,
                 "contract_hash": local("attached"), "representation_requirements": {}},
            ],
            "incompatible-state-signature": [
                {"op": "put_state_contract", "id": "attached", "kind": "structure",
                 "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                     {"name": "balance", "type": "Bool"}]}}], "compatibility": "static"},
                 "rules": []},
                {"op": "put_structure", "id": "wrong", "declaration": other,
                 "contract_hash": local("attached"), "representation_requirements": {}},
            ],
            "wrong-local-reference-kind": [
                {"op": "put_function", "id": "fn", "signature": "() -> I64",
                 "canonical_body": [["return", ["i64", 0]]],
                 "provided_contract": identities["fn_contract"]},
                {"op": "put_structure", "id": "wrong",
                 "declaration": {**other, "fields": [{"name": "x", "type": local("fn")}]},
                 "representation_requirements": {}},
            ],
            "unknown-state-field": [
                {"op": "put_state_contract", "id": "bad_rule", "kind": "structure",
                 "state_signature": STRUCTURE_STATE_SIGNATURE,
                 "rules": [{"kind": "invariant", "predicate": "self.balanc >= 0",
                            "check_boundary": "write"}]},
            ],
            "undeclared-boundary": [
                {"op": "put_state_contract", "id": "bad_rule", "kind": "structure",
                 "state_signature": STRUCTURE_STATE_SIGNATURE,
                 "rules": [{"kind": "invariant", "predicate": "self.balance >= 0",
                            "check_boundary": "return"}]},
            ],
            "invariant-uses-transition-view": [
                {"op": "put_state_contract", "id": "bad_rule", "kind": "structure",
                 "state_signature": STRUCTURE_STATE_SIGNATURE,
                 "rules": [{"kind": "invariant", "predicate": "before.self.balance >= 0",
                            "check_boundary": "write"}]},
            ],
            "unauthorized-selection": [
                {"op": "bind_structure", "name": "bank.Account", "structure": account,
                 "expected_structure": None},
            ],
            "stale-expected-binding": [
                {"op": "bind_structure", "name": "bank.Account", "structure": account,
                 "expected_structure": "sha256:" + "0" * 64},
            ],
        }
        for label, operations in cases.items():
            error = fresh.call("apply_change_set",
                               apply_request(fresh_id, 0, label, operations), succeeds=False)
            assert error["code"] in {"InvalidArguments", "MissingReference", "Conflict"}, (label, error)
            view = fresh.call("inspect_workspace", {"workspace_id": fresh_id})
            assert view["revision"] == 0 and view["structures"] == {"bank.Account": account}, (label, view)

        # The expected binding is required (nullable), not optional.
        error = fresh.call("apply_change_set", apply_request(fresh_id, 0, "missing-expected", [
            {"op": "bind_structure", "name": "bank.Account", "structure": account},
        ]), succeeds=False)
        assert "expected_structure" in error["message"], error

        # A staged declaration without bind_structure does not select a name.
        staged = fresh.call("apply_change_set", apply_request(fresh_id, 0, "no-bind", [
            {"op": "put_structure", "id": "temp",
             "declaration": {"name": "bank.Temp", "fields": [], "parents": [],
                             "field_access": "open", "copy_policy": "structural"},
             "representation_requirements": {}},
        ]))
        assert staged["identities"]["temp"].startswith("sha256:"), staged
        assert staged["structures"] == {"bank.Account": account}, staged

        # Unbinding preserves the exact historic pin and blocks new lookups
        # through the selection.
        unbound = fresh.call("apply_change_set", apply_request(fresh_id, staged["revision"], "unbind", [
            {"op": "unbind_structure", "name": "bank.Account", "expected_structure": account},
        ]))
        assert unbound["structures"] == {}, unbound
        assert unbound["revision"] == staged["revision"] + 1
        still = read_object(fresh, object_uri(fresh_uri, "structures", account))
        assert still["row"] == structure["row"] and still["content_hash"] == structure["content_hash"], still
        # The idempotency receipt replays without a second mutation.
        replay = fresh.call("apply_change_set", apply_request(fresh_id, staged["revision"], "unbind", [
            {"op": "unbind_structure", "name": "bank.Account", "expected_structure": account},
        ]))
        assert replay == unbound, replay
        refused = fresh.call("apply_change_set", apply_request(fresh_id, unbound["revision"], "lookup-after-unbind", [
            {"op": "put_structure", "id": "by_name",
             "declaration": {**other, "name": "bank.Line",
                             "fields": [{"name": "start", "type": "bank.Account"}]},
             "representation_requirements": {}},
        ]), succeeds=False)
        assert "not selected by the catalog" in refused["message"], refused
        rebound = fresh.call("apply_change_set", apply_request(fresh_id, unbound["revision"], "rebind", [
            {"op": "bind_structure", "name": "bank.Account", "structure": account,
             "expected_structure": None},
        ]))
        assert rebound["structures"] == {"bank.Account": account}, rebound
        error = fresh.call("apply_change_set", apply_request(fresh_id, rebound["revision"], "stale-unbind", [
            {"op": "unbind_structure", "name": "bank.Account",
             "expected_structure": "sha256:" + "1" * 64},
        ]), succeeds=False)
        assert error["code"] == "Conflict", error
        view = fresh.call("inspect_workspace", {"workspace_id": fresh_id})
        assert view["revision"] == rebound["revision"], view
        assert view["structures"] == {"bank.Account": account}, view


RECORD_DECLARATIONS = [
    {"op": "put_structure", "id": "seal",
     "declaration": {"name": "trace.Seal", "fields": [{"name": "id", "type": "I64"}],
                     "parents": [], "field_access": "open", "copy_policy": "forbidden"},
     "representation_requirements": {"representation": "c"}},
    {"op": "put_structure", "id": "pair",
     "declaration": {"name": "trace.Pair",
                     "fields": [{"name": "left", "type": "I64"}, {"name": "right", "type": "I64"}],
                     "parents": [], "field_access": "open", "copy_policy": "structural"},
     "representation_requirements": {"representation": "c"}},
    {"op": "put_structure", "id": "hold",
     "declaration": {"name": "trace.Hold",
                     "fields": [{"name": "first", "type": {"local": "seal"}},
                                {"name": "second", "type": {"local": "seal"}}],
                     "parents": [], "field_access": "open", "copy_policy": "structural"},
     "representation_requirements": {"representation": "c"}},
    {"op": "put_structure", "id": "vault",
     "declaration": {"name": "trace.Vault", "fields": [{"name": "secret", "type": "I64"}],
                     "parents": [], "field_access": "owner", "copy_policy": "structural"},
     "representation_requirements": {"representation": "c"}},
]

RECORD_BINDINGS = [
    {"op": "bind_structure", "name": "trace.Seal", "structure": local("seal"),
     "expected_structure": None},
    {"op": "bind_structure", "name": "trace.Pair", "structure": local("pair"),
     "expected_structure": None},
    {"op": "bind_structure", "name": "trace.Hold", "structure": local("hold"),
     "expected_structure": None},
    {"op": "bind_structure", "name": "trace.Vault", "structure": local("vault"),
     "expected_structure": None},
]


def record_function(op_id, signature, body):
    """A contract-free record function (interim C03 fixtures carry no rules)."""
    return [
        {"op": "put_contract", "id": f"{op_id}_contract", "rules": []},
        {"op": "put_function", "id": op_id, "signature": signature,
         "canonical_body": body, "provided_contract": local(f"{op_id}_contract")},
    ]


def check_structure_records(executable, root, python):
    """C03 acceptance negatives: authoring rejections leave the revision
    intact, and the exact hash pin grants no projection access."""
    with server(executable, root / "record-state", python) as client:
        workspace = client.call("create_package", {"name": "probe", "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        applied = client.call("apply_change_set", apply_request(wid, 0, "declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            *RECORD_DECLARATIONS,
            *RECORD_BINDINGS,
        ]))
        revision = applied["revision"]
        assert applied["structures"] == {"trace.Seal": applied["identities"]["seal"],
                                         "trace.Pair": applied["identities"]["pair"],
                                         "trace.Hold": applied["identities"]["hold"],
                                         "trace.Vault": applied["identities"]["vault"]}, applied
        vault = applied["identities"]["vault"]

        cases = {
            # Record literal validation: declaration-ordered, complete, no
            # duplicates, no unknown members.
            "duplicate-initializer": record_function("case", "(a: I64) -> trace.Pair",
                                                     r"{ trace::Pair { left: a, left: a, right: a } }"),
            "missing-initializer": record_function("case", "(a: I64) -> trace.Pair",
                                                   r"{ trace::Pair { left: a } }"),
            "out-of-order-initializer": record_function("case", "(a: I64) -> trace.Pair",
                                                        r"{ trace::Pair { right: a, left: a } }"),
            "unknown-initializer": record_function("case", "(a: I64) -> trace.Pair",
                                                   r"{ trace::Pair { left: a, right: a, third: a } }"),
            "unselected-record-name": record_function("case", "(a: I64) -> trace.Pair",
                                                      r"{ trace::Missing { } }"),
            # Initialization tracking: deferred declarations and exposures.
            "uninitialized-read": record_function("case", "() -> trace.Pair", """{
    let mut pair: trace.Pair;
    pair.right
}"""),
            "partially-initialized-exposure": record_function("case", "() -> trace.Pair", """{
    let mut pair: trace.Pair;
    pair.left = 1;
    pair
}"""),
            # Affine moves: a forbidden-Copy record moves once.
            "use-after-move": record_function("case", "() -> trace.Seal", """{
    let seal = trace::Seal { id: 1 };
    let moved = seal;
    seal
}"""),
            "use-after-aggregate-move": record_function("case", "() -> trace.Seal", """{
    let first = trace::Seal { id: 1 };
    let second = trace::Seal { id: 2 };
    let hold = trace::Hold { first: first, second: second };
    let copy = hold;
    hold.first
}"""),
            # Borrow modes: shared receivers permit reads, not writes; borrow
            # arguments take a place rooted at a local.
            "shared-receiver-mutation": record_function("case",
                                                        "(pair: &trace.Pair) -> I64", """{
    pair.left = 1;
    pair.left
}"""),
            "borrow-of-plain": record_function("case", "(value: I64) -> I64", r"{ value.left }"),
            "closure-capture": record_function("case", "() -> trace.Pair", """{
    let pair = trace::Pair { left: 1, right: 2 };
    let read = || pair.left;
    pair
}"""),
        }
        for label, operations in cases.items():
            error = client.call("apply_change_set", apply_request(wid, revision, label, operations),
                                succeeds=False)
            assert error["code"] in {"ValidationFailed", "InvalidArguments"}, (label, error)
            view = client.call("inspect_workspace", {"workspace_id": wid})
            assert view["revision"] == revision, (label, view)

        # Positive control: the declaring owner projects its restricted
        # representation, and the package commits.
        owner_batch = client.call("apply_change_set", apply_request(wid, revision, "owner-read", [
            *record_function("open_vault", "(v: trace.Vault) -> I64", r"{ v.secret }"),
            {"op": "put_interface", "id": "open_api", "name": "probe.open_vault",
             "public_contract": local("open_vault_contract")},
            {"op": "bind", "interface": local("open_api"),
             "implementation": local("open_vault"), "expected_implementation": None},
        ]))
        assert owner_batch["revision"] == revision + 1, owner_batch
        verified = client.call("verify_workspace", {"workspace_id": wid,
                                                    "expected_revision": owner_batch["revision"]})
        assert verified["report"]["ok"], verified
        committed = client.call("commit_workspace", {"workspace_id": wid,
                                                     "expected_revision": owner_batch["revision"]})

        # Package-restricted representation across packages: an external
        # package holds and moves the value under the ordinary ownership
        # rules, but an exact hash pin grants no projection or construction
        # access. The pin arrives through the dependency closure, which is
        # the same surface an imported dump presents.
        foreign_workspace = client.call("create_package",
                                        {"name": "external", "language_version": "1.5.8.0.0"})
        foreign_id = foreign_workspace["workspace_id"]
        pin = client.call("apply_change_set", apply_request(foreign_id, 0, "pin", [
            {"op": "pin_dependency", "name": "probe", "expected_snapshot_id": None,
             "snapshot_id": committed["snapshot_id"]},
        ]))
        foreign_revision = pin["revision"]
        carry = client.call("apply_change_set", apply_request(foreign_id, foreign_revision, "carry", [
            *record_function("carry",
                             '(v: {"struct_impl_hash":"%s"}) -> {"struct_impl_hash":"%s"}'
                             % (vault, vault), r"{ v }"),
        ]))
        assert carry["revision"] == foreign_revision + 1, carry
        foreign_revision = carry["revision"]
        for label, operations in {
            "external-projection": record_function(
                "peek",
                '(v: {"struct_impl_hash":"%s"}) -> I64' % vault,
                r"{ v.secret }",
            ),
            "external-construction": record_function(
                "mint",
                '() -> {"struct_impl_hash":"%s"}' % vault,
                r"{ trace::Vault { secret: 1 } }",
            ),
        }.items():
            error = client.call("apply_change_set",
                                apply_request(foreign_id, foreign_revision, label, operations),
                                succeeds=False)
            # The projection is refused by visibility; the construction is
            # refused because the external package's catalog cannot name the
            # restricted revision at all (fail-closed either way).
            assert ("requires the declaring package" in error["message"]
                    or "outside the LLMLang native source fragment" in error["message"]), (label, error)
            view = client.call("inspect_workspace", {"workspace_id": foreign_id})
            assert view["revision"] == foreign_revision, (label, view)


OPERATION_DECLARATIONS = [
    {"op": "put_structure", "id": "pair",
     "declaration": {"name": "probe.Pair",
                     "fields": [{"name": "left", "type": "I64"}, {"name": "right", "type": "I64"}],
                     "parents": [], "field_access": "open", "copy_policy": "structural"},
     "representation_requirements": {"representation": "c"}},
    {"op": "put_structure", "id": "seal",
     "declaration": {"name": "probe.Seal", "fields": [{"name": "id", "type": "I64"}],
                     "parents": [], "field_access": "open", "copy_policy": "forbidden"},
     "representation_requirements": {"representation": "c"}},
    {"op": "put_structure", "id": "mate",
     "declaration": {"name": "probe.Mate",
                     "fields": [{"name": "left", "type": "I64"}, {"name": "right", "type": "I64"}],
                     "parents": [], "field_access": "open", "copy_policy": "structural"},
     "representation_requirements": {"representation": "c"}},
]

OPERATION_BINDINGS = [
    {"op": "bind_structure", "name": "probe.Pair", "structure": local("pair"),
     "expected_structure": None},
    {"op": "bind_structure", "name": "probe.Seal", "structure": local("seal"),
     "expected_structure": None},
    {"op": "bind_structure", "name": "probe.Mate", "structure": local("mate"),
     "expected_structure": None},
]


def operation_function(op_id, structure_local, signature, body, package="probe"):
    """A contract-free associated operation bound under the qualified
    operation name `<package>.<local-structure-name>.<operation>`."""
    return [
        {"op": "put_contract", "id": f"{op_id}_contract", "rules": []},
        {"op": "put_function", "id": op_id, "signature": signature,
         "canonical_body": body, "provided_contract": local(f"{op_id}_contract")},
        {"op": "put_interface", "id": f"{op_id}_api",
         "name": f"{package}.{structure_local}.{op_id}",
         "public_contract": local(f"{op_id}_contract")},
        {"op": "bind", "interface": local(f"{op_id}_api"),
         "implementation": local(op_id), "expected_implementation": None},
    ]


def caller_function(op_id, signature, body, interface_name=None, package="probe"):
    """A plain caller with its own contract-free interface."""
    return [
        {"op": "put_contract", "id": f"{op_id}_contract", "rules": []},
        {"op": "put_function", "id": op_id, "signature": signature,
         "canonical_body": body, "provided_contract": local(f"{op_id}_contract")},
        {"op": "put_interface", "id": f"{op_id}_api",
         "name": interface_name or f"{package}.{op_id}",
         "public_contract": local(f"{op_id}_contract")},
        {"op": "bind", "interface": local(f"{op_id}_api"),
         "implementation": local(op_id), "expected_implementation": None},
    ]


def check_structure_operations(executable, root, python):
    """C04 acceptance: dot and qualified forms select one provider and
    contract, receiver modes follow the ownership rules, and every reject
    case (stale receiver revision, incompatible borrow, ambiguous operation,
    escaping bound receiver) fails its ChangeSet and leaves the revision
    intact."""
    with server(executable, root / "operation-state", python) as client:
        workspace = client.call("create_package", {"name": "probe", "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        applied = client.call("apply_change_set", apply_request(wid, 0, "declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            *OPERATION_DECLARATIONS,
            *OPERATION_BINDINGS,
        ]))
        revision = applied["revision"]

        accepted = client.call("apply_change_set", apply_request(wid, revision, "operations", [
            *operation_function("sum", "Pair", "(self: &probe.Pair) -> I64",
                                "{ self.left + self.right }"),
            *operation_function("bump", "Pair", "(self: &mut probe.Pair, amount: I64) -> I64",
                                "{ self.left = self.left + amount; self.left }"),
            *operation_function("consume", "Seal", "(self: probe.Seal) -> I64",
                                "{ self.id }"),
            *operation_function("read_id", "Seal", "(self: &probe.Seal) -> I64",
                                "{ self.id }"),
            *operation_function("make", "Pair", "(left: I64, right: I64) -> probe.Pair",
                                "{ probe::Pair { left: left, right: right } }"),
            # The dot form and the qualified form of one operation.
            *caller_function("via_dot", "(p: &probe.Pair) -> I64", r"{ p.sum() }"),
            *caller_function("via_qualified", "(p: &probe.Pair) -> I64",
                             r"{ probe::Pair::sum(p) }"),
            # Constructors stay ordinary factories without a receiver.
            *caller_function("make_pair", "(l: I64, r: I64) -> probe.Pair",
                             r"{ probe::Pair::make(l, r) }"),
            # A receiver-free read of a consuming operation result.
            *caller_function("read_consumed", "(s: probe.Seal) -> I64",
                             r"{ s.consume() }"),
        ]))
        revision = accepted["revision"]
        sum_impl = accepted["identities"]["sum"]

        # The two forms resolve the same provider and the same required
        # contract: both callers carry exactly one call obligation and the
        # Callee and RequiredContract links agree with the operation's.
        uri = f"llmlang://workspace/{wid}"
        edges = {}
        for caller in ("via_dot", "via_qualified"):
            view = read_object(client, object_uri(uri, "functions", accepted["identities"][caller]))
            callees = {link["uri"] for link in view["outgoing"] if link["relation"] == "Callee"}
            contracts = {link["uri"] for link in view["outgoing"]
                         if link["relation"] == "RequiredContract"}
            assert len(callees) == 1 and len(contracts) == 1, view
            edges[caller] = (callees.pop(), contracts.pop())
        assert edges["via_dot"][0].endswith(f"/functions/{sum_impl}"), edges
        assert edges["via_dot"] == edges["via_qualified"], edges

        # Each reject case fails its batch and leaves the revision intact.
        guard = {"struct_impl_hash": applied["identities"]["seal"]}
        cases = {
            "incompatible-borrow-shared": caller_function(
                "bad_shared", "(p: &probe.Pair) -> I64", r"{ p.bump(1) }"),
            "incompatible-borrow-owning": caller_function(
                "bad_move", "(s: &probe.Seal) -> I64", r"{ s.consume() }"),
            "incompatible-borrow-immutable": caller_function(
                "bad_immutable", '(guard: {"struct_impl_hash":"%s"}) -> I64' % guard["struct_impl_hash"],
                """{
    let p = probe::Pair::make(1, 2);
    let used = guard.consume();
    p.bump(1) + used
}"""),
            "ambiguous-operation": [
                *operation_function("ghost", "Mate", "(self: &probe.Mate) -> I64",
                                    "{ self.left + self.right }"),
                *caller_function("ghost_call", "(p: &probe.Pair) -> I64", r"{ p.ghost() }"),
            ],
            "missing-operation": caller_function(
                "lost", "(p: &probe.Pair) -> I64", r"{ p.nothere() }"),
            "factory-is-no-receiver": caller_function(
                "factory_dot", "(p: &probe.Pair) -> probe.Pair", r"{ p.make(1, 2) }"),
            "bound-value-temporary-escape": caller_function(
                "escape_temp", '(guard: {"struct_impl_hash":"%s"}) -> I64' % guard["struct_impl_hash"],
                """{
    let b = probe::Pair::make(1, 2).sum;
    let used = guard.consume();
    b() + used
}"""),
            "bound-value-receiver-moves": caller_function(
                "escape_move", "(s: probe.Seal) -> I64",
                """{
    let b = s.read_id;
    let moved = s;
    b()
}"""),
            "bound-value-needs-mut": caller_function(
                "needs_mut", '(guard: {"struct_impl_hash":"%s"}) -> I64' % guard["struct_impl_hash"],
                """{
    let p = probe::Pair::make(1, 2);
    let used = guard.consume();
    let b = p.bump;
    b(1) + used
}"""),
        }
        for label, operations in cases.items():
            error = client.call("apply_change_set", apply_request(wid, revision, label, operations),
                                succeeds=False)
            assert error["code"] in {"ValidationFailed", "InvalidArguments", "MissingReference"}, \
                (label, error)
            view = client.call("inspect_workspace", {"workspace_id": wid})
            assert view["revision"] == revision, (label, view)

        verified = client.call("verify_workspace", scope(workspace, revision))
        assert verified["report"]["ok"] and verified["failures"] == [], verified
        committed = client.call("commit_workspace", scope(workspace, revision))

        # A stale receiver revision, in a package whose bodies carry no
        # record literals (literal names resolve through the selected
        # catalog at every validation, so a rebind invalidates them by
        # design): the pinned callers keep their exact receiver revision,
        # and the rebind batch is rejected until they are re-authored.
        alias = client.call("create_package", {"name": "alias", "language_version": "1.5.8.0.0"})
        alias_id = alias["workspace_id"]
        # The selection applies in its own batch; authored names resolve
        # against the selected catalog of the batch that stages them.
        selected = client.call("apply_change_set", apply_request(alias_id, 0, "declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_structure", "id": "target",
             "declaration": {"name": "alias.Target",
                             "fields": [{"name": "left", "type": "I64"},
                                        {"name": "right", "type": "I64"}],
                             "parents": [], "field_access": "open",
                             "copy_policy": "structural"},
             "representation_requirements": {"representation": "c"}},
            {"op": "bind_structure", "name": "alias.Target", "structure": local("target"),
             "expected_structure": None},
        ]))
        target = selected["identities"]["target"]
        base = client.call("apply_change_set", apply_request(alias_id, selected["revision"], "callers", [
            *operation_function("total", "Target", "(self: &alias.Target) -> I64",
                                "{ self.left + self.right }", package="alias"),
            *caller_function("run", "(p: &alias.Target) -> I64", r"{ p.total() }",
                             package="alias"),
        ]))
        revision = base["revision"]
        verified = client.call("verify_workspace", {"workspace_id": alias_id,
                                                    "expected_revision": revision})
        assert verified["report"]["ok"], verified
        committed = client.call("commit_workspace", {"workspace_id": alias_id,
                                                     "expected_revision": revision})

        reopened = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        fresh_id = reopened["workspace_id"]
        # The selection applies first: the pinned callers still resolve, because
        # the operation's self parameter still accepts their exact revision.
        rebound = client.call("apply_change_set", apply_request(fresh_id, 0, "rebind", [
            {"op": "put_structure", "id": "target2",
             "declaration": {"name": "alias.Target",
                             "fields": [{"name": "left", "type": "I64"},
                                        {"name": "right", "type": "I64"},
                                        {"name": "tag", "type": "I64"}],
                             "parents": [], "field_access": "open",
                             "copy_policy": "structural"},
             "representation_requirements": {"representation": "c"}},
            {"op": "bind_structure", "name": "alias.Target", "structure": local("target2"),
             "expected_structure": target},
        ]))
        assert rebound["revision"] == 1, rebound
        # Re-binding the provider under the same operation name strands the
        # callers, whose receivers are pinned to the original revision.
        stale = client.call("apply_change_set", apply_request(fresh_id, rebound["revision"], "provider", [
            {"op": "put_contract", "id": "total2_contract", "rules": []},
            {"op": "put_function", "id": "total2", "signature": "(self: &alias.Target) -> I64",
             "canonical_body": "{ self.left + self.right + self.tag }",
             "provided_contract": local("total2_contract")},
            {"op": "put_interface", "id": "total2_api", "name": "alias.Target.total",
             "public_contract": local("total2_contract")},
            {"op": "bind", "interface": local("total2_api"), "implementation": local("total2"),
             "expected_implementation": base["identities"]["total"]},
        ]), succeeds=False)
        assert "does not accept this receiver" in stale["message"], stale
        view = client.call("inspect_workspace", {"workspace_id": fresh_id})
        assert view["revision"] == rebound["revision"], view
        assert view["structures"]["alias.Target"] == rebound["identities"]["target2"], view


def check_documentation(client):
    prefix = "llmlang://doc/"
    pages = {
        "bootstrap.md": "docs/bootstrap.md",
        "server.md": "docs/server.md",
        "lang.md": "docs/lang.md",
        "examples.md": "examples/README.md",
        "rfc.md": "RFC.md",
    }
    listed = client.request("resources/list")["resources"]
    assert prefix + "bootstrap.md" in client.client.server["instructions"]
    assert {item["uri"] for item in listed} == {prefix + path for path in (*pages, "index.md")}
    assert all(item["mimeType"] == "text/markdown" for item in listed)

    def read(path):
        uri = prefix + path
        content, = client.request("resources/read", uri=uri)["contents"]
        assert content["uri"] == uri and content["mimeType"] == "text/markdown", content
        return content["text"]

    bootstrap = read("bootstrap.md")
    assert prefix + "index.md" in bootstrap
    index = read("index.md")
    for path, source in pages.items():
        assert f"]({prefix}{path})" in index
        if path != "bootstrap.md":
            assert f"]({prefix}{path})" in bootstrap
        assert read(path) == (DRAFT / source).read_text(encoding="utf-8")

    for path in ("missing.md", "../AGENTS.md", "%2e%2e/AGENTS.md"):
        try:
            read(path)
        except RpcError as error:
            assert error.error["data"]["code"] == "MissingReference", error.error
        else:
            raise AssertionError(f"Unavailable document was returned: {path}")


def check_program_contracts(client, state):
    for name in ("builtin", "linux.syscalls", "stdlib"):
        imported = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
        if name == "builtin":
            check_primitive_boundaries(client, imported["snapshot_id"])
    workspaces = {}
    # The ported 0010 package (the structure edition) pins the structure-edition
    # builtin subset; import it before the examples that depend on it.
    client.call("import_package", {"path": str(DRAFT / "packages/builtin-classes")})
    for name, min_proofs in (
        ("0001-hello-world", 0), ("0002-echo", 0),
        ("0003-calculator", 4), ("0010-balance-transfer", 4),
    ):
        package = DRAFT / "examples" / name
        imported = client.call("import_package", {"path": str(package)})
        workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        workspaces[name] = workspace
        result = client.call("verify_workspace", scope(workspace))["report"]
        pending = result["report"]
        assert not result["ok"] and pending["status"] == "PROCESS_CASES_PENDING", pending
        assert pending["process_status"] == "NOT_RUN"
        assert pending["formal_status"] == ("PARTIALLY_VERIFIED" if min_proofs else "ASSUMPTIONS_RECORDED"), pending
        assert pending["primitive_boundaries"]
        assert all(row["status"] == "ASSUMED" for row in pending["primitive_boundaries"])
        # The rule-less record operations of the ported package add
        # trivially-verified rows on some solver versions and land under
        # no_behavioral_obligations on others; the model contour is the
        # stable floor.
        assert len(pending["checks"]) >= min_proofs, pending
        # Rule-less contracts (the ported package's record operations) carry
        # no refinement column; every refinement that exists stays verified.
        assert all(row["body"] == "verified"
                   and row.get("refinement") in (None, "verified")
                   for row in pending["checks"])
        task = (DRAFT.parent / "examples" / f"{name}.md").read_text()
        expected = set(re.findall(r"\*\*(R-[0-9]{4}-[0-9]{2})", task))
        covered = {requirement for row in pending["process_cases"]
                   for requirement in row["case"]["requirements"]}
        assert covered == expected, (name, covered, expected)
        scenarios = set(re.findall(r"\| (T-[0-9]{4}-[0-9]{2}) \|", task))
        case_ids = {row["case"]["id"] for row in pending["process_cases"]}
        assert scenarios <= {identifier[:9] for identifier in case_ids}, (name, case_ids, scenarios)
        report = client.call("verify_workspace", {**scope(workspace), "run_process_cases": True})["report"]
        assert report["ok"], report
        assert report["report"]["status"] == (
            "PARTIALLY_VERIFIED_AND_TESTED" if min_proofs else "TESTED_WITH_ASSUMPTIONS"
        ), report
        assert report["report"]["process_status"] == "PASSED"
        assert all(row["status"] == "PASSED" for row in report["report"]["process_cases"])

    workspace = workspaces["0001-hello-world"]
    main, = json.loads((DRAFT / "examples/0001-hello-world/functions.json").read_text())
    binding, = json.loads((DRAFT / "examples/0001-hello-world/bindings.json").read_text())
    changed = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "break-greeting", [
        {"op": "put_function", "id": "wrong", "signature": "() -> ExitStatus",
         "canonical_body": main["canonicalBody"].replace("Hello, world!", "Wrong greeting"),
         "provided_contract": main["providedContractHash"]},
        {"op": "bind", "interface": binding["interfaceHash"], "implementation": local("wrong"),
         "expected_implementation": main["implHash"]},
        {"op": "remove_object", "table": "functions", "identity": main["implHash"],
         "expected_hash": read_object(client, f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{main['implHash']}")["content_hash"]},
        {"op": "set_version", "version": "0.3.0", "expected_version": "0.2.0"},
    ]))
    request = {**scope(changed), "run_process_cases": True}
    rejected = client.call("commit_workspace", request, succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    assert any(failure["kind"] == "process-case"
               and failure["function"]["impl_hash"] == changed["identities"]["wrong"]
               and failure["evidence"]["case"]["id"] == "T-0001-01"
               for failure in rejected["verification"]["failures"]), rejected

    workspace = workspaces["0010-balance-transfer"]
    functions = json.loads((DRAFT / "examples/0010-balance-transfer/functions.json").read_text())
    core, = (row for row in functions if "return destination + amount;" in row["canonicalBody"])
    body = core["canonicalBody"].replace("return destination + amount;", "return destination;")
    changes = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "break-conservation", [{
        "op":"put_function", "id":"broken",
        "signature":"(source: U64, destination: U64, amount: U64, recipient: Bool) -> U64",
        "canonical_body": body, "provided_contract": core["providedContractHash"],
    }, {"op": "set_version", "version": "0.4.0", "expected_version": "0.3.0"}]))
    refused = client.call("commit_workspace", scope(changes), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    rejected = refused["verification"]
    assert rejected["report"]["report"]["status"] == "REJECTED", rejected
    assert any(item["function"]["impl_hash"] == changes["identities"]["broken"]
               and item["kind"] == "body-postcondition"
               and item["contract"]["contract_hash"] == core["providedContractHash"]
               for item in rejected["failures"]), rejected
    assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["state"] == "open"

    main = next(row for row in functions if "builtin::len(args)" in row["canonicalBody"])
    binding, = (row for row in json.loads((DRAFT / "examples/0010-balance-transfer/bindings.json").read_text())
                if row["implHash"] == main["implHash"])
    body = main["canonicalBody"].replace(
        "source_account.publish(source_after);",
        "source_account.publish(before_source);",
    )
    assert body != main["canonicalBody"]
    workspace_uri = f"llmlang://workspace/{workspace['workspace_id']}"
    broken = changes["identities"]["broken"]
    inconsistent = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], changes["revision"], "publish-unreconciled-state", [
            {"op": "remove_object", "table": "functions", "identity": broken,
             "expected_hash": read_object(client, f"{workspace_uri}/object/functions/{broken}")["content_hash"]},
            {"op": "put_function", "id": "inconsistent", "signature": "(args: LaunchArgs) -> ExitStatus",
             "canonical_body": body, "provided_contract": main["providedContractHash"]},
            {"op": "bind", "interface": binding["interfaceHash"], "implementation": local("inconsistent"),
             "expected_implementation": main["implHash"]},
            {"op": "set_entry_point", "implementation": local("inconsistent"),
             "expected_implementation": main["implHash"]},
            {"op": "remove_object", "table": "functions", "identity": main["implHash"],
             "expected_hash": read_object(client, f"{workspace_uri}/object/functions/{main['implHash']}")["content_hash"]},
        ],
    ))
    rejected = client.call("commit_workspace", {**scope(inconsistent), "run_process_cases": True}, succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    assert any(failure["kind"] == "process-case"
               and failure["function"]["impl_hash"] == inconsistent["identities"]["inconsistent"]
               for failure in rejected["verification"]["failures"]), rejected
    assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["state"] == "open"
    assert not (state / "packages" / "balance_transfer" / "0.3.0").exists()
    assert not (state / "packages" / "balance_transfer" / "0.4.0").exists()


def check_primitive_boundaries(client, snapshot):
    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    accepted = client.call("verify_workspace", scope(workspace))
    report = accepted["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED" and not report["checks"], report
    boundaries = report["primitive_boundaries"]
    registry = json.loads((DRAFT / "src/server/primitive_contracts.json").read_text())["contracts"]
    wrappers = json.loads((DRAFT / "packages/builtin/functions.json").read_text())
    assert {row["implementation_hash"]: row["primitive"] for row in boundaries} == {
        row["implHash"]: registry[row["implHash"]]["primitive"] for row in wrappers
    }
    for row in boundaries:
        assert row["status"] == "ASSUMED" and row["primitive_contract"]["outcomes"], row
        assert row["target"] == {"arch": "x86_64", "os": "linux"}, row
        assert re.fullmatch(r"sha256:[0-9a-f]{64}", row["primitive_contract_hash"]), row
    trap = next(row for row in boundaries if row["primitive"] == "builtin__trap")
    operations = [
        {"op": "set_version", "version": "0.3.1", "expected_version": "0.3.0"},
        contract("answer_contract", 42),
        implementation("answer", constant(42), local("answer_contract")),
        {"op": "put_function", "id": "modified_trap", "signature": "() -> Never",
         "canonical_body": "{\n    // This wrapper needs its own primitive contract.\n    builtin__trap()\n}",
         "provided_contract": trap["contract_hash"]},
    ]
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "mixed", operations))
    rejected = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    verification = rejected["verification"]
    report = verification["report"]["report"]
    assert report["status"] == "UNSUPPORTED" and len(report["checks"]) == 1, report
    proved, = report["checks"]
    assert proved["body"] == "verified", proved
    assert report["identities"][proved["function"]]["implementation_hash"] == edited["identities"]["answer"]
    failure, = verification["failures"]
    assert failure["kind"] == "primitive-conformance", failure
    assert failure["function"]["impl_hash"] == edited["identities"]["modified_trap"], failure
    assert failure["contract"]["contract_hash"] == trap["contract_hash"], failure
    assert failure["evidence"]["primitive"] == "builtin__trap", failure
    assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["state"] == "open"

    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    claim = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "native-proof", [
        {"op": "set_version", "version": "0.3.1", "expected_version": "0.3.0"},
        {"op": "put_contract", "id": "claim", "rules": [{"kind": "ensures", "predicate": True}]},
        {"op": "put_interface", "id": "trap_claim", "name": "builtin.trap_claim",
         "public_contract": local("claim")},
        {"op": "bind", "interface": local("trap_claim"), "implementation": trap["implementation_hash"],
         "expected_implementation": None},
    ]))
    refused = client.call("commit_workspace", scope(claim), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    blocked = refused["verification"]["report"]["report"]
    assert blocked["status"] == "UNSUPPORTED", blocked
    obligation, = blocked["unsupported"]
    assert obligation["kind"] == "public_refinement", obligation
    assert obligation["contract_hash"] == claim["identities"]["claim"], obligation
    assert obligation["primitive_implementation_hashes"] == [trap["implementation_hash"]], obligation
    assert trap in blocked["primitive_boundaries"]


def check_committed_library(client, executable, root, python):
    workspace = create(client, "verified")
    signature = "(value: I64) -> I64"
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "library", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "arithmetic", "rules": [
            {"kind": "ensures", "predicate": "result == value + 1"},
            {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
            {"kind": "error_guard", "error_label": "ArithmeticOverflow",
             "predicate": "value == 9223372036854775807"},
        ]},
        {"op":"put_function", "id":"next", "signature": signature,
         "canonical_body":"{ return value + 1; }", "provided_contract": local("arithmetic")},
        {"op":"put_interface", "id":"next_api", "name":"verified.next",
         "public_contract": local("arithmetic")},
        {"op":"bind", "interface": local("next_api"), "implementation":local("next"),
         "expected_implementation": None},
    ]))
    committed = client.call("commit_workspace", scope(workspace, applied["revision"]))
    package = Path(committed["package_path"])
    assert json.loads((package / "manifest.json").read_text())["profile"] == "llmlang.spg.tables.v11"
    assert all("profile" not in row and "typedSignature" not in row for row in json.loads((package / "contracts.json").read_text()))
    with server(executable, root / "reloaded", python) as fresh:
        loaded = fresh.call("import_package", {"path": str(package)})
        assert loaded["snapshot_id"] == committed["snapshot_id"]
        output = fresh.call("build_package", {
            "snapshot_id": loaded["snapshot_id"], "target": "linux-x86_64",
        })

    symbol = output["exports"]["verified.next"]
    source = root / "proof-harness.rs"
    source.write_text(
        f"fn main() {{\n"
        f"    assert_eq!(llmlang_native::{symbol}(41), Ok(42));\n"
        f"    assert_eq!(llmlang_native::{symbol}(i64::MAX),"
        " Err(llmlang_native::LlmlangError::ArithmeticOverflow));\n"
        "}\n",
        encoding="utf-8",
    )
    harness = root / "proof-harness"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--crate-name", "proof_harness",
                    "--edition=2021", "--extern", f"llmlang_native={output['artifact']}",
                    "-o", str(harness), str(source)], check=True, timeout=30)
    subprocess.run([harness], check=True, timeout=10)


def check_integer_narrowing(client, root, state, executable, python):
    workspace = create(client, "narrowing")
    wid = workspace["workspace_id"]

    def rules(id, *rules):
        return {"op": "put_contract", "id": id, "rules": list(rules)}

    def function(id, signature, body, spec):
        return {"op": "put_function", "id": id, "signature": signature,
                "canonical_body": body, "provided_contract": spec}

    def export(id, spec):
        return [
            {"op": "put_interface", "id": f"{id}_api", "name": f"narrowing.{id}",
             "public_contract": spec},
            {"op": "bind", "interface": local(f"{id}_api"), "implementation": local(id),
             "expected_implementation": None},
        ]

    def mode(level):
        return {"kind": "conversion_check", "predicate": {"binding": "b", "level": level}}

    lower, upper = -2**31, 2**31 - 1
    applied = client.call("apply_change_set", apply_request(wid, 0, "provider", [
        {"op": "set_version", "version": "1", "expected_version": None},
        rules("plain"), contract("provided", 42),
        rules("required", {"kind": "ensures", "predicate": "0 <= result <= 1000"}),
        rules("weak", {"kind": "ensures", "predicate": "result >= 0"}),
        function("provider", "() -> I64", "{ return 42; }", local("provided")),
    ]))
    ids = applied["identities"]
    legacy = client.call("apply_change_set", apply_request(wid, 1, "old-unsigned-name", [
        function("legacy", "() -> UI64", "{ return 0u64; }", ids["plain"]),
    ]), succeeds=False)
    assert "spelled U8, U16, U32, or U64" in legacy["message"], legacy
    legacy = client.call("apply_change_set", apply_request(wid, 1, "old-unsigned-suffix", [
        function("legacy", "() -> U64", "{ return 0ui64; }", ids["plain"]),
    ]), succeeds=False)
    assert "unsupported fixed-width integer suffix" in legacy["message"], legacy
    called = ids["provider"]
    expect = ids["required"]
    proof_source = '{\n    let a = call("%s", "%s");\n    let b: I32 = a;\n    return b;\n}'

    def narrowed(spec):
        return proof_source % (called, spec)

    signature = "(a: I64) -> I32"
    body_runtime = "{ let b: I32 = narrow_i32(a, runtime); return b; }"
    missing = client.call("apply_change_set", apply_request(wid, 1, "missing-mode", [
        function("invalid", signature, body_runtime, ids["plain"]),
    ]), succeeds=False)
    assert "conversion_check" in missing["message"], missing
    mismatched = client.call("apply_change_set", apply_request(wid, 1, "wrong-mode", [
        rules("wrong_mode", mode("disable")),
        function("invalid", signature, body_runtime, local("wrong_mode")),
    ]), succeeds=False)
    assert "must match provided conversion_check rules" in mismatched["message"], mismatched
    missing = client.call("apply_change_set", apply_request(wid, 1, "missing-error", [
        rules("runtime_invalid", mode("runtime")),
        function("invalid", signature, body_runtime, local("runtime_invalid")),
    ]), succeeds=False)
    assert "declare ArithmeticOverflow" in missing["message"], missing

    overflow = {"kind": "error_declaration", "error_label": "ArithmeticOverflow"}
    guard = {"kind": "error_guard", "error_label": "ArithmeticOverflow",
             "predicate": f"a < {lower} or a > {upper}"}
    valid = client.call("apply_change_set", apply_request(wid, 1, "conversions", [
        rules("runtime_rule", mode("runtime"), overflow, guard,
              {"kind": "ensures", "predicate": "result == a"}),
        rules("disable_rule", mode("disable")),
        function("safe", "() -> I32", narrowed(expect), ids["plain"]), *export("safe", ids["plain"]),
        function("guarded", signature, f"""{{ if a < {lower} {{ return 0i32; }}
            if a > {upper} {{ return 0i32; }} let b: I32 = a; return b; }}""", ids["plain"]),
        *export("guarded", ids["plain"]),
        function("runtime", signature, body_runtime, local("runtime_rule")),
        *export("runtime", local("runtime_rule")),
        function("disabled", signature, "{ let b: I32 = narrow_i32(a, disable); return b; }",
                 local("disable_rule")),
        *export("disabled", local("disable_rule")),
        function("signed_byte", "(a: I16) -> I8",
                 "{ if a < -128i16 { return 0i8; } if a > 127i16 { return 0i8; } let b: I8 = a; return b; }",
                 ids["plain"]),
        *export("signed_byte", ids["plain"]),
        rules("unsigned_check", mode("runtime"), overflow,
              {"kind": "error_guard", "error_label": "ArithmeticOverflow", "predicate": "a > 65535"},
              {"kind": "ensures", "predicate": "result == a"}),
        function("unsigned_short", "(a: U32) -> U16",
                 "{ let b: U16 = narrow_u16(a, runtime); return b; }", local("unsigned_check")),
        *export("unsigned_short", local("unsigned_check")),
        function("unsigned_byte", "(a: I8) -> U8",
                 "{ let b: U8 = narrow_u8(a, disable); return b; }", local("disable_rule")),
        *export("unsigned_byte", local("disable_rule")),
        function("widen", "(a: U8) -> U64", "{ let b: U64 = a; return b; }", ids["plain"]),
        *export("widen", ids["plain"]),
        function("unsigned_max", "() -> U64", "{ return 18446744073709551615u64; }", ids["plain"]),
        *export("unsigned_max", ids["plain"]),
    ]))
    certified = client.call("commit_workspace", scope(valid))
    output = client.call("build_package", {
        "snapshot_id": certified["snapshot_id"], "target": "linux-x86_64",
    })
    symbols = output["exports"]
    source = root / "narrowing-harness.rs"
    source.write_text(f"""
fn main() {{
    use llmlang_native::*;
    assert_eq!({symbols['narrowing.safe']}(), Ok(42));
    assert_eq!({symbols['narrowing.guarded']}(i32::MIN as i64), Ok(i32::MIN));
    assert_eq!({symbols['narrowing.guarded']}(i32::MAX as i64 + 1), Ok(0));
    assert_eq!({symbols['narrowing.runtime']}(i32::MAX as i64), Ok(i32::MAX));
    assert_eq!({symbols['narrowing.runtime']}(i32::MAX as i64 + 1), Err(LlmlangError::ArithmeticOverflow));
    assert_eq!({symbols['narrowing.runtime']}(i32::MIN as i64 - 1), Err(LlmlangError::ArithmeticOverflow));
    assert_eq!({symbols['narrowing.disabled']}(i32::MAX as i64 + 1), Ok(i32::MIN));
    assert_eq!({symbols['narrowing.disabled']}(i32::MIN as i64 - 1), Ok(i32::MAX));
    assert_eq!({symbols['narrowing.disabled']}(i64::MIN), Ok(0));
    assert_eq!({symbols['narrowing.signed_byte']}(-128), Ok(-128));
    assert_eq!({symbols['narrowing.signed_byte']}(128), Ok(0));
    assert_eq!({symbols['narrowing.unsigned_short']}(65535), Ok(65535));
    assert_eq!({symbols['narrowing.unsigned_short']}(65536), Err(LlmlangError::ArithmeticOverflow));
    assert_eq!({symbols['narrowing.unsigned_byte']}(-1), Ok(255));
    assert_eq!({symbols['narrowing.widen']}(255), Ok(255u64));
    assert_eq!({symbols['narrowing.unsigned_max']}(), Ok(u64::MAX));
}}
""")
    harness = root / "narrowing-harness"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--crate-name", "narrowing_harness",
                    "--edition=2021", "--extern", f"llmlang_native={output['artifact']}",
                    "-o", str(harness), str(source)], check=True, timeout=30)
    subprocess.run([harness], check=True, timeout=10)

    workspace = client.call("open_workspace", {"snapshot_id": certified["snapshot_id"]})
    changed = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "range-failure", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        function("weak_result", "() -> I32", narrowed(ids["weak"]), ids["plain"]),
        *export("weak_result", ids["plain"]),
        function("too_large", "() -> I32", "{ let b: I32 = 2147483648; return b; }", ids["plain"]),
        *export("too_large", ids["plain"]),
        function("negative_unsigned", "() -> U32", "{ let b: U32 = -1i8; return b; }", ids["plain"]),
        *export("negative_unsigned", ids["plain"]),
    ]))
    refused = client.call("commit_workspace", scope(changed), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    failures = {failure["function"]["impl_hash"]: failure
                for failure in refused["verification"]["failures"]
                if failure["kind"] == "narrowing-range"}
    weak = failures[changed["identities"]["weak_result"]]["evidence"]
    assert weak["line"] == 3 and weak["column"] == 18 and weak["value"] > upper, weak
    assert weak["status"] == "confirmed-contract", weak
    assert failures[changed["identities"]["too_large"]]["evidence"]["observed_value"] == upper + 1
    unsigned = failures[changed["identities"]["negative_unsigned"]]["evidence"]
    assert (unsigned["source_type"], unsigned["target"], unsigned["observed_value"]) == ("I8", "U32", -1), unsigned
    assert [row["required_contract_hash"] for row in weak["caller_requirements"]] == [ids["weak"]]

    # A structurally valid snapshot can be available without a successful commit proof.
    # Seed the exact snapshot in a separate catalog to exercise the compiler boundary.
    stored = json.loads((state / "state.json").read_bytes())
    program = stored["workspaces"][workspace["workspace_id"]]["program"]
    identity = hashlib.sha256(json.dumps(
        ["llmlang-server-snapshot/v1", program], ensure_ascii=False, separators=(",", ":"),
    ).encode()).hexdigest()
    unchecked = root / "unchecked-narrowing"
    unchecked.mkdir(mode=0o700)
    (unchecked / "state.json").write_text(json.dumps({
        "sequence": 0, "snapshots": {identity: program}, "workspaces": {},
    }))
    with server(executable, unchecked, python) as fresh:
        error = fresh.call("build_package", {
            "snapshot_id": identity, "target": "linux-x86_64",
        }, succeeds=False)
        assert error["code"] == "VerificationFailed", error
        assert error["verification"]["report"]["report"]["status"] == "REJECTED", error
    assert not list((unchecked / "artifacts").iterdir())


def check_floating_contracts(client, state):
    primitive_package = client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "pin_dependency", "name": "builtin", "snapshot_id": primitive_package["snapshot_id"],
                   "expected_snapshot_id": None}]

    def declare(name, signature, source, ensures, requires=None, public=None):
        rules = [{"kind": "ensures", "predicate": ensures}]
        if requires is not None:
            rules.append({"kind": "requires", "predicate": requires})
        operations.extend([
            {"op": "put_contract", "id": f"{name}_contract", "rules": rules},
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": source,
             "provided_contract": local(f"{name}_contract")},
            {"op": "put_interface", "id": f"{name}_api", "name": f"floating.{name}",
             "public_contract": public or local(f"{name}_contract")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ])

    math = DRAFT / "packages/libm"
    interfaces = {row["interfaceHash"]: row["name"]
                  for row in json.loads((math / "interfaces.json").read_text())}
    bindings = {interfaces[row["interfaceHash"]]: row["implHash"]
                for row in json.loads((math / "bindings.json").read_text())}
    bodies = {row["implHash"]: row["canonicalBody"]
              for row in json.loads((math / "functions.json").read_text())}
    for suffix, kind, width in [
        ("f64", "F64", 64), ("f32", "F32", 32), ("f16", "F16", 16),
        ("e4m3fn", "F8E4M3FN", 8), ("e5m2", "F8E5M2", 8),
    ]:
        label = f"abs_{suffix}"
        source = bodies[bindings[f"libm.{label}"]]
        mask = (1 << (width - 1)) - 1
        declare(label, f"(value: {kind}) -> {kind}", source,
                f"bits(result) == (bits(value) & {mask:#x})")
        label = f"copysign_{suffix}"
        source = bodies[bindings[f"libm.{label}"]]
        sign = 1 << (width - 1)
        declare(label, f"(magnitude: {kind}, sign: {kind}) -> {kind}", source,
                f"bits(result) == ((bits(magnitude) & {mask:#x}) | (bits(sign) & {sign:#x}))")
        declare(f"reinterpret_{suffix}", f"(word: U{width}) -> {kind}",
                f"{{ let value: {kind} = builtin::from_bits_{suffix}(word); value }}", "bits(result) == word")

    for suffix, kind, operator, bound in [
        ("f16", "F16", "<", 65520), ("e4m3fn", "F8E4M3FN", "<=", 464), ("e5m2", "F8E5M2", "<", 61440),
    ]:
        declare(f"finite_{suffix}", f"(x: F64) -> {kind}", f"{{ builtin::from_f64_{suffix}(x) }}",
                "is_finite(result)", f"is_finite(x) and abs(x) {operator} {bound}")
        declare(f"widen_{suffix}", f"(x: {kind}) -> F32", f"{{ builtin::to_f32_{suffix}(x) }}",
                "exact(x, result)", "is_finite(x)")

    declare("exact_e4m3fn", "(x: F64) -> F8E4M3FN", "{ builtin::from_f64_e4m3fn(x) }",
            "exact(x, result)", "x == 448 or x == -448 or x == 0")
    declare("guarded_e4m3fn", "(x: F64) -> F8E4M3FN",
            """{
                if builtin::is_finite_f64(x) && builtin::abs_f64(x) <= 464.0 {
                    builtin::from_f64_e4m3fn(x)
                } else {
                    builtin::from_bits_e4m3fn(0u8)
                }
            }""", "is_finite(result)")
    declare("guarded_f16", "(x: F64) -> F16",
            """{
                if !builtin::is_finite_f64(x) || builtin::abs_f64(x) >= 65520.0 {
                    return builtin::from_bits_f16(0u16);
                }
                builtin::from_f64_f16(x)
            }""", "is_finite(result)")
    declare("separate_rounding", "(a: F32, b: F32, c: F32) -> F32",
            "{ let product = a * b; product + c }", "bits(result) == 0",
            "bits(a) == 0x3f800001 and bits(b) == 0x3f7ffffe and bits(c) == 0xbf800000")
    for kind, two, one in [
        ("F16", 0x4000, 0x3c00), ("F8E4M3FN", 0x40, 0x38), ("F8E5M2", 0x40, 0x3c),
    ]:
        declare(f"arithmetic_{kind.lower()}", f"(a: {kind}, b: {kind}) -> {kind}",
                "{ (a + b) / b - (a * b) }", "bits(result) == bits(b)",
                f"bits(a) == {two:#x} and bits(b) == {one:#x}")
    declare("scalar_answer", "() -> I64", "{ return 42; }", "result == 42")

    workspace = client.call("create_package", {"name": "floating", "language_version": "1.5.7.0.0"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "float-proof", operations))
    preview = client.call("verify_workspace", scope(edited))["report"]
    assert preview["ok"] and preview["report"]["status"] == "PARTIALLY_VERIFIED", preview
    assert len(preview["report"]["floating_checks"]) == 56
    assert all(row["status"] == "VERIFIED" for row in preview["report"]["floating_checks"])
    assert len(preview["report"]["checks"]) == 1
    committed = client.call("commit_workspace", scope(edited))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    assert len(built["exports"]) == 29

    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    operations = [{"op": "set_version", "version": "2", "expected_version": "1"}]
    declare("lost_value", "(x: F64) -> F8E4M3FN", "{ builtin::from_f64_e4m3fn(x) }",
            "exact(x, result)", "x == 464")
    declare("overflow", "(x: F32) -> F16", "{ builtin::from_f32_f16(x) }",
            "is_finite(result)", "x == 65520")
    declare("overflow_e5m2", "(x: F64) -> F8E5M2", "{ builtin::from_f64_e5m2(x) }",
            "is_finite(result)", "x == 61440")
    declare("spurious_mask", "(value: F16) -> F16", "{ builtin::abs_f16(value) }",
            "bits(result) == bits(value)", "bits(value) == 0x8000")
    overflow_source = """{
    let product = x * x;
    if builtin::is_finite_f32(product) {
        product + x
    } else {
        1.0f32
    }
}"""
    declare("intermediate_overflow", "(x: F32) -> F32", overflow_source,
            "is_finite(result) and is_finite(x * x)", "bits(x) == 0x7f7fffff")
    operations.append({"op": "put_contract", "id": "wide_public", "rules": [
        {"kind": "requires", "predicate": "is_finite(x) and abs(x) <= 464"},
        {"kind": "ensures", "predicate": "is_finite(result)"},
    ]})
    declare("narrow_provider", "(x: F64) -> F8E4M3FN", "{ builtin::from_f64_e4m3fn(x) }",
            "is_finite(result)", "x == 464", public=local("wide_public"))
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "bad-float-proof", operations))
    refused = client.call("commit_workspace", scope(edited), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    failures = {failure["function"]["impl_hash"]: failure for failure in refused["verification"]["failures"]}
    for name, result_type, result_bits in [
        ("lost_value", "F8E4M3FN", "0x7e"), ("overflow", "F16", "0x7c00"),
        ("overflow_e5m2", "F8E5M2", "0x7c"),
        ("spurious_mask", "F16", "0x0000"),
    ]:
        failure = failures[edited["identities"][name]]
        assert failure["kind"] == "body-postcondition", failure
        assert failure["contract"]["contract_hash"] == edited["identities"][f"{name}_contract"], failure
        assert failure["evidence"]["counterexample"]["result"] == {"type": result_type, "bits": result_bits}
    narrowing, = failures[edited["identities"]["overflow"]]["evidence"]["intermediates"]
    assert narrowing["operation"] == "from_f32_f16" and narrowing["bits"] == "0x7c00", narrowing
    assert narrowing["classification"] == "infinite" and narrowing["implementation_hash"], narrowing
    refinement = failures[edited["identities"]["narrow_provider"]]
    assert refinement["kind"] == "provider-precondition", refinement
    assert refinement["contract"]["contract_hash"] == edited["identities"]["narrow_provider_contract"]
    assert refinement["comparison_contract"]["contract_hash"] == edited["identities"]["wide_public"]
    overflow = failures[edited["identities"]["intermediate_overflow"]]["evidence"]
    assert overflow["counterexample"]["result"] == {"type": "F32", "bits": "0x3f800000"}, overflow
    assert overflow["intermediates"] == [{
        "operation": "*", "line": 2, "column": overflow_source.splitlines()[1].index("*") + 1,
        "type": "F32", "bits": "0x7f800000", "classification": "infinite",
    }], overflow
    assert not (state / "packages/floating/2").exists()

    operations = []
    declare("bad_predicate", "(value: F16) -> F16", "{ value }", "bits(missing) == 0")
    rejected = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], edited["revision"], "invalid-float-predicate", operations,
    ), succeeds=False)
    assert rejected["code"] == "ValidationFailed", rejected

    workspace = client.call("create_package", {"name": "floating", "language_version": "1.5.7.0.0"})
    operations = [{"op": "set_version", "version": "3", "expected_version": None}]
    declare("unknown_math", "(x: F32) -> F32", "{ let mut value = x; value = x; value }",
            "is_finite(result)", "x == 4")
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "unsupported-float-body", operations))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert not report["ok"] and report["report"]["status"] == "UNSUPPORTED", report


def check_f80(client, root):
    version = "1.5.7.0.0"
    workspace = client.call("create_package", {"name": "extended", "language_version": version})
    workspace_id = workspace["workspace_id"]
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name in ("builtin", "libm"):
        dependency = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
        operations.append({"op": "pin_dependency", "name": name,
                           "snapshot_id": dependency["snapshot_id"], "expected_snapshot_id": None})

    def declare(name, signature, source, ensures=None):
        rules = [] if ensures is None else [{"kind": "ensures", "predicate": ensures}]
        operations.extend([
            {"op": "put_contract", "id": f"{name}_contract", "rules": rules},
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": source,
             "provided_contract": local(f"{name}_contract")},
            {"op": "put_interface", "id": f"{name}_api", "name": f"extended.{name}",
             "public_contract": local(f"{name}_contract")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ])

    for name, operator in [("add", "+"), ("sub", "-"), ("mul", "*"), ("div", "/")]:
        declare(name, "(a: F80, b: F80) -> F80", f"{{ a {operator} b }}")
    declare("negate", "(a: F80) -> F80", "{ -a }")
    declare("less", "(a: F80, b: F80) -> Bool", "{ a < b }", "result == (a < b)")
    declare("one", "() -> F80", "{ 1.0f80 }", "result == 1.0")
    declare("two", "() -> F80", "{ 2.0f80 }")
    ulp = "1.08420217248550443400745280086994171142578125e-19"
    half_ulp = "5.42101086242752217003726400434970855712890625e-20"
    tie = "1.0000000000000000000542101086242752217003726400434970855712890625"
    declare("ulp", "() -> F80", f"{{ (1.0f80 + {ulp}f80) - 1.0f80 }}", f"result == {ulp}")
    declare("half_ulp", "() -> F80", f"{{ {half_ulp}f80 }}")
    declare("tie", "() -> F80", f"{{ {tie}f80 }}", "result == 1.0")
    declare("large", "() -> F80", "{ 1.0e4932f80 }", "is_finite(result) and result > 1.0e308")
    declare("tiny", "() -> F80", "{ 1.0e-4950f80 }", "is_finite(result) and result > 0.0")
    declare("root", "() -> F80", "{ libm::sqrtl(9.0f80) }", "result == 3.0")
    declare("round", "() -> F80", "{ libm::round_ties_even_f80(2.5f80) }", "result == 2.0")
    declare("sign", "() -> F80", "{ libm::copysignl(2.0f80, -0.0f80) }", "result == -2.0")
    declare("f64_round_up", "(input: F80) -> F64",
            "{ builtin::to_f64_f80(1.00000000000000011113f80) }",
            "bits(result) == 0x3ff0000000000001")
    declare("f32_round_up", "(input: F80) -> F32",
            "{ builtin::to_f32_f80(1.0000000596046447754990452172485504434f80) }",
            "bits(result) == 0x3f800001")
    declare("f16_round_up", "(input: F80) -> F16",
            "{ builtin::to_f16_f80(1.0004882812500000001084202172485504434f80) }",
            "bits(result) == 0x3c01")
    declare("e4m3_limit", "(input: F80) -> F8E4M3FN",
            "{ builtin::to_e4m3fn_f80(464.0f80) }", "bits(result) == 0x7e")
    declare("e4m3_overflow", "(input: F80) -> F8E4M3FN",
            "{ builtin::to_e4m3fn_f80(464.0000000000000000277555756156289135f80) }",
            "bits(result) == 0x7f")
    declare("e5m2_underflow", "(input: F80) -> F8E5M2",
            "{ builtin::to_e5m2_f80(-1.0e-4950f80) }", "bits(result) == 0x80")
    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "f80", operations))
    committed = client.call("commit_workspace", scope(edited))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    harness = root / "f80.rs"
    imports = [f'use llmlang_native::{symbol} as {name.split(".")[1]};'
               for name, symbol in built["exports"].items()]
    harness.write_text("\n".join(imports) + """
fn main() {
    assert!(less(one(), two()));
    assert_eq!(add(one(), one()), two());
    assert_eq!(sub(two(), one()), one());
    assert_eq!(div(two(), two()), one());
    assert_eq!(mul(two(), div(one(), two())), one());
    assert!(ulp() > tiny() && tiny() > sub(one(), one()));
    assert!(large() > two());
    assert_eq!(tiny(), div(mul(two(), tiny()), two()));
    let zero = sub(one(), one());
    assert_eq!(zero, negate(zero));
    assert!(div(one(), negate(zero)) < zero);
    assert!(div(one(), zero) > large());
    let nan = div(zero, zero);
    assert_ne!(nan, nan);
    assert!(!less(nan, one()) && !less(one(), nan));

    let mut saved = 0u16;
    unsafe { core::arch::asm!("fnstcw [{ptr}]", ptr = in(reg) &mut saved) };
    let altered = (saved & !0x0f00) | 0x0a00;
    unsafe { core::arch::asm!("fldcw [{ptr}]", ptr = in(reg) &altered) };
    let rounded = add(one(), half_ulp());
    let mut observed = 0u16;
    unsafe { core::arch::asm!("fnstcw [{ptr}]", ptr = in(reg) &mut observed) };
    unsafe { core::arch::asm!("fldcw [{ptr}]", ptr = in(reg) &saved) };
    assert_eq!(observed, altered);
    assert_eq!(rounded, one());
    assert_eq!(tie(), one());
    assert_eq!(root(), add(one(), two()));
    assert_eq!(round(), two());
    assert_eq!(sign(), negate(two()));
    assert_eq!(f64_round_up(one()).to_bits(), 0x3ff0000000000001);
    assert_eq!(f32_round_up(one()).to_bits(), 0x3f800001);
    assert_eq!(f16_round_up(one()).to_bits(), 0x3c01);
    assert_eq!(e4m3_limit(one()).to_bits(), 0x7e);
    assert_eq!(e4m3_overflow(one()).to_bits(), 0x7f);
    assert_eq!(e5m2_underflow(one()).to_bits(), 0x80);
}
""", encoding="utf-8")
    artifact = root / "f80-harness"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                    f"llmlang_native={built['artifact']}", "-o", artifact, harness], check=True, timeout=30)
    subprocess.run([artifact], check=True, timeout=10)

    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    workspace_id = workspace["workspace_id"]
    operations = [{"op": "set_version", "version": "2", "expected_version": "1"}]
    declare("incorrect", "() -> F80", "{ 0.0f80 / 0.0f80 }", "is_finite(result)")
    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "f80-rejected", operations))
    rejected = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failure, = rejected["verification"]["failures"]
    assert failure["evidence"]["counterexample"]["result"] == {
        "type": "F80", "bits": "0x7fffc000000000000000",
    }, failure

    operations = []
    declare("overflow_literal", "() -> F80", "{ 1.0e4933f80 }")
    rejected = client.call("apply_change_set", apply_request(
        workspace_id, edited["revision"], "f80-overflow", operations,
    ), succeeds=False)
    assert "F80 literal overflows" in rejected["message"], rejected


def check_f80_integer(client, executable, root, state, python):
    workspace = client.call("create_package", {"name": "integral", "language_version": "1.5.7.0.0"})
    workspace_id = workspace["workspace_id"]
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name in ("builtin", "libm"):
        dependency = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
        operations.append({"op": "pin_dependency", "name": name,
                           "snapshot_id": dependency["snapshot_id"], "expected_snapshot_id": None})

    def declare(name, signature, expression, requires=None, ensures=None):
        rules = [
            {"kind": kind, "predicate": predicate}
            for kind, predicate in (("requires", requires), ("ensures", ensures)) if predicate is not None
        ]
        operations.extend([
            {"op": "put_contract", "id": f"{name}_contract", "rules": rules},
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": "{ " + expression + " }",
             "provided_contract": local(f"{name}_contract")},
            {"op": "put_interface", "id": f"{name}_api", "name": f"integral.{name}",
             "public_contract": local(f"{name}_contract")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ])

    declare("to_i32", "(value: F80) -> I32", "builtin::to_i32_f80(libm::trunc_f80(value))",
            requires="value >= -2147483648.0 and value < 2147483648.0")
    declare("negative", "() -> I32", "builtin::to_i32_f80(libm::truncl(-1.75f80))", ensures="result == -1")
    declare("low_edge", "() -> I8", "builtin::to_i8_f80(libm::trunc_f80(-128.75f80))", ensures="result == -128")
    declare("negative_unsigned", "() -> U32", "builtin::to_u32_f80(libm::trunc_f80(-0.75f80))",
            ensures="result == 0")
    declare("max_unsigned", "() -> U64",
            "builtin::to_u64_f80(libm::trunc_f80(builtin::from_u64_f80(18446744073709551615u64)))",
            ensures="result == 18446744073709551615")
    declare("min_signed", "() -> I64",
            "builtin::to_i64_f80(libm::trunc_f80(builtin::from_i64_f80(-9223372036854775808i64)))",
            ensures="result == -9223372036854775808")
    declare("runtime", "(value: F80) -> Option<I32>", "builtin::try_to_i32_f80(libm::trunc_f80(value))")
    declare("one", "() -> F80", "1.75f80")
    declare("overflow", "() -> F80", "2147483648.0f80")
    declare("nan", "() -> F80", "0.0f80 / 0.0f80")
    declare("infinite", "() -> F80", "1.0f80 / 0.0f80")
    applied = client.call("apply_change_set", apply_request(workspace_id, 0, "integral", operations))
    committed = client.call("commit_workspace", scope(applied))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    harness = root / "f80-integer.rs"
    imports = [f'use llmlang_native::{symbol} as {name.split(".")[1]};'
               for name, symbol in built["exports"].items()]
    harness.write_text("\n".join(imports) + """
fn main() {
    assert_eq!(to_i32(one()), 1);
    assert_eq!(negative(), -1);
    assert_eq!(low_edge(), i8::MIN);
    assert_eq!(negative_unsigned(), 0);
    assert_eq!(max_unsigned(), u64::MAX);
    assert_eq!(min_signed(), i64::MIN);
    assert_eq!(runtime(one()), Some(1));
    assert_eq!(runtime(overflow()), None);
    assert_eq!(runtime(nan()), None);
    assert_eq!(runtime(infinite()), None);
}
""")
    program = root / "f80-integer"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                    f"llmlang_native={built['artifact']}", "-o", program, harness], check=True, timeout=30)
    subprocess.run([program], check=True, timeout=10)

    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    workspace_id = workspace["workspace_id"]
    for name, expression in [
        ("missing_trunc", "builtin::to_i32_f80(value)"),
        ("uses_floor", "builtin::to_i32_f80(libm::floor_f80(value))"),
    ]:
        operations = []
        declare(name, "(value: F80) -> I32", expression)
        rejected = client.call("apply_change_set", apply_request(workspace_id, 0, name, operations), succeeds=False)
        assert "requires an explicit libm::trunc_f80" in rejected["message"], rejected

    operations = []
    declare("old_suffix", "() -> F80", "{ let value = 1ui64; 1.0f80 }")
    rejected = client.call("apply_change_set", apply_request(workspace_id, 0, "old-suffix", operations),
                           succeeds=False)
    assert "unsigned integer literals use u8, u16, u32, or u64 suffixes" in rejected["message"], rejected

    operations = []
    declare("old_interface", "() -> F80", "builtin::from_ui64_f80(1u64)")
    rejected = client.call("apply_change_set", apply_request(workspace_id, 0, "old-interface", operations),
                           succeeds=False)
    assert "has no interface: builtin::from_ui64_f80" in rejected["message"], rejected

    operations = [{"op": "set_version", "version": "2", "expected_version": "1"}]
    declare("out_of_range", "() -> I8", "builtin::to_i8_f80(libm::trunc_f80(128.0f80))")
    applied = client.call("apply_change_set", apply_request(workspace_id, 0, "out-of-range", operations))
    rejected = client.call("commit_workspace", scope(applied), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failure, = rejected["verification"]["failures"]
    assert failure["kind"] == "callee-precondition", failure
    assert failure["evidence"]["predicate"] == "fits_i8(value)", failure

    stored = json.loads((state / "state.json").read_bytes())
    unproved = stored["workspaces"][workspace_id]["program"]
    identity = hashlib.sha256(json.dumps(
        ["llmlang-server-snapshot/v1", unproved], ensure_ascii=False, separators=(",", ":"),
    ).encode()).hexdigest()
    stored["snapshots"][identity] = unproved
    stored["workspaces"] = {}
    unchecked = root / "unchecked-f80-integer"
    unchecked.mkdir(mode=0o700)
    (unchecked / "state.json").write_text(json.dumps(stored))
    with server(executable, unchecked, python) as fresh:
        error = fresh.call("build_package", {"snapshot_id": identity, "target": "linux-x86_64"}, succeeds=False)
        assert error["code"] == "VerificationFailed", error
    assert not list((unchecked / "artifacts").iterdir())


def check_floating_calls(client):
    primitives = client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    dependency = client.call("import_package", {"path": str(DRAFT / "packages/libm")})
    workspace = client.call("create_package", {"name": "floatcalls", "language_version": "1.5.7.0.0"})
    workspace_id = workspace["workspace_id"]
    first = client.call("apply_change_set", apply_request(workspace_id, 0, "sqrt-provider", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "libm", "snapshot_id": dependency["snapshot_id"],
         "expected_snapshot_id": None},
        {"op": "pin_dependency", "name": "builtin", "snapshot_id": primitives["snapshot_id"],
         "expected_snapshot_id": None},
        {"op": "put_contract", "id": "root_contract", "rules": [
            {"kind": "requires", "predicate": "input == 4"},
            {"kind": "ensures", "predicate": "exact(result, sqrt(input)) and result == 2"},
        ]},
        {"op": "put_function", "id": "root", "signature": "(input: F32) -> F32",
         "canonical_body": "{ libm::sqrt_f32(input) }", "provided_contract": local("root_contract")},
    ]))
    callee, required = (first["identities"][name] for name in ("root", "root_contract"))
    for key, source, message in [
        ("method-bypass", "{ input.sqrt() }", "unsupported LLMLang method"),
        ("raw-method-bypass", "{ input.r#sqrt() }", "unsupported LLMLang method"),
        ("function-value-bypass", "{ let operation = f32::sqrt; input }", "qualified value path"),
        ("undeclared-method", "{ input.recip() }", "unsupported LLMLang method"),
        ("wrong-method-arity", "{ input.to_bits(0) }", "unsupported LLMLang method"),
        ("old-constructor", "{ F32::from_bits(0u32) }", "has no interface"),
        ("wrong-builtin-arity", "{ builtin::abs_f32(input, 0) }", "wrong builtin argument count"),
        ("host-function", "{ std::convert::identity(input) }", "has no interface"),
        ("host-macro", "{ vec![input][0] }", "macros are unsupported"),
        ("host-type", "{ let other: std::primitive::f32 = input; other }", "type is outside"),
        ("host-record", "{ let range = std::ops::Range { start: 0, end: 1 }; input }",
         "record is outside"),
        ("host-function-value", "{ (|value| value)(input) }", "require a direct source name"),
        ("primitive-bypass", "{ builtin__sqrt_f32(input) }", "builtin__sqrt_f32"),
    ]:
        denied = client.call("apply_change_set", apply_request(workspace_id, 1, key, [
            {"op": "put_function", "id": "bypass", "signature": "(input: F32) -> F32",
             "canonical_body": source, "provided_contract": required},
        ]), succeeds=False)
        assert message in denied["message"], denied

    def export(name, signature, body, rules):
        return [
            {"op": "put_contract", "id": f"{name}_contract", "rules": rules},
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": local(f"{name}_contract")},
            {"op": "put_interface", "id": f"{name}_api", "name": f"floatcalls.{name}",
             "public_contract": local(f"{name}_contract")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ]

    guarded = f'{{ if x == 4.0 {{ call("{callee}", "{required}", x) }} else {{ 2.0f32 }} }}'
    applied = client.call("apply_change_set", apply_request(workspace_id, 1, "verified-calls", [
        *export("guarded", "(x: F32) -> F32", guarded,
                [{"kind": "ensures", "predicate": "result == 2"}]),
        *export("library_root", "(x: F64) -> F64", "{ libm::sqrt_f64(x) }", [
            {"kind": "requires", "predicate": "x == 16"},
            {"kind": "ensures", "predicate": "result == 4"},
        ]),
        *export("half_root", "(x: F16) -> F16", "{ libm::sqrt_f16(x) }", [
            {"kind": "requires", "predicate": "bits(x) == 0x4000"},
            {"kind": "ensures", "predicate": "bits(result) == 0x3da8"},
        ]),
        *export("fp8_root", "(x: F8E4M3FN) -> F8E4M3FN", "{ libm::sqrt_e4m3fn(x) }", [
            {"kind": "requires", "predicate": "is_finite(x) and (bits(x) & 0x80) == 0"},
            {"kind": "ensures", "predicate": "is_finite(result) and bits(result) == bits(sqrt(x))"},
        ]),
        *export("e5m2_root", "(x: F8E5M2) -> F8E5M2", "{ libm::sqrt_e5m2(x) }", [
            {"kind": "requires", "predicate": "bits(x) == 0x44"},
            {"kind": "ensures", "predicate": "bits(result) == 0x40"},
        ]),
    ]))
    verified = client.call("verify_workspace", scope(applied))
    assert verified["report"]["ok"] and verified["failures"] == [], verified
    report = verified["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED", report
    assumptions = {row["primitive_contract_hash"]: row for row in report["primitive_boundaries"]}
    assert {row["primitive"] for row in assumptions.values()} == {
        f"builtin__sqrt_{suffix}" for suffix in ("f64", "f32", "f16", "e4m3fn", "e5m2")
    }, assumptions
    assert all(row["status"] == "ASSUMED" and row["primitive_contract"]["outcomes"] == [
        {"kind": "floating_square_root", "parameter": "value"}
    ] for row in assumptions.values()), assumptions
    checks = report["floating_checks"]
    proof = next(row for row in checks if row["kind"] == "body_conformance"
                 and row["implementation_hash"] == applied["identities"]["half_root"])
    assumption, = proof["primitive_assumptions"]
    assert assumptions[assumption]["primitive"] == "builtin__sqrt_f16", proof
    assert any(row["kind"] == "callee_precondition" and row["callee_impl_hash"] == callee
               and row["status"] == "VERIFIED" for row in checks), checks
    committed = client.call("commit_workspace", scope(applied))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    assert len(built["exports"]) == 5, built

    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    bad_source = f'{{\n    call("{callee}", "{required}", x)\n}}'
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "invalid-call", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        *export("unguarded", "(x: F32) -> F32", bad_source, []),
        *export("negative_root", "(x: F64) -> F64", "{ libm::sqrt_f64(x) }", [
            {"kind": "requires", "predicate": "x == -4"},
            {"kind": "ensures", "predicate": "is_finite(result)"},
        ]),
    ]))
    failure = client.call("commit_workspace", scope(applied), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    errors = failure["verification"]["failures"]
    failure = next(row for row in errors if row["kind"] == "callee-precondition")
    assert failure["function"]["impl_hash"] == applied["identities"]["unguarded"], failure
    assert failure["callee"]["impl_hash"] == callee, failure
    assert failure["contract"]["contract_hash"] == required, failure
    evidence = failure["evidence"]
    assert (evidence["call"]["line"], evidence["call"]["column"]) == (2, 5), evidence
    assert evidence["call"]["arguments"]["input"]["bits"] != "0x40800000", evidence
    failure = next(row for row in errors if row["function"]["impl_hash"] == applied["identities"]["negative_root"])
    trace, = failure["evidence"]["intermediates"]
    assert trace["operation"] == "sqrt" and trace["classification"] == "nan", trace
    builtin = next(row for row in assumptions.values() if row["primitive"] == "builtin__sqrt_f64")
    assert trace["implementation_hash"] == builtin["implementation_hash"], trace

    workspace = client.call("open_workspace", {"snapshot_id": primitives["snapshot_id"]})
    changed = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "modified-sqrt", [
        {"op": "set_version", "version": "0.3.1", "expected_version": "0.3.0"},
        {"op": "put_function", "id": "modified", "signature": "(value: F64) -> F64",
         "canonical_body": "{ builtin__sqrt_f64(-value) }", "provided_contract": builtin["contract_hash"]},
    ]))
    rejected = client.call("commit_workspace", scope(changed), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failure, = rejected["verification"]["failures"]
    assert failure["kind"] == "primitive-conformance", failure
    assert failure["function"]["impl_hash"] == changed["identities"]["modified"], failure


def check_function_targets(client):
    version = "1.5.7.0.0"
    workspace = client.call("create_package", {"name": "targets", "language_version": version})
    wid = workspace["workspace_id"]
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "plain", "rules": []}]
    for label, arch, os in [
        ("host", "x86_64", ""), ("foreign", "aarch64", ""),
        ("i686", "i686", ""), ("portable", "", ""),
    ]:
        operations.extend([
            {"op": "put_function", "id": label, "signature": "() -> I64", "arch": arch, "os": os,
             "canonical_body": "{ return 1; }", "provided_contract": local("plain")},
            {"op": "put_interface", "id": f"api_{label}", "name": f"targets.{label}",
             "public_contract": local("plain")},
        ])
    for label, arch in [("host", "x86_64"), ("foreign", "aarch64"), ("portable", "")]:
        operations.append({"op": "bind", "interface": local(f"api_{label}"), "implementation": local(label),
                           "arch": arch, "os": "linux", "expected_implementation": None})
    operations.append({"op": "bind", "interface": local("api_host"), "implementation": local("host"),
                       "arch": "x86_64", "expected_implementation": None})
    applied = client.call("apply_change_set", apply_request(wid, 0, "targeted-functions", operations))
    ids = applied["identities"]
    assert len({ids[label] for label in ("host", "foreign", "i686", "portable")}) == 4
    for label, arch, os in [
        ("host", "", "linux"), ("host", "", ""),
        ("foreign", "x86_64", ""), ("foreign", "", "ios"), ("i686", "", "ios"),
    ]:
        rejected = client.call("apply_change_set", apply_request(wid, 1, f"conflict-{label}-{arch}-{os}", [
            {"op": "bind", "interface": ids[f"api_{label}"], "implementation": ids[label],
             "arch": arch, "os": os, "expected_implementation": None},
        ]), succeeds=False)
        assert "must preserve function" in rejected["message"], rejected

    direct = '{ return call("%s", "%s"); }' % (ids["foreign"], ids["plain"])
    rejected = client.call("apply_change_set", apply_request(wid, 1, "scoped-direct-call", [
        {"op": "put_function", "id": "direct", "signature": "() -> I64",
         "canonical_body": direct, "provided_contract": ids["plain"]},
    ]), succeeds=False)
    assert "platform-dependent calls require a binding" in rejected["message"], rejected

    committed = client.call("commit_workspace", scope(applied))
    dump = Path(committed["package_path"]) / "functions.json"
    rows = {row["implHash"]: row for row in json.loads(dump.read_text())}
    assert (rows[ids["host"]]["arch"], rows[ids["host"]]["os"]) == ("x86_64", "")
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    assert set(built["exports"]) == {"targets.host", "targets.portable"}, built

    workspace = client.call("create_package", {"name": "foreignmain", "language_version": version})
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "foreign-main", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus", "arch": "aarch64", "os": "linux",
         "canonical_body": "{ 0 }", "provided_contract": local("plain")},
        {"op": "put_interface", "id": "main_api", "name": "foreignmain.main", "public_contract": local("plain")},
        {"op": "bind", "interface": local("main_api"), "implementation": local("main"),
         "arch": "aarch64", "os": "linux", "expected_implementation": None},
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ]))
    committed = client.call("commit_workspace", scope(applied))
    rejected = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"},
                           succeeds=False)
    assert rejected["code"] == "MissingImplementation", rejected


def state_signature(compatibility="static"):
    return {
        "roles": [{"name": "self", "shape": {"fields": [{"name": "balance", "type": "I64"}]}}],
        "compatibility": compatibility,
    }


def state_rule(kind, predicate, boundary):
    return {"kind": kind, "predicate": predicate, "check_boundary": boundary}


def bound_reader(op_id, struct_name, field="balance"):
    """A read-only bound operation: no writes, so no state obligations
    derive; the package still selects an export for publication."""
    return [
        {"op": "put_contract", "id": f"{op_id}_contract", "rules": []},
        {"op": "put_function", "id": op_id, "signature": f"(t: &{struct_name}) -> I64",
         "canonical_body": "{ t." + field + " }",
         "provided_contract": local(f"{op_id}_contract")},
        {"op": "put_interface", "id": f"{op_id}_api", "name": op_id.replace("_", "."),
         "public_contract": local(f"{op_id}_contract")},
        {"op": "bind", "interface": local(f"{op_id}_api"),
         "implementation": local(op_id), "expected_implementation": None},
    ]


def check_valid_account(client):
    """C05 acceptance: a valid account initializes with a nonnegative
    balance, a verified mutator updates it under bounded domains, and the
    package verifies and commits through the production pipeline."""
    workspace = client.call("create_package", {"name": "bank", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "bank-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
         "state_signature": state_signature(),
         "rules": [state_rule("invariant", "self.balance >= 0", "operation_exit")]},
        {"op": "put_structure", "id": "account",
         "declaration": {"name": "bank.Account", "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("account_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "bank.Account", "structure": local("account"),
         "expected_structure": None},
        # A two-sided invariant keeps the mutator's checked addition inside
        # the verified range: the fragment's runtime aborts on overflow, so
        # the proof discharges the operation bounds against the same
        # premises.
        {"op": "put_state_contract", "id": "account_bounded", "kind": "structure",
         "state_signature": state_signature(),
         "rules": [state_rule("invariant", "self.balance >= 0 && self.balance <= 1000000000",
                              "operation_exit")]},
        {"op": "put_structure", "id": "vault",
         "declaration": {"name": "bank.Vault", "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("account_bounded"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "bank.Vault", "structure": local("vault"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "bank-writers", [
        {"op": "put_contract", "id": "make_contract",
         "rules": [{"kind": "requires", "predicate": "amount >= 0"}]},
        {"op": "put_function", "id": "make", "signature": "(amount: I64) -> bank.Account",
         "canonical_body": "{ bank::Account { balance: amount } }",
         "provided_contract": local("make_contract")},
        {"op": "put_interface", "id": "make_api", "name": "bank.Account.make",
         "public_contract": local("make_contract")},
        {"op": "bind", "interface": local("make_api"), "implementation": local("make"),
         "expected_implementation": None},
        # The mutator guards its addition, so invariant preservation is
        # provable: the receiver's bound plus the required amount bound
        # keep every write inside the invariant's range.
        {"op": "put_contract", "id": "init_contract",
         "rules": [{"kind": "requires", "predicate": "amount >= 0 && amount <= 1000"}]},
        {"op": "put_function", "id": "deposit_vault",
         "signature": "(self: &mut bank.Vault, amount: I64) -> I64",
         "canonical_body": "{ if self.balance <= 999999000 { self.balance = self.balance + amount; } self.balance }",
         "provided_contract": local("init_contract")},
        {"op": "put_interface", "id": "deposit_vault_api", "name": "bank.Vault.deposit",
         "public_contract": local("init_contract")},
        {"op": "bind", "interface": local("deposit_vault_api"),
         "implementation": local("deposit_vault"), "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert verification["report"]["ok"], verification
    assert verification["failures"] == [], verification
    state_checks = verification["report"]["report"]["state_checks"]
    assert state_checks["status"] == "VERIFIED", state_checks
    verified_functions = {row["impl_hash"]: row["body"] for row in state_checks["functions"]}
    assert verified_functions.get(applied["identities"]["make"]) == "verified", state_checks
    assert verified_functions.get(applied["identities"]["deposit_vault"]) == "verified", state_checks
    assert {row["status"] for row in state_checks["compatibility"]} == {"compatible"}, state_checks
    committed = client.call("commit_workspace", scope(workspace, revision))
    assert committed["snapshot_id"], committed


def check_negative_constructor(client):
    """C05 acceptance: a constructor that admits a negative balance fails
    verification and blocks commit; the report names the exact function,
    structure revision, contract, rule, boundary, and affected field."""
    workspace = client.call("create_package", {"name": "mint", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "mint-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
         "state_signature": state_signature(),
         "rules": [state_rule("invariant", "self.balance >= 0", "operation_exit")]},
        {"op": "put_structure", "id": "account",
         "declaration": {"name": "mint.Account", "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("account_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "mint.Account", "structure": local("account"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "mint-writer", [
        {"op": "put_contract", "id": "loose_contract", "rules": []},
        {"op": "put_function", "id": "make_bad", "signature": "(amount: I64) -> mint.Account",
         "canonical_body": "{ mint::Account { balance: amount } }",
         "provided_contract": local("loose_contract")},
        {"op": "put_interface", "id": "make_api", "name": "mint.Account.make_bad",
         "public_contract": local("loose_contract")},
        {"op": "bind", "interface": local("make_api"), "implementation": local("make_bad"),
         "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    report = verification["report"]
    assert not report["ok"], report
    assert report["report"]["status"] == "REJECTED", report
    failure, = verification["failures"]
    assert failure["kind"] == "state-invariant", failure
    assert failure["function"]["impl_hash"] == applied["identities"]["make_bad"], failure
    assert failure["structure"]["struct_impl_hash"] == declarations["identities"]["account"], failure
    assert failure["contract"]["contract_hash"] == declarations["identities"]["account_contract"], failure
    assert failure["rule"]["predicate"] == "self.balance >= 0", failure
    assert failure["boundary"] == "operation_exit", failure
    assert failure["affected"] == ["self.balance"], failure
    witness = failure["evidence"]
    assert witness["status"] == "confirmed-contract", failure
    assert witness["arguments"]["amount"] < 0, failure
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def check_negative_mutator(client):
    """C05 acceptance: a mutator that can store a negative balance fails
    verification and blocks commit."""
    workspace = client.call("create_package", {"name": "corrupt", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "corrupt-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
         "state_signature": state_signature(),
         "rules": [state_rule("invariant", "self.balance >= 0", "operation_exit")]},
        {"op": "put_structure", "id": "account",
         "declaration": {"name": "corrupt.Account", "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("account_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "corrupt.Account", "structure": local("account"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "corrupt-writer", [
        {"op": "put_contract", "id": "loose_contract", "rules": []},
        {"op": "put_function", "id": "set_bad",
         "signature": "(self: &mut corrupt.Account, next: I64) -> I64",
         "canonical_body": "{ self.balance = next; next }",
         "provided_contract": local("loose_contract")},
        {"op": "put_interface", "id": "set_api", "name": "corrupt.Account.set_bad",
         "public_contract": local("loose_contract")},
        {"op": "bind", "interface": local("set_api"), "implementation": local("set_bad"),
         "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    report = verification["report"]
    assert not report["ok"], report
    assert report["report"]["status"] == "REJECTED", report
    failure, = verification["failures"]
    assert failure["kind"] == "state-invariant", failure
    assert failure["function"]["impl_hash"] == applied["identities"]["set_bad"], failure
    assert failure["boundary"] == "operation_exit", failure
    witness = failure["evidence"]
    assert witness["status"] == "confirmed-contract", failure
    assert witness["arguments"]["next"] < 0, failure
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def check_transitions(client):
    """C05 acceptance: a passing write-boundary transition and a
    counterexample carrying the old and the new state."""
    workspace = client.call("create_package", {"name": "timer", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "timer-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "ticks_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "ticks", "type": "I64"}]}}], "compatibility": "static"},
         "rules": [
             state_rule("invariant", "self.ticks >= 0 && self.ticks <= 4000000000",
                        "operation_exit"),
             state_rule("transition", "after.self.ticks >= before.self.ticks", "write"),
         ]},
        {"op": "put_structure", "id": "timer",
         "declaration": {"name": "timer.Timer", "fields": [{"name": "ticks", "type": "I64"}],
                         "parents": [], "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("ticks_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "timer.Timer", "structure": local("timer"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "timer-writers", [
        {"op": "put_contract", "id": "step_contract",
         "rules": [{"kind": "requires", "predicate": "step >= 0 && step <= 1000000"}]},
        {"op": "put_function", "id": "tick",
         "signature": "(self: &mut timer.Timer, step: I64) -> I64",
         "canonical_body": "{ if self.ticks <= 3999000000 { self.ticks = self.ticks + step; } self.ticks }",
         "provided_contract": local("step_contract")},
        {"op": "put_interface", "id": "tick_api", "name": "timer.Timer.tick",
         "public_contract": local("step_contract")},
        {"op": "bind", "interface": local("tick_api"), "implementation": local("tick"),
         "expected_implementation": None},
        {"op": "put_contract", "id": "loose_contract", "rules": []},
        {"op": "put_function", "id": "rewind",
         "signature": "(self: &mut timer.Timer) -> I64",
         "canonical_body": "{ self.ticks = self.ticks - 1; self.ticks }",
         "provided_contract": local("loose_contract")},
        {"op": "put_interface", "id": "rewind_api", "name": "timer.Timer.rewind",
         "public_contract": local("loose_contract")},
        {"op": "bind", "interface": local("rewind_api"), "implementation": local("rewind"),
         "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    report = verification["report"]
    assert not report["ok"], report
    assert report["report"]["status"] == "REJECTED", report
    failures = {(row["function"]["impl_hash"], row["kind"]): row
                for row in verification["failures"]}
    assert (applied["identities"]["tick"], "state-transition") not in failures, failures
    rewind = failures.get((applied["identities"]["rewind"], "state-transition"))
    assert rewind is not None, failures
    assert rewind["boundary"] == "write", rewind
    assert rewind["affected"] == ["after.self.ticks", "before.self.ticks"], rewind
    witness = rewind["evidence"]
    assert witness["status"] == "confirmed-contract", rewind
    assert witness["after"]["self.ticks"] < witness["before"]["self.ticks"], rewind
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def check_contradiction(client):
    """C05 acceptance: contradictory rules are rejected."""
    workspace = client.call("create_package",
                            {"name": "contra", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "contra", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "broken_contract", "kind": "structure",
         "state_signature": state_signature(),
         "rules": [
             state_rule("invariant", "self.balance >= 0", "operation_exit"),
             state_rule("invariant", "self.balance <= -1", "operation_exit"),
         ]},
        {"op": "put_structure", "id": "account",
         "declaration": {"name": "contra.Account", "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("broken_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "contra.Account", "structure": local("account"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "reader", [
        *bound_reader("peek", "contra.Account"),
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    report = verification["report"]
    assert not report["ok"], report
    assert report["report"]["status"] == "REJECTED", report
    state_checks = report["report"]["state_checks"]
    probe, = state_checks["compatibility"]
    assert probe["status"] == "contradiction", state_checks
    failure = next(row for row in verification["failures"]
                   if row["kind"] == "state-contradiction")
    assert failure["contract"]["contract_hash"] == declarations["identities"]["broken_contract"], failure
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def check_unknown_compatibility(client, mode, expect_ok):
    """C05 acceptance: an unknown static compatibility result is not a
    silent success; the explicitly requested runtime alternative tolerates
    the unknown probe while every individual rule remains due."""
    name = f"u{mode}"
    workspace = client.call("create_package", {"name": name, "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    signature = {"roles": [{"name": "self", "shape": {"fields": [
        {"name": "a", "type": "I64"}, {"name": "b", "type": "I64"}, {"name": "c", "type": "I64"},
    ]}}], "compatibility": mode}
    # The conjunction has no integer solution (Fermat n=3), which the solver
    # cannot decide: the compatibility analysis is genuinely unknown.
    hard = ("self.a * self.a * self.a + self.b * self.b * self.b"
            " == self.c * self.c * self.c")
    declarations = client.call("apply_change_set", apply_request(wid, 0, "declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "fermat_contract", "kind": "structure",
         "state_signature": signature,
         "rules": [
             state_rule("invariant", "self.a > 0", "operation_exit"),
             state_rule("invariant", "self.b > 0", "operation_exit"),
             state_rule("invariant", "self.c > 0", "operation_exit"),
             state_rule("invariant", hard, "operation_exit"),
         ]},
        {"op": "put_structure", "id": "triple",
         "declaration": {"name": f"{name}.Triple",
                         "fields": [{"name": "a", "type": "I64"},
                                    {"name": "b", "type": "I64"},
                                    {"name": "c", "type": "I64"}],
                         "parents": [], "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("fermat_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": f"{name}.Triple", "structure": local("triple"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "reader", [
        *bound_reader("peek", f"{name}.Triple", field="a"),
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    report = verification["report"]
    state_checks = report["report"]["state_checks"]
    probe, = state_checks["compatibility"]
    assert probe["status"] == "unknown", state_checks
    if expect_ok:
        assert report["ok"], report
        committed = client.call("commit_workspace", scope(workspace, revision))
        assert committed["snapshot_id"], committed
    else:
        assert not report["ok"], report
        assert report["report"]["status"] == "UNKNOWN", report
        failure = next(row for row in verification["failures"]
                       if row["kind"] == "state-compatibility-unknown")
        assert failure["compatibility_mode"] == "static", failure
        blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
        assert blocked["code"] == "VerificationFailed", blocked


def check_disabled_mode(client):
    """C05 acceptance: disabling the compatibility analysis keeps every
    individual rule due."""
    def build(name, body, signature):
        workspace = client.call("create_package", {"name": name, "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        declarations = client.call("apply_change_set",
                                   apply_request(wid, 0, name + "-declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
             "state_signature": state_signature("disabled"),
             "rules": [state_rule("invariant", "self.balance >= 0", "operation_exit")]},
            {"op": "put_structure", "id": "account",
             "declaration": {"name": f"{name}.Account",
                             "fields": [{"name": "balance", "type": "I64"}],
                             "parents": [], "field_access": "owner",
                             "copy_policy": "structural"},
             "contract_hash": local("account_contract"), "representation_requirements": {}},
            {"op": "bind_structure", "name": f"{name}.Account", "structure": local("account"),
             "expected_structure": None},
        ]))
        writer = [
            {"op": "put_contract", "id": "make_contract",
             "rules": [{"kind": "requires", "predicate": "amount >= 0"}]},
            {"op": "put_function", "id": "make",
             "signature": f"(amount: I64) -> {name}.Account",
             "canonical_body": "{ " + name.replace(".", "::") + "::Account { balance: amount } }",
             "provided_contract": local("make_contract")},
            {"op": "put_interface", "id": "make_api", "name": f"{name}.Account.make",
             "public_contract": local("make_contract")},
            {"op": "bind", "interface": local("make_api"), "implementation": local("make"),
             "expected_implementation": None},
        ]
        if body:
            writer.extend([
                {"op": "put_contract", "id": "set_contract", "rules": []},
                {"op": "put_function", "id": "set_bad", "signature": signature,
                 "canonical_body": body, "provided_contract": local("set_contract")},
                {"op": "put_interface", "id": "set_api", "name": f"{name}.Account.set_bad",
                 "public_contract": local("set_contract")},
                {"op": "bind", "interface": local("set_api"),
                 "implementation": local("set_bad"), "expected_implementation": None},
            ])
        applied = client.call("apply_change_set",
                              apply_request(wid, declarations["revision"], name + "-writers",
                                            writer))
        return workspace, applied

    workspace, applied = build("offok", None, None)
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert verification["report"]["ok"], verification
    state_checks = verification["report"]["report"]["state_checks"]
    assert state_checks["compatibility"] == [], state_checks
    client.call("commit_workspace", scope(workspace, revision))

    workspace, applied = build(
        "offbad", "{ self.balance = next; next }",
        "(self: &mut offbad.Account, next: I64) -> I64")
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert not verification["report"]["ok"], verification
    assert verification["report"]["report"]["status"] == "REJECTED", verification
    failure, = verification["failures"]
    assert failure["kind"] == "state-invariant", failure
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def state_obligations(stored, workspace_id):
    """The state-contract obligation rows of one workspace."""
    tables = stored["workspaces"][workspace_id]["program"]["tables"]
    return {key: row for key, row in tables["verification_obligations"].items()
            if row["kind"] == "state_contract"}


def check_stale_evidence(client, root):
    """C05 acceptance: changing a rule, provider, or footprint makes stale
    evidence ineligible — the obligations re-derive with new identities and
    exact verification contexts, and no prior run applies."""
    state = root / "verification-state"
    workspace = client.call("create_package", {"name": "ledger", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "ledger", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "rec_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "x", "type": "I64"}, {"name": "y", "type": "I64"}]}}],
             "compatibility": "static"},
         "rules": [state_rule("invariant", "self.x >= 0", "operation_exit")]},
        {"op": "put_structure", "id": "rec",
         "declaration": {"name": "ledger.Rec",
                         "fields": [{"name": "x", "type": "I64"}, {"name": "y", "type": "I64"}],
                         "parents": [], "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("rec_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "ledger.Rec", "structure": local("rec"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "writers", [
        {"op": "put_contract", "id": "write_contract",
         "rules": [{"kind": "requires", "predicate": "v >= 0"}]},
        {"op": "put_function", "id": "setx",
         "signature": "(self: &mut ledger.Rec, v: I64) -> I64",
         "canonical_body": "{ self.x = v; v }",
         "provided_contract": local("write_contract")},
        {"op": "put_function", "id": "setxy",
         "signature": "(self: &mut ledger.Rec, v: I64) -> I64",
         "canonical_body": "{ self.x = v; self.y = v; v }",
         "provided_contract": local("write_contract")},
        {"op": "put_interface", "id": "setx_api", "name": "ledger.Rec.setx",
         "public_contract": local("write_contract")},
        {"op": "bind", "interface": local("setx_api"), "implementation": local("setx"),
         "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert verification["report"]["ok"], verification
    stored = json.loads((state / "state.json").read_bytes())
    before = state_obligations(stored, wid)
    by_caller = {}
    for row in before.values():
        by_caller.setdefault(row["caller_impl_hash"], []).append(row)
    assert set(by_caller) == {applied["identities"]["setx"],
                              applied["identities"]["setxy"]}, before
    setx_row, = by_caller[applied["identities"]["setx"]]
    setxy_row, = by_caller[applied["identities"]["setxy"]]
    # The exact-footprint contexts differ: the same rule derives different
    # verification contexts for the two writers.
    assert setx_row["verification_context_hash"] != setxy_row["verification_context_hash"], before
    contract_column = "public_contract_hash"

    # Rule change: a new contract over a new structure revision; the writers
    # are re-authored against the re-bound name, the provider is replaced,
    # and the old revisions are removed.
    rec = declarations["identities"]["rec"]
    uri = f"llmlang://workspace/{wid}"
    hashes = {
        identity: read_object(client, object_uri(uri, "functions", identity))["content_hash"]
        for identity in (applied["identities"]["setx"], applied["identities"]["setxy"])
    }
    write_contract = applied["identities"]["write_contract"]
    rule_batch = client.call("apply_change_set", apply_request(wid, revision, "rule-v2", [
        {"op": "put_state_contract", "id": "rec_contract_v2", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "x", "type": "I64"}, {"name": "y", "type": "I64"}]}}],
             "compatibility": "static"},
         "rules": [state_rule("invariant", "self.x >= 1", "operation_exit")]},
        {"op": "put_structure", "id": "rec2",
         "declaration": {"name": "ledger.Rec",
                         "fields": [{"name": "x", "type": "I64"}, {"name": "y", "type": "I64"}],
                         "parents": [], "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("rec_contract_v2"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "ledger.Rec", "structure": local("rec2"),
         "expected_structure": rec},
    ]))
    revision = rule_batch["revision"]
    writers = client.call("apply_change_set", apply_request(wid, revision, "writers-v2", [
        {"op": "put_contract", "id": "write_contract_v2",
         "rules": [{"kind": "requires", "predicate": "v >= 1"}]},
        {"op": "put_function", "id": "setx2",
         "signature": "(self: &mut ledger.Rec, v: I64) -> I64",
         "canonical_body": "{ self.x = v; v }",
         "provided_contract": local("write_contract_v2")},
        {"op": "put_function", "id": "setxy2",
         "signature": "(self: &mut ledger.Rec, v: I64) -> I64",
         "canonical_body": "{ self.x = v; self.y = v; v }",
         "provided_contract": local("write_contract_v2")},
        {"op": "bind", "interface": applied["identities"]["setx_api"],
         "implementation": local("setx2"),
         "expected_implementation": applied["identities"]["setx"]},
        {"op": "remove_object", "table": "functions",
         "identity": applied["identities"]["setx"], "expected_hash": hashes[applied["identities"]["setx"]]},
        {"op": "remove_object", "table": "functions",
         "identity": applied["identities"]["setxy"], "expected_hash": hashes[applied["identities"]["setxy"]]},
    ]))
    revision = writers["revision"]
    write_contract_v2 = writers["identities"]["write_contract_v2"]
    stored = json.loads((state / "state.json").read_bytes())
    after = state_obligations(stored, wid)
    # The old evidence is gone: no obligation row names the old rule, the
    # old structure revision, or the removed writers.
    for old in (applied["identities"]["setx"], applied["identities"]["setxy"]):
        assert all(row["caller_impl_hash"] != old for row in after.values()), after
    assert all(row[contract_column] != declarations["identities"]["rec_contract"]
               for row in after.values()), after
    assert all(row["struct_impl_hash"] != rec for row in after.values()), after
    # The new writers carry fresh obligations with fresh contexts.
    new_by_caller = {}
    for row in after.values():
        new_by_caller.setdefault(row["caller_impl_hash"], []).append(row)
    assert set(new_by_caller) == {writers["identities"]["setx2"],
                                  writers["identities"]["setxy2"]}, after
    new_setx, = new_by_caller[writers["identities"]["setx2"]]
    assert new_setx[contract_column] == rule_batch["identities"]["rec_contract_v2"], after
    assert new_setx["verification_context_hash"] != setx_row["verification_context_hash"], after
    assert stored["workspaces"][wid]["program"]["tables"]["verification_runs"] == {}, stored

    # Provider change: rebinding the operation to a different implementation
    # invalidates the provider's obligations and derives fresh ones.
    provider = client.call("apply_change_set", apply_request(wid, revision, "provider-v3", [
        # A distinct provider: the narrowed precondition changes the
        # provided contract, so the implementation identity differs.
        {"op": "put_contract", "id": "setx3_contract",
         "rules": [{"kind": "requires", "predicate": "v >= 1 && v <= 999999999"}]},
        {"op": "put_function", "id": "setx3",
         "signature": "(self: &mut ledger.Rec, v: I64) -> I64",
         "canonical_body": "{ self.x = v; v }",
         "provided_contract": local("setx3_contract")},
        {"op": "put_interface", "id": "setx3_api", "name": "ledger.Rec.setx3",
         "public_contract": local("setx3_contract")},
        {"op": "unbind", "name": "ledger.Rec.setx", "arch": "", "os": "",
         "expected_implementation": writers["identities"]["setx2"]},
        {"op": "bind", "interface": local("setx3_api"),
         "implementation": local("setx3"), "expected_implementation": None},
    ]))
    removal = client.call("apply_change_set", apply_request(wid, provider["revision"], "remove-v2", [
        {"op": "remove_object", "table": "functions",
         "identity": writers["identities"]["setx2"],
         "expected_hash": read_object(client, object_uri(
             uri, "functions", writers["identities"]["setx2"]))["content_hash"]},
    ]))
    stored = json.loads((state / "state.json").read_bytes())
    final = state_obligations(stored, wid)
    final_by_caller = {row["caller_impl_hash"] for row in final.values()}
    assert writers["identities"]["setx2"] not in final_by_caller, final
    assert provider["identities"]["setx3"] in final_by_caller, final
    assert stored["workspaces"][wid]["program"]["tables"]["verification_runs"] == {}, stored
    verification = client.call("verify_workspace", scope(workspace, removal["revision"]))
    assert verification["report"]["ok"], verification


def check_state_verification(executable, root, python):
    """C05 acceptance: state-contract obligations derive from exact
    footprints, discharge at the ADR boundaries through the Boogie/Z3
    verifier, and gate publication fail-closed."""
    with server(executable, root / "verification-state", python) as client:
        check_valid_account(client)
        check_negative_constructor(client)
        check_negative_mutator(client)
        check_transitions(client)
        check_contradiction(client)
        check_unknown_compatibility(client, "static", expect_ok=False)
        check_unknown_compatibility(client, "runtime", expect_ok=True)
        check_disabled_mode(client)
        check_stale_evidence(client, root)


def nested_bounds_signature(shape_names):
    return {"roles": [{"name": "self", "shape": {"fields": [
        {"name": name, "type": "I64"} for name in shape_names]}}],
        "compatibility": "static"}


def check_bounds_callback_orders(client):
    """C06 acceptance: bounds [0,0] to [1,1]. A callback after the
    lower-first write observes [1,0]; the observation boundary rejects the
    path even though the return state is valid. The upper-first update
    permits the same observation."""
    workspace = client.call("create_package", {"name": "obs", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "obs-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "bounds_contract", "kind": "structure",
         "state_signature": nested_bounds_signature(["lower", "upper"]),
         "rules": [state_rule("invariant",
                              "self.lower >= 0 && self.lower <= self.upper"
                              " && self.upper <= 1000000000",
                              "operation_exit")]},
        {"op": "put_structure", "id": "bounds",
         "declaration": {"name": "obs.Bounds",
                         "fields": [{"name": "lower", "type": "I64"},
                                    {"name": "upper", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("bounds_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "obs.Bounds", "structure": local("bounds"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "obs-writers", [
        {"op": "put_contract", "id": "observe_contract", "rules": []},
        {"op": "put_function", "id": "observe",
         "signature": "(self: &obs.Bounds) -> I64",
         "canonical_body": "{ self.lower }",
         "provided_contract": local("observe_contract")},
        {"op": "put_interface", "id": "observe_api", "name": "obs.Bounds.observe",
         "public_contract": local("observe_contract")},
        {"op": "bind", "interface": local("observe_api"),
         "implementation": local("observe"), "expected_implementation": None},
        # The target upper is pinned to the invariant's cap, so the
        # upper-first observation [old_lower, cap] is valid for every
        # admitted entry state; the lower-first observation [new_lower,
        # old_upper] is invalid whenever new_lower exceeds the old upper.
        # Function requires cannot reference receiver fields, so the old
        # upper bound comes from the invariant's cap rather than a
        # concrete [0,0] entry.
        {"op": "put_contract", "id": "set_contract",
         "rules": [{"kind": "requires",
                    "predicate": "lo >= 0 && lo <= 1000000000"
                                 " && up >= 1000000000 && up <= 1000000000"}]},
        {"op": "put_function", "id": "set_lower_first",
         "signature": "(self: &mut obs.Bounds, lo: I64, up: I64) -> I64",
         "canonical_body": "{ self.lower = lo; self.observe(); self.upper = up; self.lower }",
         "provided_contract": local("set_contract")},
        {"op": "put_interface", "id": "lower_api", "name": "obs.Bounds.set_lower_first",
         "public_contract": local("set_contract")},
        {"op": "bind", "interface": local("lower_api"),
         "implementation": local("set_lower_first"), "expected_implementation": None},
        {"op": "put_function", "id": "set_upper_first",
         "signature": "(self: &mut obs.Bounds, lo: I64, up: I64) -> I64",
         "canonical_body": "{ self.upper = up; self.observe(); self.lower = lo; self.lower }",
         "provided_contract": local("set_contract")},
        {"op": "put_interface", "id": "upper_api", "name": "obs.Bounds.set_upper_first",
         "public_contract": local("set_contract")},
        {"op": "bind", "interface": local("upper_api"),
         "implementation": local("set_upper_first"), "expected_implementation": None},
    ]))
    revision = applied["revision"]
    lower_first = client.call("verify_workspace", scope(workspace, revision))
    assert not lower_first["report"]["ok"], lower_first
    assert lower_first["report"]["report"]["status"] == "REJECTED", lower_first
    exposure = next(row for row in lower_first["failures"]
                    if row["kind"] == "state-invariant"
                    and row["contract"]["contract_hash"]
                    == declarations["identities"]["bounds_contract"])
    assert exposure["evidence"]["boundary"] == "observation", exposure
    assert exposure["evidence"]["status"] == "confirmed-contract", exposure
    assert exposure["affected"] == ["self.lower", "self.upper"], exposure
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked
    # Remove the rejected lower-first provider: the upper-first update
    # permits the observation (its evidence from the first batch is reused
    # through the run cache).
    uri = f"llmlang://workspace/{wid}"
    removed = read_object(
        client, object_uri(uri, "functions", applied["identities"]["set_lower_first"])
    )["content_hash"]
    upper_first = client.call("apply_change_set",
                              apply_request(wid, revision, "obs-upper", [
        {"op": "unbind", "name": "obs.Bounds.set_lower_first", "arch": "", "os": "",
         "expected_implementation": applied["identities"]["set_lower_first"]},
        {"op": "remove_object", "table": "functions",
         "identity": applied["identities"]["set_lower_first"],
         "expected_hash": removed},
    ]))
    result = client.call("verify_workspace", scope(workspace, upper_first["revision"]))
    assert result["report"]["ok"], result
    assert result["report"]["report"]["status"] == "VERIFIED", result
    entries = {row["impl_hash"]: row
               for row in result["report"]["report"]["state_checks"]["functions"]}
    assert entries[applied["identities"]["set_upper_first"]][
        "evidence"].startswith("cached:"), entries


def check_disjoint_staging(client):
    """C06 acceptance: a proven disjoint callback runs during private
    staging; an observer of the affected state forces the invariant at the
    observation."""
    workspace = client.call("create_package", {"name": "stg", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "stg-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "b_contract", "kind": "structure",
         "state_signature": nested_bounds_signature(["lower", "upper", "tag"]),
         "rules": [state_rule("invariant",
                              "self.lower >= 0 && self.lower <= self.upper"
                              " && self.upper <= 1000000000",
                              "operation_exit")]},
        {"op": "put_structure", "id": "b",
         "declaration": {"name": "stg.B",
                         "fields": [{"name": "lower", "type": "I64"},
                                    {"name": "upper", "type": "I64"},
                                    {"name": "tag", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("b_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "stg.B", "structure": local("b"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "stg-writers", [
        {"op": "put_contract", "id": "tag_contract", "rules": []},
        {"op": "put_function", "id": "peek_tag", "signature": "(self: &stg.B) -> I64",
         "canonical_body": "{ self.tag }",
         "provided_contract": local("tag_contract")},
        {"op": "put_interface", "id": "tag_api", "name": "stg.B.peek_tag",
         "public_contract": local("tag_contract")},
        {"op": "bind", "interface": local("tag_api"),
         "implementation": local("peek_tag"), "expected_implementation": None},
        {"op": "put_contract", "id": "low_contract", "rules": []},
        {"op": "put_function", "id": "peek_lower", "signature": "(self: &stg.B) -> I64",
         "canonical_body": "{ self.lower }",
         "provided_contract": local("low_contract")},
        {"op": "put_interface", "id": "low_api", "name": "stg.B.peek_lower",
         "public_contract": local("low_contract")},
        {"op": "bind", "interface": local("low_api"),
         "implementation": local("peek_lower"), "expected_implementation": None},
        {"op": "put_contract", "id": "stage_contract",
         "rules": [{"kind": "requires",
                    "predicate": "lo >= 0 && lo <= 1000000000"}]},
        # The staging write temporarily breaks the invariant; the tag
        # observer's footprint is disjoint from the affected paths, so the
        # private staging is allowed.
        {"op": "put_function", "id": "stage_disjoint",
         "signature": "(self: &mut stg.B, lo: I64) -> I64",
         "canonical_body": "{ self.lower = lo; self.peek_tag(); self.upper = lo; self.lower }",
         "provided_contract": local("stage_contract")},
        {"op": "put_interface", "id": "disjoint_api", "name": "stg.B.stage_disjoint",
         "public_contract": local("stage_contract")},
        {"op": "bind", "interface": local("disjoint_api"),
         "implementation": local("stage_disjoint"), "expected_implementation": None},
        # The lower observer reads an affected path: the observation rejects
        # the temporarily invalid interval.
        {"op": "put_function", "id": "stage_overlap",
         "signature": "(self: &mut stg.B, lo: I64) -> I64",
         "canonical_body": "{ self.lower = lo; self.peek_lower(); self.upper = lo; self.lower }",
         "provided_contract": local("stage_contract")},
        {"op": "put_interface", "id": "overlap_api", "name": "stg.B.stage_overlap",
         "public_contract": local("stage_contract")},
        {"op": "bind", "interface": local("overlap_api"),
         "implementation": local("stage_overlap"), "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert not verification["report"]["ok"], verification
    assert verification["report"]["report"]["status"] == "REJECTED", verification
    overlap = next(row for row in verification["failures"]
                   if row["function"]["impl_hash"]
                   == applied["identities"]["stage_overlap"])
    assert overlap["evidence"]["boundary"] == "observation", overlap
    assert overlap["evidence"]["status"] == "confirmed-contract", overlap
    # Remove the overlapping observer's provider and keep only the disjoint
    # staging path: it verifies.
    uri = f"llmlang://workspace/{wid}"
    removed = read_object(
        client, object_uri(uri, "functions", applied["identities"]["stage_overlap"])
    )["content_hash"]
    unbound = client.call("apply_change_set",
                          apply_request(wid, revision, "stg-disjoint", [
        {"op": "unbind", "name": "stg.B.stage_overlap", "arch": "", "os": "",
         "expected_implementation": applied["identities"]["stage_overlap"]},
        {"op": "remove_object", "table": "functions",
         "identity": applied["identities"]["stage_overlap"],
         "expected_hash": removed},
        {"op": "put_function", "id": "stage_disjoint2",
         "signature": "(self: &mut stg.B, lo: I64) -> I64",
         "canonical_body": "{ self.lower = lo; self.peek_tag(); self.upper = lo; self.lower }",
         "provided_contract": applied["identities"]["stage_contract"]},
        {"op": "bind", "interface": applied["identities"]["overlap_api"],
         "implementation": local("stage_disjoint2"),
         "expected_implementation": None},
    ]))
    result = client.call("verify_workspace", scope(workspace, unbound["revision"]))
    assert result["report"]["ok"], result
    entries = {row["impl_hash"]: row
               for row in result["report"]["report"]["state_checks"]["functions"]}
    assert entries[unbound["identities"]["stage_disjoint2"]]["body"] == "verified", entries
    assert entries[applied["identities"]["stage_disjoint"]][
        "evidence"].startswith("cached:"), entries


def check_enclosing_component_write(client):
    """C06 acceptance: an enclosing invariant violation caused by a direct
    component field write is rejected; the same write under a guard that
    re-establishes the enclosing rule verifies. The obligation rows carry
    both the component and the enclosing revisions."""
    workspace = client.call("create_package", {"name": "nest", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "nest-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "bounds_contract", "kind": "structure",
         "state_signature": nested_bounds_signature(["lower", "upper"]),
         "rules": [state_rule("invariant",
                              "self.lower >= 0 && self.lower <= 1000000000",
                              "operation_exit")]},
        {"op": "put_state_contract", "id": "box_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "inner.lower", "type": "I64"},
             {"name": "inner.upper", "type": "I64"},
             {"name": "cap", "type": "I64"}]}}],
             "compatibility": "static"},
         "rules": [state_rule("invariant", "self.inner.lower <= self.cap",
                              "operation_exit")]},
        {"op": "put_structure", "id": "bounds",
         "declaration": {"name": "nest.Bounds",
                         "fields": [{"name": "lower", "type": "I64"},
                                    {"name": "upper", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("bounds_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "nest.Bounds", "structure": local("bounds"),
         "expected_structure": None},
        {"op": "put_structure", "id": "box",
         "declaration": {"name": "nest.Box",
                         "fields": [{"name": "inner",
                                     "type": {"struct_impl_hash": local("bounds")}},
                                    {"name": "cap", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("box_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "nest.Box", "structure": local("box"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "nest-writers", [
        {"op": "put_contract", "id": "break_contract",
         "rules": [{"kind": "requires",
                    "predicate": "v >= 0 && v <= 1000000000"}]},
        # A direct component field write through the owner breaks the
        # enclosing rule (inner.lower <= cap) while the component's own
        # rules hold.
        {"op": "put_function", "id": "break_box",
         "signature": "(self: &mut nest.Box, v: I64) -> I64",
         "canonical_body": "{ self.inner.lower = v; v }",
         "provided_contract": local("break_contract")},
        {"op": "put_interface", "id": "break_api", "name": "nest.Box.break",
         "public_contract": local("break_contract")},
        {"op": "bind", "interface": local("break_api"),
         "implementation": local("break_box"), "expected_implementation": None},
        # The guarded writer keeps the enclosing rule: either the write is
        # guarded by the cap or the entry state holds.
        {"op": "put_function", "id": "guarded_set",
         "signature": "(self: &mut nest.Box, v: I64) -> I64",
         "canonical_body": "{ if self.cap >= v { self.inner.lower = v; } v }",
         "provided_contract": local("break_contract")},
        {"op": "put_interface", "id": "guarded_api", "name": "nest.Box.set",
         "public_contract": local("break_contract")},
        {"op": "bind", "interface": local("guarded_api"),
         "implementation": local("guarded_set"), "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert not verification["report"]["ok"], verification
    assert verification["report"]["report"]["status"] == "REJECTED", verification
    enclosing = next(row for row in verification["failures"]
                     if row["kind"] == "state-invariant"
                     and row["contract"]["contract_hash"]
                     == declarations["identities"]["box_contract"])
    assert enclosing["evidence"]["boundary"] == "operation_exit", enclosing
    assert enclosing["evidence"]["status"] == "confirmed-contract", enclosing
    # The affected paths are the rule's full read set over the owner view.
    assert enclosing["affected"] == ["self.cap", "self.inner.lower"], enclosing
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked
    # Drop the breaking provider: the guarded writer verifies.
    uri = f"llmlang://workspace/{wid}"
    removed = read_object(
        client, object_uri(uri, "functions", applied["identities"]["break_box"])
    )["content_hash"]
    unbound = client.call("apply_change_set",
                          apply_request(wid, revision, "nest-guarded", [
        {"op": "unbind", "name": "nest.Box.break", "arch": "", "os": "",
         "expected_implementation": applied["identities"]["break_box"]},
        {"op": "remove_object", "table": "functions",
         "identity": applied["identities"]["break_box"],
         "expected_hash": removed},
        {"op": "put_function", "id": "guarded_only",
         "signature": "(self: &mut nest.Box, v: I64) -> I64",
         "canonical_body": "{ if self.cap >= v { self.inner.lower = v; } v }",
         "provided_contract": applied["identities"]["break_contract"]},
        {"op": "bind", "interface": applied["identities"]["break_api"],
         "implementation": local("guarded_only"), "expected_implementation": None},
    ]))
    result = client.call("verify_workspace", scope(workspace, unbound["revision"]))
    assert result["report"]["ok"], result
    assert result["report"]["report"]["status"] == "VERIFIED", result
    entries = {row["impl_hash"]: row["body"]
               for row in result["report"]["report"]["state_checks"]["functions"]}
    assert entries[unbound["identities"]["guarded_only"]] == "verified", entries


def check_nested_footprint_evidence(client, state):
    """C06 acceptance: nested field footprints drive obligation identities —
    a provider whose writes reach an extra tracked path re-verifies fresh
    while the untouched constructor and the replaced provider stay cached.
    ``state`` is the server's state directory (the workspace tables are read
    from its state.json)."""
    workspace = client.call("create_package",
                            {"name": "nfp", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "nfp-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "cell_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "v", "type": "I64"}]}}], "compatibility": "static"},
         "rules": [state_rule("invariant", "self.v >= 0", "operation_exit")]},
        {"op": "put_state_contract", "id": "holder_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "cell.v", "type": "I64"}, {"name": "cap", "type": "I64"}]}}],
             "compatibility": "static"},
         "rules": [state_rule("invariant", "self.cell.v <= self.cap",
                              "operation_exit")]},
        {"op": "put_structure", "id": "cell",
         "declaration": {"name": "nfp.Cell", "fields": [{"name": "v", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("cell_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "nfp.Cell", "structure": local("cell"),
         "expected_structure": None},
        {"op": "put_structure", "id": "holder",
         "declaration": {"name": "nfp.Holder",
                         "fields": [{"name": "cell",
                                     "type": {"struct_impl_hash": local("cell")}},
                                    {"name": "cap", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("holder_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "nfp.Holder", "structure": local("holder"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "nfp-writers", [
        # The constructor builds the aggregate with an embedded literal.
        {"op": "put_contract", "id": "make_contract",
         "rules": [{"kind": "requires",
                    "predicate": "v >= 0 && v <= 1000000000"}]},
        {"op": "put_function", "id": "make",
         "signature": "(v: I64) -> nfp.Holder",
         "canonical_body": "{ nfp::Holder { cell: nfp::Cell { v: v }, cap: 1000000000 } }",
         "provided_contract": local("make_contract")},
        {"op": "put_interface", "id": "make_api", "name": "nfp.Holder.make",
         "public_contract": local("make_contract")},
        {"op": "bind", "interface": local("make_api"),
         "implementation": local("make"), "expected_implementation": None},
        {"op": "put_contract", "id": "set_contract",
         "rules": [{"kind": "requires",
                    "predicate": "next >= 0 && next <= 1000000000"}]},
        {"op": "put_function", "id": "set_cell",
         "signature": "(self: &mut nfp.Holder, next: I64) -> I64",
         "canonical_body": "{ if self.cap >= next { self.cell.v = next; } next }",
         "provided_contract": local("set_contract")},
        {"op": "put_interface", "id": "set_api", "name": "nfp.Holder.set_cell",
         "public_contract": local("set_contract")},
        {"op": "bind", "interface": local("set_api"),
         "implementation": local("set_cell"), "expected_implementation": None},
    ]))
    revision = applied["revision"]
    first = client.call("verify_workspace", scope(workspace, revision))
    assert first["report"]["ok"], first
    state_checks = first["report"]["report"]["state_checks"]
    entries = {row["impl_hash"]: row for row in state_checks["functions"]}
    assert set(entries) == {applied["identities"]["make"],
                            applied["identities"]["set_cell"]}, entries
    # The nested write derived rows over both revisions: the component
    # (Cell, its own invariant) and the enclosing Holder.
    stored = json.loads((state / "state.json").read_bytes())
    rows = state_obligations(stored, wid)
    nested_rows = [row for row in rows.values()
                   if row["caller_impl_hash"] == applied["identities"]["set_cell"]]
    assert {row["struct_impl_hash"] for row in nested_rows} == {
        declarations["identities"]["cell"],
        declarations["identities"]["holder"],
    }, nested_rows
    # A provider whose footprint reaches the extra `cap` path changes
    # the obligation identities: fresh evidence for the replacement,
    # cached evidence for the constructor and the replaced provider.
    replaced = client.call("apply_change_set",
                           apply_request(wid, revision, "nfp-footprint", [
        {"op": "put_function", "id": "set_cell2",
         "signature": "(self: &mut nfp.Holder, next: I64) -> I64",
         "canonical_body":
             "{ if self.cap >= next { self.cell.v = next; } self.cap = 1000000000; next }",
         "provided_contract": applied["identities"]["set_contract"]},
        {"op": "bind", "interface": applied["identities"]["set_api"],
         "implementation": local("set_cell2"),
         "expected_implementation": applied["identities"]["set_cell"]},
    ]))
    second = client.call("verify_workspace", scope(workspace, replaced["revision"]))
    assert second["report"]["ok"], second
    report = second["report"]["report"]
    entries = {row["impl_hash"]: row for row in report["state_checks"]["functions"]}
    assert entries[replaced["identities"]["set_cell2"]]["evidence"] == "fresh", entries
    assert entries[applied["identities"]["make"]]["evidence"].startswith("cached:"), entries
    assert entries[applied["identities"]["set_cell"]]["evidence"].startswith("cached:"), entries
    again = client.call("verify_workspace", scope(workspace, replaced["revision"]))
    assert again["report"]["ok"], again
    assert_all_cached(again["report"]["report"])


def check_alias_reference_escape(client):
    """C06 acceptance: a nested alias (a component borrow handed to an
    operation) observes the component state — the observation boundary
    rejects a temporarily invalid interval even though the exit state is
    valid, and the valid order publishes through the same alias."""
    workspace = client.call("create_package", {"name": "alias", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "alias-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "bounds_contract", "kind": "structure",
         "state_signature": nested_bounds_signature(["lower", "upper"]),
         "rules": [state_rule("invariant",
                              "self.lower >= 0 && self.lower <= self.upper"
                              " && self.upper <= 1000000000",
                              "operation_exit")]},
        {"op": "put_structure", "id": "bounds",
         "declaration": {"name": "alias.Bounds",
                         "fields": [{"name": "lower", "type": "I64"},
                                    {"name": "upper", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("bounds_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "alias.Bounds", "structure": local("bounds"),
         "expected_structure": None},
        # The owner carries no contract of its own: its tracked surface is
        # the embedded value's.
        {"op": "put_structure", "id": "box",
         "declaration": {"name": "alias.Box",
                         "fields": [{"name": "inner",
                                     "type": {"struct_impl_hash": local("bounds")}}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "representation_requirements": {}},
        {"op": "bind_structure", "name": "alias.Box", "structure": local("box"),
         "expected_structure": None},
    ]))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "alias-writers", [
        {"op": "put_contract", "id": "peek_contract", "rules": []},
        {"op": "put_function", "id": "peek", "signature": "(self: &alias.Bounds) -> I64",
         "canonical_body": "{ self.lower }",
         "provided_contract": local("peek_contract")},
        {"op": "put_interface", "id": "peek_api", "name": "alias.Bounds.peek",
         "public_contract": local("peek_contract")},
        {"op": "bind", "interface": local("peek_api"),
         "implementation": local("peek"), "expected_implementation": None},
        # A valid component alias: the observation sees [0, 0].
        {"op": "put_contract", "id": "touch_contract", "rules": []},
        {"op": "put_function", "id": "touch_ok",
         "signature": "(self: &mut alias.Box) -> I64",
         "canonical_body":
             "{ self.inner.lower = 0; self.inner.upper = 0; self.inner.peek(); self.inner.lower }",
         "provided_contract": local("touch_contract")},
        {"op": "put_interface", "id": "ok_api", "name": "alias.Box.touch_ok",
         "public_contract": local("touch_contract")},
        {"op": "bind", "interface": local("ok_api"),
         "implementation": local("touch_ok"), "expected_implementation": None},
        # The alias crosses the staging: it observes [old_lower, 0] before
        # the operation restores a valid state at its exit.
        {"op": "put_function", "id": "touch_bad",
         "signature": "(self: &mut alias.Box) -> I64",
         "canonical_body":
             "{ self.inner.upper = 0; self.inner.peek(); self.inner.lower = 0; self.inner.upper }",
         "provided_contract": local("touch_contract")},
        {"op": "put_interface", "id": "bad_api", "name": "alias.Box.touch_bad",
         "public_contract": local("touch_contract")},
        {"op": "bind", "interface": local("bad_api"),
         "implementation": local("touch_bad"), "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert not verification["report"]["ok"], verification
    escape = next(row for row in verification["failures"]
                  if row["function"]["impl_hash"] == applied["identities"]["touch_bad"])
    assert escape["evidence"]["boundary"] == "observation", escape
    assert escape["contract"]["contract_hash"] \
        == declarations["identities"]["bounds_contract"], escape
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked
    uri = f"llmlang://workspace/{wid}"
    removed = read_object(
        client, object_uri(uri, "functions", applied["identities"]["touch_bad"])
    )["content_hash"]
    unbound = client.call("apply_change_set",
                          apply_request(wid, revision, "alias-ok", [
        {"op": "unbind", "name": "alias.Box.touch_bad", "arch": "", "os": "",
         "expected_implementation": applied["identities"]["touch_bad"]},
        {"op": "remove_object", "table": "functions",
         "identity": applied["identities"]["touch_bad"],
         "expected_hash": removed},
        {"op": "put_function", "id": "touch_ok2",
         "signature": "(self: &mut alias.Box) -> I64",
         "canonical_body":
             "{ self.inner.lower = 0; self.inner.upper = 0; self.inner.peek(); self.inner.lower }",
         "provided_contract": applied["identities"]["touch_contract"]},
        {"op": "bind", "interface": applied["identities"]["bad_api"],
         "implementation": local("touch_ok2"),
         "expected_implementation": None},
    ]))
    result = client.call("verify_workspace", scope(workspace, unbound["revision"]))
    assert result["report"]["ok"], result
    assert result["report"]["report"]["status"] == "VERIFIED", result


def check_suspension_unsupported(client):
    """C06 acceptance, documented conservative stance: this edition has no
    suspension mechanism (plan-threads T07 is unimplemented and the shared
    callable-effect surface does not exist), so a body containing a
    suspension form is outside the record source fragment. The rejection at
    authoring is the conservative tracking: an exposure the checker cannot
    model blocks the change instead of being assumed safe."""
    workspace = client.call("create_package", {"name": "susp", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "susp-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
         "state_signature": state_signature(),
         "rules": [state_rule("invariant", "self.balance >= 0", "operation_exit")]},
        {"op": "put_structure", "id": "account",
         "declaration": {"name": "susp.Account",
                         "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("account_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": "susp.Account", "structure": local("account"),
         "expected_structure": None},
    ]))
    revision = declarations["revision"]
    # Minimal conflicting program: an await across the staged write. ADR-054
    # requires "no lock or tentative managed reference crosses suspension";
    # checking that requires the callable-effect mechanism of plan-threads
    # T07, which this edition does not publish.
    await_case = client.call("apply_change_set", apply_request(wid, revision, "await", [
        {"op": "put_contract", "id": "loose", "rules": []},
        {"op": "put_function", "id": "await_set",
         "signature": "(self: &mut susp.Account, next: I64) -> I64",
         "canonical_body": "{ self.balance = next; next.await; next }",
         "provided_contract": local("loose")},
    ]), succeeds=False)
    assert await_case["code"] == "InvalidArguments", await_case
    assert "outside" in await_case["message"], await_case
    async_case = client.call("apply_change_set", apply_request(wid, revision, "async", [
        {"op": "put_contract", "id": "loose2", "rules": []},
        {"op": "put_function", "id": "async_set",
         "signature": "(self: &mut susp.Account, next: I64) -> I64",
         "canonical_body": "{ async { self.balance = next; }; next }",
         "provided_contract": local("loose2")},
    ]), succeeds=False)
    assert async_case["code"] == "InvalidArguments", async_case
    assert "outside" in async_case["message"], async_case
    # Both failed ChangeSets left the prior revision intact: the workspace
    # object still names the declarations revision.
    workspace_object = read_object(client, f"llmlang://workspace/{wid}")
    assert workspace_object["revision"] == revision, workspace_object


def check_composition(executable, root, python):
    """C06 acceptance: composition and observation checks — affected paths
    for embedded values, enclosing obligations, exposure tracking by
    callback / reference escape / shared publication, one affected-state
    analysis for field access and method calls, and the conservative
    suspension stance."""
    with server(executable, root / "composition", python) as client:
        check_bounds_callback_orders(client)
        check_disjoint_staging(client)
        check_enclosing_component_write(client)
        check_nested_footprint_evidence(client, root / "composition")
        check_alias_reference_escape(client)
        check_suspension_unsupported(client)


# ---------------------------------------------------------------------------
# C08: ordered parent subobjects (inheritance by composition)
# ---------------------------------------------------------------------------

def inheritance_declarations(package, child_rules):
    """The acceptance diamond: the contracted base D { id }, the marker base
    E { marker }, the parents B (d, e, b_extra) and C (d, c_extra), and the
    child (left, right, own) carrying the child contract over its inherited
    paths."""
    return [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "d_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "id", "type": "I64"}]}}], "compatibility": "static"},
         "rules": [state_rule("invariant",
                              "self.id >= 0 && self.id <= 1000000000",
                              "operation_exit")]},
        {"op": "put_state_contract", "id": "e_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "marker", "type": "I64"}]}}], "compatibility": "static"},
         "rules": [state_rule("invariant", "self.marker >= 0", "operation_exit")]},
        {"op": "put_state_contract", "id": "child_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "left.d.id", "type": "I64"},
             {"name": "left.e.marker", "type": "I64"},
             {"name": "right.d.id", "type": "I64"},
             {"name": "own", "type": "I64"}]}}],
             "compatibility": "static"},
         "rules": child_rules},
        {"op": "put_structure", "id": "base_d",
         "declaration": {"name": f"{package}.D",
                         "fields": [{"name": "id", "type": "I64"}],
                         "parents": [], "field_access": "open",
                         "copy_policy": "structural"},
         "contract_hash": local("d_contract"),
         "representation_requirements": {}},
        {"op": "bind_structure", "name": f"{package}.D", "structure": local("base_d"),
         "expected_structure": None},
        {"op": "put_structure", "id": "base_e",
         "declaration": {"name": f"{package}.E",
                         "fields": [{"name": "marker", "type": "I64"}],
                         "parents": [], "field_access": "open",
                         "copy_policy": "structural"},
         "contract_hash": local("e_contract"),
         "representation_requirements": {}},
        {"op": "bind_structure", "name": f"{package}.E", "structure": local("base_e"),
         "expected_structure": None},
        {"op": "put_structure", "id": "b",
         "declaration": {"name": f"{package}.B",
                         "fields": [{"name": "b_extra", "type": "I64"}],
                         "parents": [{"name": "d", "struct_impl_hash": local("base_d")},
                                     {"name": "e", "struct_impl_hash": local("base_e")}],
                         "field_access": "open", "copy_policy": "structural"},
         "representation_requirements": {}},
        {"op": "bind_structure", "name": f"{package}.B", "structure": local("b"),
         "expected_structure": None},
        {"op": "put_structure", "id": "c",
         "declaration": {"name": f"{package}.C",
                         "fields": [{"name": "c_extra", "type": "I64"}],
                         "parents": [{"name": "d", "struct_impl_hash": local("base_d")}],
                         "field_access": "open", "copy_policy": "structural"},
         "representation_requirements": {}},
        {"op": "bind_structure", "name": f"{package}.C", "structure": local("c"),
         "expected_structure": None},
        {"op": "put_structure", "id": "child",
         "declaration": {"name": f"{package}.Child",
                         "fields": [{"name": "own", "type": "I64"}],
                         "parents": [{"name": "left", "struct_impl_hash": local("b")},
                                     {"name": "right", "struct_impl_hash": local("c")}],
                         "field_access": "open", "copy_policy": "structural"},
         "contract_hash": local("child_contract"),
         "representation_requirements": {}},
        {"op": "bind_structure", "name": f"{package}.Child", "structure": local("child"),
         "expected_structure": None},
    ]


CHILD_FACTORY_BODY = """{
    let left = %s::B { d: %s::D { id: id }, e: %s::E { marker: marker }, b_extra: b_extra };
    let right = %s::C { d: %s::D { id: id }, c_extra: c_extra };
    %s::Child { left: left, right: right, own: own }
}"""


def check_inheritance_writers(client, package):
    """The positive acceptance case: qualified access reaches the two
    distinct base slots, a unique inherited name resolves unqualified, and a
    write to one base path proves both the base invariant and the affected
    child invariant. The obligation rows pair the writer with the base and
    child contracts. Returns the declaration identities and the writer batch."""
    workspace = client.call("create_package", {"name": package, "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "declarations",
        inheritance_declarations(package, [
            state_rule("invariant",
                       "self.left.d.id >= 0 && self.left.d.id <= 1000000000",
                       "operation_exit"),
            state_rule("invariant", "self.left.e.marker >= 0", "operation_exit"),
        ])))
    ids = declarations["identities"]
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "writers", [
        {"op": "put_contract", "id": "w_contract",
         "rules": [{"kind": "requires", "predicate": "v >= 0 && v <= 1000000000"}]},
        {"op": "put_contract", "id": "reader_contract", "rules": []},
        {"op": "put_contract", "id": "make_contract",
         "rules": [{"kind": "requires",
                    "predicate": "id >= 0 && id <= 1000000000 && marker >= 0"}]},
        {"op": "put_function", "id": "set_left",
         "signature": f"(self: &mut {package}.Child, v: I64) -> I64",
         "canonical_body": "{ self.left.d.id = v; v }",
         "provided_contract": local("w_contract")},
        {"op": "put_interface", "id": "set_left_api", "name": f"{package}.Child.set_left",
         "public_contract": local("w_contract")},
        {"op": "bind", "interface": local("set_left_api"),
         "implementation": local("set_left"), "expected_implementation": None},
        # A unique inherited name resolves without qualification.
        {"op": "put_function", "id": "get_marker",
         "signature": f"(self: &{package}.Child) -> I64",
         "canonical_body": "{ self.marker }",
         "provided_contract": local("reader_contract")},
        {"op": "put_interface", "id": "get_marker_api", "name": f"{package}.Child.get_marker",
         "public_contract": local("reader_contract")},
        {"op": "bind", "interface": local("get_marker_api"),
         "implementation": local("get_marker"), "expected_implementation": None},
        # The qualified cross-parent read proves the two base slots.
        {"op": "put_function", "id": "distance",
         "signature": f"(self: &{package}.Child) -> I64",
         "canonical_body": "{ self.right.d.id - self.left.d.id }",
         "provided_contract": local("reader_contract")},
        {"op": "put_interface", "id": "distance_api", "name": f"{package}.Child.distance",
         "public_contract": local("reader_contract")},
        {"op": "bind", "interface": local("distance_api"),
         "implementation": local("distance"), "expected_implementation": None},
        {"op": "put_function", "id": "make_child",
         "signature": ("(id: I64, marker: I64, b_extra: I64, c_extra: I64, own: I64)"
                       f" -> {package}.Child"),
         "canonical_body": CHILD_FACTORY_BODY % ((package,) * 6),
         "provided_contract": local("make_contract")},
        {"op": "put_interface", "id": "make_child_api", "name": f"{package}.Child.make",
         "public_contract": local("make_contract")},
        {"op": "bind", "interface": local("make_child_api"),
         "implementation": local("make_child"), "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert verification["report"]["ok"], verification
    assert verification["report"]["report"]["status"] == "VERIFIED", verification
    entries = {row["impl_hash"]: row["body"]
               for row in verification["report"]["report"]["state_checks"]["functions"]}
    assert entries[applied["identities"]["set_left"]] == "verified", entries
    assert entries[applied["identities"]["make_child"]] == "verified", entries
    return workspace, ids, applied


def check_inheritance_rejects(client, package):
    """The negative acceptance cases: ambiguous unqualified inherited names,
    implicit parent conversions, missing inherited method selection with the
    explicit projection as the control, redefined inherited fields and
    aliases, and unresolvable parent pins."""
    workspace = client.call("create_package", {"name": package, "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "declarations",
        inheritance_declarations(package, [
            state_rule("invariant",
                       "self.left.d.id >= 0 && self.left.d.id <= 1000000000",
                       "operation_exit"),
        ])))
    revision = declarations["revision"]
    ids = declarations["identities"]
    contract = {"op": "put_contract", "id": "case_contract", "rules": []}

    def rejected(key, operations, needle):
        error = client.call("apply_change_set", apply_request(wid, revision, key, operations),
                            succeeds=False)
        assert error["code"] in {"ValidationFailed", "InvalidArguments", "MissingReference"}, error
        assert needle in error["message"], (key, error)
        view = client.call("inspect_workspace", {"workspace_id": wid})
        assert view["revision"] == revision, (key, view)

    # An ambiguous inherited name requires the parent path.
    rejected("ambiguous-id", [
        contract,
        {"op": "put_function", "id": "get_id",
         "signature": f"(self: &{package}.Child) -> I64",
         "canonical_body": "{ self.id }",
         "provided_contract": local("case_contract")},
    ], "matches several parent paths")
    # No inherited method selection: bind the parent's operation first, then
    # show the child cannot select it while the explicit parent projection
    # can.
    applied_look = client.call("apply_change_set", apply_request(wid, revision, "base-op", [
        contract,
        {"op": "put_function", "id": "look_base",
         "signature": f"(self: &{package}.D) -> I64",
         "canonical_body": "{ self.id }",
         "provided_contract": local("case_contract")},
        {"op": "put_interface", "id": "look_api", "name": f"{package}.D.look",
         "public_contract": local("case_contract")},
        {"op": "bind", "interface": local("look_api"),
         "implementation": local("look_base"), "expected_implementation": None},
        {"op": "put_interface", "id": "peek_api", "name": f"{package}.D.peek",
         "public_contract": local("case_contract")},
        {"op": "bind", "interface": local("peek_api"),
         "implementation": local("look_base"), "expected_implementation": None},
    ]))
    assert applied_look["revision"] == revision + 1, applied_look
    revision = applied_look["revision"]
    rejected("inherited-method", [
        {"op": "put_function", "id": "via_child",
         "signature": f"(c: &{package}.Child) -> I64",
         "canonical_body": "{ c.look() }",
         "provided_contract": applied_look["identities"]["case_contract"]},
    ], "has no selected operation")
    applied = client.call("apply_change_set", apply_request(wid, revision, "projection", [
        {"op": "put_contract", "id": "peek_contract", "rules": []},
        {"op": "put_function", "id": "via_projection",
         "signature": f"(c: &{package}.Child) -> I64",
         "canonical_body": "{ c.left.d.look() }",
         "provided_contract": local("peek_contract")},
        {"op": "put_interface", "id": "proj_api", "name": f"{package}.Child.peek",
         "public_contract": local("peek_contract")},
        {"op": "bind", "interface": local("proj_api"),
         "implementation": local("via_projection"), "expected_implementation": None},
    ]))
    assert applied["revision"] == revision + 1, applied
    revision = applied["revision"]
    peek_api = applied["identities"]["proj_api"]
    peek_contract = applied["identities"]["peek_contract"]
    # An implicit parent conversion: the by-value spelling fails on the
    # borrow shape, the borrow spelling on the exact revision.
    rejected("conversion-by-value", [
        {"op": "put_function", "id": "convert_value",
         "signature": f"(c: {package}.Child) -> I64",
         "canonical_body": "{ %s::D::peek(c) }" % package,
         "provided_contract": peek_contract},
        {"op": "put_interface", "id": "convert_api", "name": f"{package}.Child.convert",
         "public_contract": peek_contract},
        {"op": "bind", "interface": local("convert_api"),
         "implementation": local("convert_value"), "expected_implementation": None},
    ], "takes a shared borrow")
    rejected("conversion-by-borrow", [
        {"op": "put_function", "id": "convert_borrow",
         "signature": f"(c: {package}.Child) -> I64",
         "canonical_body": "{ %s::D::peek(&c) }" % package,
         "provided_contract": peek_contract},
    ], "another structure revision")
    # An own field or alias that redefines an inherited member name.
    rejected("redefined-field", [
        {"op": "put_structure", "id": "redef",
         "declaration": {"name": f"{package}.Redefines",
                         "fields": [{"name": "own", "type": "I64"},
                                    {"name": "id", "type": "I64"}],
                         "parents": [{"name": "left", "struct_impl_hash": ids["b"]},
                                     {"name": "right", "struct_impl_hash": ids["c"]}],
                         "field_access": "open", "copy_policy": "structural"},
         "representation_requirements": {}},
    ], "redefines an inherited field")
    rejected("redefined-alias", [
        {"op": "put_structure", "id": "alias_clash",
         "declaration": {"name": f"{package}.AliasClash",
                         "fields": [{"name": "own", "type": "I64"}],
                         "parents": [{"name": "left", "struct_impl_hash": ids["b"]},
                                     {"name": "right", "struct_impl_hash": ids["c"]},
                                     {"name": "d", "struct_impl_hash": ids["base_d"]}],
                         "field_access": "open", "copy_policy": "structural"},
         "representation_requirements": {}},
    ], "redefines an inherited member name")
    # An unresolvable parent pin: staging also makes a by-value cycle
    # impossible (every reference resolves to an earlier revision).
    rejected("orphan-pin", [
        {"op": "put_structure", "id": "orphan",
         "declaration": {"name": f"{package}.Orphan", "fields": [],
                         "parents": [{"name": "base",
                                      "struct_impl_hash": "sha256:" + "e" * 64}],
                         "field_access": "open", "copy_policy": "structural"},
         "representation_requirements": {}},
    ], "does not resolve")


def check_inheritance_incompatible_rule(client, package):
    """An incompatible inherited rule: the child demands the shared base
    slot negative while the base invariant demands nonnegative — the factory
    fails verification with a confirmed counterexample and blocks commit."""
    workspace = client.call("create_package", {"name": package, "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    child_rules = [state_rule("invariant", "self.left.d.id < 0", "operation_exit")]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "declarations",
        inheritance_declarations(package, child_rules)))
    applied = client.call("apply_change_set",
                          apply_request(wid, declarations["revision"], "factory", [
        {"op": "put_contract", "id": "mk",
         "rules": [{"kind": "requires",
                    "predicate": "id >= 0 && id <= 1000000000"}]},
        {"op": "put_function", "id": "make_child",
         "signature": ("(id: I64, marker: I64, b_extra: I64, c_extra: I64, own: I64)"
                       f" -> {package}.Child"),
         "canonical_body": CHILD_FACTORY_BODY % ((package,) * 6),
         "provided_contract": local("mk")},
        {"op": "put_interface", "id": "mk_api", "name": f"{package}.Child.make",
         "public_contract": local("mk")},
        {"op": "bind", "interface": local("mk_api"),
         "implementation": local("make_child"), "expected_implementation": None},
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert not verification["report"]["ok"], verification
    assert verification["report"]["report"]["status"] == "REJECTED", verification
    child_contract = declarations["identities"]["child_contract"]
    failure = next(row for row in verification["failures"]
                   if row["kind"] == "state-invariant"
                   and row["contract"]["contract_hash"] == child_contract)
    assert failure["evidence"]["boundary"] == "operation_exit", failure
    assert failure["evidence"]["status"] == "confirmed-contract", failure
    assert failure["affected"] == ["self.left.d.id"], failure
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def check_inheritance_restricted_projection(client, state):
    """An inherited path enforces the restricted representation of every
    declaration along it: a parent pin into another package's owner-restricted
    base grants the client package no projection."""
    vault = client.call("create_package", {"name": "vault", "language_version": "1.5.8.0.0"})
    vault_id = vault["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(vault_id, 0, "declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_structure", "id": "restricted",
         "declaration": {"name": "vault.Secret",
                         "fields": [{"name": "code", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "representation_requirements": {}},
        {"op": "bind_structure", "name": "vault.Secret", "structure": local("restricted"),
         "expected_structure": None},
    ]))
    writers = client.call("apply_change_set",
                          apply_request(vault_id, declarations["revision"], "writers", [
        {"op": "put_contract", "id": "fn_contract", "rules": []},
        {"op": "put_function", "id": "mint",
         "signature": "(code: I64) -> vault.Secret",
         "canonical_body": "{ vault::Secret { code: code } }",
         "provided_contract": local("fn_contract")},
        {"op": "put_interface", "id": "mint_api", "name": "vault.mint",
         "public_contract": local("fn_contract")},
        {"op": "bind", "interface": local("mint_api"),
         "implementation": local("mint"), "expected_implementation": None},
    ]))
    committed = client.call("commit_workspace", scope(vault, writers["revision"]))
    workspace = client.call("create_package", {"name": "holder", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    pinned = client.call("apply_change_set", apply_request(wid, 0, "pin", [
        {"op": "pin_dependency", "name": "vault", "expected_snapshot_id": None,
         "snapshot_id": committed["snapshot_id"]},
    ]))
    revision = pinned["revision"]
    stored = json.loads((state / "state.json").read_bytes())
    vault_tables = stored["workspaces"][vault_id]["program"]["tables"]
    secret_hash = next(key for key, row in vault_tables["structures"].items()
                       if row["canonical_declaration"]["name"] == "vault.Secret")
    error = client.call("apply_change_set", apply_request(wid, revision, "holder", [
        {"op": "put_contract", "id": "case_contract", "rules": []},
        {"op": "put_structure", "id": "holder_box",
         "declaration": {"name": "holder.Box",
                         "fields": [{"name": "own", "type": "I64"}],
                         "parents": [{"name": "base", "struct_impl_hash": secret_hash}],
                         "field_access": "open", "copy_policy": "structural"},
         "representation_requirements": {}},
        {"op": "bind_structure", "name": "holder.Box", "structure": local("holder_box"),
         "expected_structure": None},
        {"op": "put_function", "id": "peek",
         "signature": "(b: &holder.Box) -> I64",
         "canonical_body": "{ b.base.code }",
         "provided_contract": local("case_contract")},
    ]), succeeds=False)
    # Fail-closed either way: the external package's authoring closure cannot
    # stage the foreign parent pin at all, and where it can, the projection
    # along the inherited path still requires the declaring package.
    assert ("does not resolve in the authoring closure" in error["message"]
            or "requires the declaring package" in error["message"]), error


def check_inheritance(executable, root, python):
    """C08 acceptance: ordered parent subobjects — the diamond's distinct
    base slots with qualified and unique-unqualified member access, base
    path mutation proving the affected child invariant, and the negative
    surface (ambiguous names, implicit conversions, inherited method
    selection, redefinitions, unresolvable pins, incompatible inherited
    rules, restricted projections along inherited paths)."""
    state = root / "inheritance"
    with server(executable, state, python) as client:
        workspace, ids, applied = check_inheritance_writers(client, "mid")
        stored = json.loads((state / "state.json").read_bytes())
        tables = stored["workspaces"][workspace["workspace_id"]]["program"]["tables"]
        rows = {key: row for key, row in tables["verification_obligations"].items()
                if row["kind"] == "state_contract"}
        writer_rows = {row["public_contract_hash"]
                       for row in rows.values()
                       if row["caller_impl_hash"] == applied["identities"]["set_left"]}
        assert writer_rows == {ids["d_contract"], ids["child_contract"]}, writer_rows
        check_inheritance_rejects(client, "midneg")
        check_inheritance_incompatible_rule(client, "clash")
        check_inheritance_restricted_projection(client, state)


# ---------------------------------------------------------------------------
# C07: managed regions and all-or-nothing publication
# ---------------------------------------------------------------------------

def region_declarations(package="ledger"):
    """The structures, their contracts, and the region's domain contract."""
    return [
    {"op": "set_version", "version": "1", "expected_version": None},
    {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
     "state_signature": state_signature(),
     "rules": [state_rule("invariant",
                          "self.balance >= 0 && self.balance <= 1000000000",
                          "operation_exit")]},
    {"op": "put_state_contract", "id": "journal_contract", "kind": "structure",
     "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
         {"name": "count", "type": "I64"}, {"name": "last", "type": "I64"}]}}],
          "compatibility": "static"},
     "rules": [state_rule("invariant",
                          "self.count >= 0 && self.count <= 2000000000",
                          "operation_exit")]},
    # The domain contract of the managed region: roles map to same-named
    # members of the aggregate, and every rule discharges at the managed
    # publication. The sum check adds two balances capped at 1e9 each, so
    # the contract arithmetic (2e9) cannot overflow its verification
    # representation, and the journal transition pins exactly one new
    # entry per publication.
    {"op": "put_state_contract", "id": "ledger_contract", "kind": "domain",
     "state_signature": {"roles": [
         {"name": "source", "shape": {"struct_impl_hash": local("account")}},
         {"name": "destination", "shape": {"struct_impl_hash": local("account")}},
         {"name": "journal", "shape": {"struct_impl_hash": local("journal")}}],
          "compatibility": "static"},
     "rules": [
         state_rule("invariant",
                    "source.balance >= 0 && destination.balance >= 0",
                    "transaction_commit"),
         state_rule("invariant",
                    "source.balance <= 1000000000 && destination.balance <= 1000000000",
                    "transaction_commit"),
         state_rule("transition",
                    "after.source.balance + after.destination.balance"
                    " == before.source.balance + before.destination.balance",
                    "transaction_commit"),
         state_rule("transition",
                    "after.journal.count == before.journal.count + 1",
                    "transaction_commit"),
     ]},
    {"op": "put_structure", "id": "account",
     "declaration": {"name": f"{package}.Account",
                     "fields": [{"name": "balance", "type": "I64"}],
                     "parents": [], "field_access": "owner",
                     "copy_policy": "structural"},
     "contract_hash": local("account_contract"), "representation_requirements": {}},
    {"op": "put_structure", "id": "journal",
     "declaration": {"name": f"{package}.Journal",
                     "fields": [{"name": "count", "type": "I64"},
                                {"name": "last", "type": "I64"}],
                     "parents": [], "field_access": "owner",
                     "copy_policy": "structural"},
     "contract_hash": local("journal_contract"), "representation_requirements": {}},
    {"op": "put_structure", "id": "ledger",
     "declaration": {"name": f"{package}.Ledger",
                     "fields": [
                         {"name": "source", "type": {"struct_impl_hash": local("account")}},
                         {"name": "destination", "type": {"struct_impl_hash": local("account")}},
                         {"name": "journal", "type": {"struct_impl_hash": local("journal")}}],
                      "parents": [], "field_access": "owner",
                      "copy_policy": "structural"},
     "representation_requirements": {}},
    {"op": "bind_structure", "name": f"{package}.Account", "structure": local("account"),
     "expected_structure": None},
    {"op": "bind_structure", "name": f"{package}.Journal", "structure": local("journal"),
     "expected_structure": None},
    {"op": "bind_structure", "name": f"{package}.Ledger", "structure": local("ledger"),
     "expected_structure": None},
    ]


REGION_DECLARATIONS = region_declarations()


def region_operation(op_id, signature, body, structure="Ledger", rules=None,
                     package="ledger"):
    """A managed-region operation bound under the qualified operation name."""
    return [
        {"op": "put_contract", "id": f"{op_id}_contract", "rules": rules or []},
        {"op": "put_function", "id": op_id, "signature": signature,
         "canonical_body": body, "provided_contract": local(f"{op_id}_contract")},
        {"op": "put_interface", "id": f"{op_id}_api",
         "name": f"{package}.{structure}.{op_id}",
         "public_contract": local(f"{op_id}_contract")},
        {"op": "bind", "interface": local(f"{op_id}_api"),
         "implementation": local(op_id), "expected_implementation": None},
    ]


def region_factories(package="ledger"):
    """The construction factories and the admission of the region."""
    return [
        *region_operation("make_account", f"(amount: I64) -> {package}.Account",
                          f"{{ {package}::Account {{ balance: amount }} }}",
                          structure="Account", package=package,
                          rules=[{"kind": "requires",
                                  "predicate": "amount >= 0 && amount <= 1000000000"}]),
        *region_operation("make_journal", f"(count: I64) -> {package}.Journal",
                          f"{{ {package}::Journal {{ count: count, last: 0 }} }}",
                          structure="Journal", package=package,
                          rules=[{"kind": "requires",
                                  "predicate": "count >= 0 && count <= 1000000000"}]),
        # Admission: takes ownership of the initial values, validates the
        # role mapping, establishes the initial domain rules, and returns
        # the handle.
        *region_operation(
            "open",
            f"(source: {package}.Account, destination: {package}.Account,"
            f" journal: {package}.Journal) -> {package}.Ledger",
            f"{{ region_admit({package}::Ledger {{ source: source, destination: destination,"
            f" journal: journal }}) }}", package=package),
    ]


REGION_FACTORIES = region_factories()


def region_snapshot(package="ledger"):
    """The bounded read view: a shared borrow observes exactly one
    published version."""
    return region_operation(
        "snapshot", f"(self: &{package}.Ledger) -> I64",
        "{ self.source.balance + self.destination.balance + self.journal.count }",
        package=package)


REGION_SNAPSHOT = region_snapshot()


def region_transfer(package="ledger"):
    """The managed update of the acceptance fixture: stage a candidate of
    the admitted state, apply the writes, take the two barrier reads, and
    publish as one version when the guard admits the outcome."""
    return region_operation(
    "transfer", f"(self: &mut {package}.Ledger, amount: I64) -> I64",
    """{
    region_lock(self);
    let mut candidate = region_admit(ledger::Ledger {
        source: self.source,
        destination: self.destination,
        journal: self.journal,
    });
    candidate.source.balance = candidate.source.balance - amount;
    candidate.destination.balance = candidate.destination.balance + amount;
    candidate.journal.count = candidate.journal.count + 1;
    candidate.journal.last = amount;
    self.snapshot();
    if amount > 0 && amount <= self.source.balance
        && self.destination.balance <= 1000000000 - amount
        && self.journal.count <= 1999999999 {
        region_publish(self, candidate);
    }
    self.snapshot();
    region_unlock(self);
    return 0;
}""".replace("ledger::", f"{package}::"),
    package=package,
    rules=[{"kind": "requires", "predicate": "amount >= 0 && amount <= 1000000000"}])


def workspace_with_regions(client, name):
    """One fresh package: the declarations and structure bindings in the
    first batch (authored catalog names resolve against the batch's
    selected version), then the factories once the names are selected."""
    workspace = client.call("create_package", {"name": name, "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, f"{name}-declarations",
                                                                 region_declarations(name)))
    factories = client.call("apply_change_set", apply_request(wid, declarations["revision"],
                                                              f"{name}-factories",
                                                              region_factories(name)))
    return workspace, declarations, factories


def check_managed_transfer(client, state_dir):
    """C07 acceptance, success path: from balances 9 and 4, transferring 3
    publishes balances 6 and 7 with one new journal entry, and readers see
    either the complete old state or the complete new one. The update's
    bounded views (the barrier reads before and after the publication)
    observe the published version, whose rules hold through the whole
    scope: before the publication by frame (the candidate is independent
    backing), after it by the atomic publication asserts. Admission and the
    scoped reader verify too, and the report carries the ASSUMED contracts
    of the runtime synchronization primitive."""
    workspace, declarations, factories = workspace_with_regions(client, "ledger")
    wid = workspace["workspace_id"]
    applied = client.call("apply_change_set", apply_request(wid, factories["revision"],
                                                            "ledger-writers", [
        *region_snapshot("ledger"), *region_transfer("ledger"),
    ]))
    revision = applied["revision"]
    for name in ("account_contract", "journal_contract", "ledger_contract",
                 "account", "journal", "ledger"):
        assert name in declarations["identities"], (name, declarations)
    for name in ("open", "make_account", "make_journal"):
        assert name in factories["identities"], (name, factories)
    verification = client.call("verify_workspace", scope(workspace, revision))
    assert verification["report"]["ok"], verification
    report = verification["report"]["report"]
    # The state contour verifies; the whole-package status names the
    # documented ASSUMED boundary of the runtime mutex (ADR-040 style).
    assert report["status"] in ("VERIFIED", "PARTIALLY_VERIFIED"), report
    state_checks = report["state_checks"]
    assert state_checks["status"] == "VERIFIED", state_checks
    functions = {row["impl_hash"]: row for row in state_checks["functions"]}
    for name in ("open", "make_account", "make_journal", "transfer"):
        expected = (factories if name in ("open", "make_account", "make_journal")
                    else applied)["identities"][name]
        assert functions.get(expected), (name, state_checks)
    probes = {row["compatibility"]: row["status"] for row in state_checks["compatibility"]}
    assert probes == {declarations["identities"]["account_contract"]: "compatible",
                      declarations["identities"]["journal_contract"]: "compatible",
                      declarations["identities"]["ledger_contract"]: "compatible"}, probes
    # The runtime synchronization primitive stays a declared boundary: the
    # transfer carries the documented ASSUMED contract row.
    rows = [row for row in report["primitive_boundaries"]
            if row["kind"] == "region_primitive"]
    assert {row["implementation_hash"] for row in rows} == {
        factories["identities"]["open"],
        applied["identities"]["transfer"],
    }, rows
    transfer_row, = (row for row in rows
                     if row["implementation_hash"] == applied["identities"]["transfer"])
    assert transfer_row["status"] == "ASSUMED", transfer_row
    assert transfer_row["primitive"] == ["region_admit", "region_lock",
                                         "region_publish", "region_unlock"], transfer_row
    assert transfer_row["primitive_contract"]["region_publish"]["outcome"] \
        == "AtomicPublication", transfer_row
    # The obligation rows follow the region mapping: the domain rules are
    # due for the update and the admission (the aggregate construction).
    stored = json.loads((state_dir / "state.json").read_bytes())
    rows = state_obligations(stored, wid)
    domain_rows = [row for row in rows.values()
                   if row["public_contract_hash"]
                   == declarations["identities"]["ledger_contract"]]
    by_caller = {row["caller_impl_hash"] for row in domain_rows}
    assert applied["identities"]["transfer"] in by_caller, domain_rows
    assert factories["identities"]["open"] in by_caller, domain_rows
    assert {row["struct_impl_hash"] for row in domain_rows} <= {
        declarations["identities"]["account"],
        declarations["identities"]["journal"],
        declarations["identities"]["ledger"],
    }, domain_rows
    committed = client.call("commit_workspace", scope(workspace, revision))
    assert committed["snapshot_id"], committed


def check_insufficient_funds(client):
    """C07 acceptance, reject: an update that debits without the guard
    publishes a negative balance; the transaction_commit invariant of the
    domain rejects the publication with a confirmed witness at the honest
    boundary."""
    workspace, declarations, factories = workspace_with_regions(client, "deficit")
    snapshot = region_snapshot("deficit")
    wid = workspace["workspace_id"]
    applied = client.call("apply_change_set", apply_request(wid, factories["revision"],
                                                            "deficit-writers", [
        *snapshot,
        *region_operation(
            "transfer", "(self: &mut deficit.Ledger, amount: I64) -> I64",
            """{
    region_lock(self);
    let mut candidate = region_admit(deficit::Ledger {
        source: self.source,
        destination: self.destination,
        journal: self.journal,
    });
    candidate.source.balance = candidate.source.balance - amount;
    candidate.destination.balance = candidate.destination.balance + amount;
    candidate.journal.count = candidate.journal.count + 1;
    candidate.journal.last = amount;
    if amount <= 999999999 && self.journal.count <= 1999999999 {
        region_publish(self, candidate);
    }
    region_unlock(self);
    return 0;
}""",
            rules=[{"kind": "requires", "predicate": "amount >= 0 && amount <= 999999999"}],
            package="deficit"),
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    report = verification["report"]
    assert not report["ok"], verification
    assert report["report"]["status"] == "REJECTED", verification
    failures = verification["failures"]
    assert failures, verification
    floor = "source.balance >= 0 && destination.balance >= 0"
    cap = "source.balance <= 1000000000 && destination.balance <= 1000000000"
    for failure in failures:
        assert failure["kind"] == "state-invariant", failure
        assert failure["boundary"] == "transaction_commit", failure
        assert failure["contract"]["contract_hash"] \
            == declarations["identities"]["ledger_contract"], failure
        assert failure["rule"]["predicate"] in (floor, cap), failure
        assert failure["evidence"]["status"] == "confirmed-contract", failure
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def check_credit_overflow(client):
    """C07 acceptance, reject: a credit without the cap guard overflows the
    admitted range at the publication."""
    workspace, declarations, factories = workspace_with_regions(client, "spill")
    snapshot = region_snapshot("spill")
    wid = workspace["workspace_id"]
    applied = client.call("apply_change_set", apply_request(wid, factories["revision"],
                                                            "spill-writers", [
        *snapshot,
        *region_operation(
            "transfer", "(self: &mut spill.Ledger, amount: I64) -> I64",
            """{
    region_lock(self);
    let mut candidate = region_admit(spill::Ledger {
        source: self.source,
        destination: self.destination,
        journal: self.journal,
    });
    if amount > 0 && amount <= self.source.balance
        && self.journal.count <= 1999999999 {
        candidate.source.balance = candidate.source.balance - amount;
        candidate.destination.balance = candidate.destination.balance + amount;
        candidate.journal.count = candidate.journal.count + 1;
        candidate.journal.last = amount;
        region_publish(self, candidate);
    }
    region_unlock(self);
    return 0;
}""",
            rules=[{"kind": "requires", "predicate": "amount >= 0 && amount <= 1000000000"}],
            package="spill"),
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    report = verification["report"]
    assert not report["ok"], verification
    assert report["report"]["status"] == "REJECTED", verification
    failure, = verification["failures"]
    assert failure["kind"] == "state-invariant", failure
    assert failure["boundary"] == "transaction_commit", failure
    assert failure["rule"]["predicate"] \
        == "source.balance <= 1000000000 && destination.balance <= 1000000000", failure
    witness = failure["evidence"]
    assert witness["status"] == "confirmed-contract", failure
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def check_journal_failure(client):
    """C07 acceptance, all-or-nothing: the injected journal failure after
    both candidate writes cannot publish. The journal transition is part of
    the same transaction_commit boundary, so the candidate that skipped the
    journal write is rejected as one version, and the witness carries the
    old balances and the old journal together — the publication preserves
    the prior version as a whole."""
    workspace, declarations, factories = workspace_with_regions(client, "noplay")
    snapshot = region_snapshot("noplay")
    wid = workspace["workspace_id"]
    applied = client.call("apply_change_set", apply_request(wid, factories["revision"],
                                                            "noplay-writers", [
        *snapshot,
        *region_operation(
            "transfer", "(self: &mut noplay.Ledger, amount: I64) -> I64",
            """{
    region_lock(self);
    let mut candidate = region_admit(noplay::Ledger {
        source: self.source,
        destination: self.destination,
        journal: self.journal,
    });
    candidate.source.balance = candidate.source.balance - amount;
    candidate.destination.balance = candidate.destination.balance + amount;
    if amount > 0 && amount <= self.source.balance
        && self.destination.balance <= 1000000000 - amount {
        region_publish(self, candidate);
    }
    region_unlock(self);
    return 0;
}""",
            rules=[{"kind": "requires", "predicate": "amount >= 0 && amount <= 1000000000"}],
            package="noplay"),
    ]))
    revision = applied["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    report = verification["report"]
    assert not report["ok"], verification
    assert report["report"]["status"] == "REJECTED", verification
    failure, = verification["failures"]
    assert failure["kind"] == "state-transition", failure
    assert failure["boundary"] == "transaction_commit", failure
    assert failure["rule"]["predicate"] \
        == "after.journal.count == before.journal.count + 1", failure
    witness = failure["evidence"]
    assert witness["status"] == "confirmed-contract", failure
    # The counterexample stages the moved balances against the old
    # journal — the version the publication would have mixed — and the
    # journal transition refuses it as one version: the prior version,
    # old balances and old journal together, is what remains observable.
    assert witness["before"]["journal.count"] == witness["after"]["journal.count"], failure
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def check_invalid_role_mapping(client):
    """C07 acceptance, reject: admission validates the role mapping — a
    member carrying the wrong revision under a role's name is an invalid
    mapping, and an aggregate no domain contract maps admits nothing (raw
    access without an admitted contract)."""
    workspace = client.call("create_package", {"name": "misfit", "language_version": "1.5.8.0.0"})
    wid = workspace["workspace_id"]
    declarations = client.call("apply_change_set", apply_request(wid, 0, "misfit-declarations", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
         "state_signature": state_signature(),
         "rules": [state_rule("invariant", "self.balance >= 0", "operation_exit")]},
        {"op": "put_state_contract", "id": "ledger_contract", "kind": "domain",
         "state_signature": {"roles": [
             {"name": "source", "shape": {"struct_impl_hash": local("account")}},
             {"name": "destination", "shape": {"struct_impl_hash": local("account")}},
             {"name": "journal", "shape": {"struct_impl_hash": local("account")}}],
              "compatibility": "static"},
         "rules": [state_rule("invariant", "source.balance >= 0",
                              "transaction_commit")]},
        {"op": "put_structure", "id": "account",
         "declaration": {"name": "misfit.Account",
                         "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("account_contract"), "representation_requirements": {}},
        {"op": "put_structure", "id": "journal_like",
         "declaration": {"name": "misfit.JournalLike",
                         "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "representation_requirements": {}},
        # The near-miss aggregate: the `journal` member carries another
        # revision than the role pins.
        {"op": "put_structure", "id": "misfit_ledger",
         "declaration": {"name": "misfit.Ledger",
                         "fields": [
                             {"name": "source", "type": {"struct_impl_hash": local("account")}},
                             {"name": "destination", "type": {"struct_impl_hash": local("account")}},
                             {"name": "journal", "type": {"struct_impl_hash": local("journal_like")}}],
                          "parents": [], "field_access": "owner",
                          "copy_policy": "structural"},
         "representation_requirements": {}},
        {"op": "bind_structure", "name": "misfit.Account", "structure": local("account"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "misfit.JournalLike", "structure": local("journal_like"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "misfit.Ledger", "structure": local("misfit_ledger"),
         "expected_structure": None},
    ]))
    revision = declarations["revision"]
    mapping = client.call("apply_change_set", apply_request(wid, revision, "mapping", [
        *region_operation(
            "open",
            "(source: misfit.Account, destination: misfit.Account,"
            " journal: misfit.JournalLike) -> misfit.Ledger",
            "{ region_admit(misfit::Ledger { source: source, destination: destination,"
            " journal: journal }) }", structure="Ledger", package="misfit"),
    ]), succeeds=False)
    assert mapping["code"] in {"ValidationFailed", "InvalidArguments"}, mapping
    assert "invalid role mapping" in mapping["message"], mapping

    # A lookalike aggregate whose members carry no role names admits
    # nothing: raw access without an admitted contract is rejected.
    account = declarations["identities"]["account"]
    reference = {"struct_impl_hash": account}
    bare = client.call("apply_change_set", apply_request(wid, revision, "bare", [
        {"op": "put_structure", "id": "bare_ledger",
         "declaration": {"name": "misfit.Bare",
                         "fields": [
                             {"name": "left", "type": reference},
                             {"name": "mid", "type": reference},
                             {"name": "right", "type": reference}],
                          "parents": [], "field_access": "owner",
                          "copy_policy": "structural"},
         "representation_requirements": {}},
        {"op": "bind_structure", "name": "misfit.Bare", "structure": local("bare_ledger"),
         "expected_structure": None},
    ]))
    revision = bare["revision"]
    unadmitted = client.call("apply_change_set", apply_request(wid, revision, "unadmitted", [
        *region_operation(
            "open_bare",
            "(left: misfit.Account, mid: misfit.Account,"
            " right: misfit.Account) -> misfit.Bare",
            "{ region_admit(misfit::Bare { left: left, mid: mid,"
            " right: right }) }", structure="Bare", package="misfit"),
    ]), succeeds=False)
    assert unadmitted["code"] in {"ValidationFailed", "InvalidArguments"}, unadmitted
    assert "not an admitted managed region" in unadmitted["message"], unadmitted
    # A plain literal of an admitted aggregate bypasses no admission either.
    workspace, _, factories = workspace_with_regions(client, "plainbuild")
    pwid = workspace["workspace_id"]
    plain = client.call("apply_change_set", apply_request(pwid, factories["revision"],
                                                         "plain", [
        *region_operation(
            "open_plain",
            "(source: plainbuild.Account, destination: plainbuild.Account,"
            " journal: plainbuild.Journal) -> plainbuild.Ledger",
            "{ plainbuild::Ledger { source: source, destination: destination,"
            " journal: journal } }", package="plainbuild"),
    ]))
    revision = plain["revision"]
    verification = client.call("verify_workspace", scope(workspace, revision))
    report = verification["report"]
    assert not report["ok"], verification
    entries = report["report"].get("unsupported", [])
    assert any("region_admit" in str(entry.get("reason", "")) for entry in entries), \
        (verification, entries)
    blocked = client.call("commit_workspace", scope(workspace, revision), succeeds=False)
    assert blocked["code"] == "VerificationFailed", blocked


def check_transaction_discipline(client):
    """C07 acceptance, rejects: nested and overlapping transactions, a
    view escaping its callback, a suspension with a tentative reference,
    and a raw write outside the update protocol. Authoring rejections
    leave the revision intact; the managed-protocol cases block
    publication with the exact unsupported proof."""
    workspace, _, factories = workspace_with_regions(client, "reentry")
    wid = workspace["workspace_id"]
    applied = client.call("apply_change_set", apply_request(wid, factories["revision"],
                                                            "reentry-writers", [
        *region_snapshot("reentry"), *region_transfer("reentry"),
    ]))
    revision = applied["revision"]
    # Authoring rejections (the ownership core and the record fragment).
    authoring_cases = {
        # Overlapping transactions: a second lock while one is open.
        "overlapping": (
            region_operation(
                "twice", "(self: &mut reentry.Ledger) -> I64",
                """{
    region_lock(self);
    region_lock(self);
    region_unlock(self);
    region_unlock(self);
    return 0;
}""", package="reentry"),
            "regions never overlap",
        ),
        # The region handle itself escapes its open scope: an exclusive
        # receiver cannot move.
        "handle-escape": (
            region_operation(
                "steal", "(self: &mut reentry.Ledger) -> reentry.Ledger",
                """{
    region_lock(self);
    return self;
}""", package="reentry"),
            "cannot move the borrowed place",
        ),
        # Suspension with a tentative reference: this edition has no
        # suspension mechanism, and a lock or a tentative candidate would
        # not cross one (the C06 conservative stance).
        "suspension": (
            region_operation(
                "suspend", "(self: &mut reentry.Ledger, amount: I64) -> I64",
                """{
    region_lock(self);
    let mut candidate = region_admit(reentry::Ledger {
        source: self.source,
        destination: self.destination,
        journal: self.journal,
    });
    candidate.source.balance = candidate.source.balance - amount;
    candidate.await;
    region_unlock(self);
    return 0;
}""", package="reentry"),
            # The await form leaves the fragment; either fragment checker
            # names the rejection.
            "outside",
        ),
    }
    for label, (operations, expected) in authoring_cases.items():
        result = client.call("apply_change_set",
                             apply_request(wid, revision, label, operations),
                             succeeds=False)
        assert result["code"] in {"ValidationFailed", "InvalidArguments"}, (label, result)
        assert expected in result["message"], (label, result)
        view = client.call("inspect_workspace", {"workspace_id": wid})
        assert view["revision"] == revision, (label, view)
    # Managed-protocol rejections: the callable lowers into the state
    # program, the discipline rejects the proof, and the unsupported
    # required obligation blocks publication.
    protocol_cases = {
        # Nested entry: the open scope calls an update protocol of its
        # own. The exclusive receiver of that protocol is itself refused
        # (the locked region is shared read-only during its update), and
        # either rejection names the violated discipline.
        "nested-entry": (
            region_operation(
                "flow", "(self: &mut reentry.Ledger, amount: I64) -> I64",
                """{
    region_lock(self);
    self.transfer(amount);
    region_unlock(self);
    return 0;
}""", package="reentry"),
            ("nested managed transaction entry",
             "not handed out for mutation"),
        ),
        # A view escaping its callback: the tentative candidate is
        # returned out of the update scope. Returning it after the scope
        # closed names the destruction; returning it inside would name the
        # escape — either way the tentative reference cannot leave.
        "candidate-escape": (
            region_operation(
                "leak", "(self: &mut reentry.Ledger, amount: I64) -> reentry.Ledger",
                """{
    region_lock(self);
    let mut candidate = region_admit(reentry::Ledger {
        source: self.source,
        destination: self.destination,
        journal: self.journal,
    });
    region_unlock(self);
    return candidate;
}""", package="reentry"),
            ("escapes its update scope",
             "use after destruction: the staged candidate"),
        ),
        # A raw write to the published place inside a scope: the update
        # writes only its staged candidate.
        "raw-write": (
            region_operation(
                "raw", "(self: &mut reentry.Ledger) -> I64",
                """{
    region_lock(self);
    self.source.balance = 5;
    region_unlock(self);
    return self.source.balance;
}""", package="reentry"),
            "uses the update protocol",
        ),
        # The same raw write outside any scope.
        "raw-write-unscoped": (
            region_operation(
                "raw2", "(self: &mut reentry.Ledger) -> I64",
                "{ self.source.balance = 5; self.source.balance }",
                package="reentry"),
            "uses the update protocol",
        ),
    }
    for label, (operations, expected) in protocol_cases.items():
        # These cases may reject at authoring or author and block the
        # proof; either way the protocol discipline rejects the callable.
        raw = client.client.call_tool("apply_change_set",
                                      apply_request(wid, revision, label, operations))
        expected_messages = expected if isinstance(expected, tuple) else (expected,)
        if raw.get("isError", False):
            error = json.loads(raw["content"][0]["text"])
            assert error["code"] in {"ValidationFailed", "InvalidArguments"}, \
                (label, error)
            assert any(expected in error["message"] for expected in expected_messages), \
                (label, error)
            view = client.call("inspect_workspace", {"workspace_id": wid})
            assert view["revision"] == revision, (label, view)
            continue
        applied_case = raw["structuredContent"]
        rejected_revision = applied_case["revision"]
        revision = rejected_revision
        verification = client.call("verify_workspace", scope(workspace, rejected_revision))
        report = verification["report"]
        assert not report["ok"], (label, verification)
        entries = report["report"].get("unsupported", [])
        assert any(expected in str(entry.get("reason", ""))
                   for entry in entries for expected in expected_messages), \
            (label, entries)
        blocked = client.call("commit_workspace", scope(workspace, rejected_revision),
                              succeeds=False)
        assert blocked["code"] == "VerificationFailed", (label, blocked)


def check_managed_regions(executable, root, python):
    """C07 acceptance: managed regions and all-or-nothing updates —
    admission, a scoped read view, a non-suspending exclusive candidate
    update, atomic publication at the honest transaction_commit boundary,
    and the fail-closed rejects."""
    with server(executable, root / "regions", python) as client:
        check_managed_transfer(client, root / "regions")
        check_insufficient_funds(client)
        check_credit_overflow(client)
        check_journal_failure(client)
        check_invalid_role_mapping(client)
        check_transaction_discipline(client)


def verification_run_entries(report):
    """Every report entry that carries an evidence marker, across the
    scalar, state, and floating contours."""
    entries = list(report["checks"])
    entries += report["state_checks"]["functions"]
    entries += report["state_checks"]["compatibility"]
    entries += report.get("floating_checks") or []
    return entries


PROTOCOL_SLOT_SIGNATURE = '(self: {"self":"exclusive"}, amount: I64) -> I64'
# Refinement rules stay single-predicate: the floating contour's predicate
# grammar has no conjunction operator, so conjunctions spell as separate
# rules.
PROTOCOL_REQUIRES = ["amount >= 0", "amount <= 1000"]
PROTOCOL_INVARIANT = "self.balance >= 0 && self.balance <= 1000000000"


def protocol_declaration_operations():
    """The receiver declaration: a contracted account whose balance stays
    nonnegative and bounded (C09 writer batches resolve authored names
    against the selection, so the declaration batch precedes them)."""
    return [
        {"op": "set_version", "version": "1.0.0", "expected_version": None},
        {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
         "state_signature": {
             "roles": [{"name": "self", "shape": {"fields": [
                 {"name": "balance", "type": "I64"}]}}],
             "compatibility": "static"},
         "rules": [{"kind": "invariant", "predicate": PROTOCOL_INVARIANT,
                    "check_boundary": "operation_exit"}]},
        {"op": "put_structure", "id": "account",
         "declaration": {"name": "deposits.Account",
                         "fields": [{"name": "balance", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("account_contract"),
         "representation_requirements": {}},
        {"op": "bind_structure", "name": "deposits.Account",
         "structure": local("account"), "expected_structure": None},
    ]


def protocol_writer_operations(account):
    """The writer batch: one exclusive-receiver provider whose provided
    contract is strictly stronger than the slot's public contract (the
    guarded write bounds the result), the protocol, and its exact
    implementation."""
    return [
        {"op": "put_contract", "id": "slot_contract", "rules": [
            *[{"kind": "requires", "predicate": bound} for bound in PROTOCOL_REQUIRES],
            {"kind": "ensures", "predicate": "result >= 0"},
        ]},
        {"op": "put_contract", "id": "provider_contract", "rules": [
            *[{"kind": "requires", "predicate": bound} for bound in PROTOCOL_REQUIRES],
            {"kind": "ensures", "predicate": "result >= 0"},
            {"kind": "ensures", "predicate": "result <= 1000000000"},
        ]},
        {"op": "put_function", "id": "provider",
         "signature": "(self: &mut deposits.Account, amount: I64) -> I64",
         "canonical_body":
             "{ if self.balance <= 999999000 { self.balance = self.balance + amount; } self.balance }",
         "provided_contract": local("provider_contract")},
        {"op": "put_protocol", "id": "protocol", "name": "deposits.Depositable",
         "slots": [{"name": "credit", "signature": PROTOCOL_SLOT_SIGNATURE,
                    "public_contract": local("slot_contract")}]},
        {"op": "put_protocol_implementation", "id": "impl",
         "protocol": local("protocol"), "structure": account,
         "providers": {"credit": {"local": "provider"}}},
    ]


def check_protocol_positive(client, executable, root, python, sink):
    """Round-trip a protocol and its implementation with deterministic
    hashes, complete typed dependencies, and the matching refinement
    evidence (C09 acceptance)."""
    workspace = client.call("create_package", {"name": "deposits", "language_version": "1.5.8.0.0"})
    ws = workspace["workspace_id"]
    applied = client.call("apply_change_set",
                          apply_request(ws, 0, "decl", protocol_declaration_operations()))
    account = applied["identities"]["account"]
    writers = client.call("apply_change_set", apply_request(
        ws, applied["revision"], "writers", protocol_writer_operations(account)))
    identities = writers["identities"]
    assert set(identities) >= {"slot_contract", "provider_contract", "provider",
                               "protocol", "impl"}, identities
    protocol, implementation, provider = (identities["protocol"],
                                          identities["impl"], identities["provider"])
    assert protocol.startswith("sha256:") and implementation.startswith("sha256:")

    # The typed dependency surface: the protocol pins its slot signature and
    # public contract; the implementation pins protocol, receiver revision,
    # and provider.
    uri = f"llmlang://workspace/{ws}"
    protocol_view = read_object(client, object_uri(uri, "protocols", protocol))
    relations = {link["relation"] for link in protocol_view["outgoing"]}
    assert {"Signature", "PublicContract"} <= relations, protocol_view
    implementation_view = read_object(client, object_uri(uri, "protocol_implementations", implementation))
    relations = {link["relation"] for link in implementation_view["outgoing"]}
    assert {"Protocol", "Structure", "Provider"} <= relations, implementation_view

    # Verification proves the refinement duty over the scalar projection and
    # the receiver state obligations of the provider at its known receiver
    # revision.
    verified = client.call("verify_workspace", scope(workspace, writers["revision"]))
    assert verified["report"]["ok"] and verified["failures"] == [], verified
    floating = verified["report"]["report"].get("floating_checks") or []
    refinement = [check for check in floating
                  if check["kind"] == "public_refinement"
                  and check["implementation_hash"] == provider]
    assert refinement and refinement[0]["status"] == "VERIFIED", verified
    state_checks = verified["report"]["report"]["state_checks"]["functions"]
    provider_state = [check for check in state_checks if check["impl_hash"] == provider]
    assert provider_state and all(check["body"] == "verified" for check in provider_state), verified

    # An ordinary export so the package can publish.
    exports = client.call("apply_change_set", apply_request(ws, writers["revision"], "exports", [
        {"op": "put_contract", "id": "fn_contract",
         "rules": [{"kind": "ensures", "predicate": "result == 42"}]},
        {"op": "put_function", "id": "answer", "signature": "() -> I64",
         "canonical_body": [["return", ["i64", 42]]],
         "provided_contract": local("fn_contract")},
        {"op": "put_interface", "id": "public", "name": "deposits.answer",
         "public_contract": local("fn_contract")},
        {"op": "bind", "interface": local("public"),
         "implementation": local("answer"), "expected_implementation": None},
    ]))
    committed = client.call("commit_workspace", scope(workspace, exports["revision"]))
    sink["identities"] = identities
    sink["account"] = account
    sink["protocol_row"] = protocol_view["row"]
    sink["protocol_view_hash"] = protocol_view["content_hash"]
    sink["implementation_row"] = implementation_view["row"]
    return workspace, committed, identities, account


DISPATCH_HOLD_SLOT = '(self: {"self":"shared"}) -> I64'
DISPATCH_CREDIT_SLOT = PROTOCOL_SLOT_SIGNATURE
DISPATCH_USE_SLOT = '(self: {"self":"owning"}) -> I64'
# The provider bodies are spelled apart on purpose: contracts with equal
# rule sets share one content-derived identity, so equal bodies would
# collapse three providers into one function row.
DISPATCH_HOLD_PROVIDERS = {
    "a": "{ self.balance }",
    "b": "{ let value = self.balance; value }",
    "c": "{ self.balance + 0 }",
}
# The consuming slot of the fixture: an owning receiver each provider
# reads once before the value drops. The bodies stay spelled apart so the
# three providers keep distinct function identities.
DISPATCH_USE_PROVIDERS = {
    "a": "{ self.balance }",
    "b": "{ let value = self.balance; value }",
    "c": "{ self.balance - 0 }",
}
DISPATCH_CREDIT_PROVIDERS = {
    "a": "{ if self.balance <= 999999000 { self.balance = self.balance + amount; } self.balance }",
    "b": "{ if self.balance + amount + amount <= 1000000000 { self.balance = self.balance + amount + amount; } self.balance }",
    # The third implementation stages a provider the fixture never handles:
    # reachability keeps it out of every artifact.
    "c": "{ if self.balance + amount + 1 <= 1000000000 { self.balance = self.balance + amount; } self.balance }",
}


def dispatch_declaration_operations():
    """The contracted receiver of the dispatch fixture (the same nonnegative
    bounded account the protocol fixtures receive)."""
    return protocol_declaration_operations()


def dispatch_protocol_operations(account, batch):
    """The slot contracts (hold reads, credit mutates), the providers of
    three implementations with distinct credit behaviors, the protocol, and
    the exact implementations. The provider contracts are strictly stronger
    than the slot publics, so every provider owes the C09 refinement
    evidence under its own implementation identity."""
    suffix = batch
    operations = [
        {"op": "put_contract", "id": f"hold_slot_{suffix}", "rules": [
            {"kind": "ensures", "predicate": "result >= 0"},
        ]},
        {"op": "put_contract", "id": f"credit_slot_{suffix}", "rules": [
            *[{"kind": "requires", "predicate": bound} for bound in PROTOCOL_REQUIRES],
            {"kind": "ensures", "predicate": "result >= 0"},
        ]},
        {"op": "put_contract", "id": f"use_slot_{suffix}", "rules": [
            {"kind": "ensures", "predicate": "result >= 0"},
        ]},
        {"op": "put_protocol", "id": f"protocol_{suffix}", "name": "deposits.Growth",
         "slots": [
             {"name": "hold", "signature": DISPATCH_HOLD_SLOT,
              "public_contract": local(f"hold_slot_{suffix}")},
             {"name": "credit", "signature": DISPATCH_CREDIT_SLOT,
              "public_contract": local(f"credit_slot_{suffix}")},
             {"name": "use_up", "signature": DISPATCH_USE_SLOT,
              "public_contract": local(f"use_slot_{suffix}")},
         ]},
    ]
    for tag in ("a", "b", "c"):
        operations.append({"op": "put_contract", "id": f"hold_provider_{tag}_{suffix}",
                           "rules": [
                               {"kind": "ensures", "predicate": "result >= 0"},
                               {"kind": "ensures", "predicate": "result <= 1000000000"},
                           ]})
        operations.append({"op": "put_function", "id": f"hold_provider_{tag}",
                           "signature": "(self: &deposits.Account) -> I64",
                           "canonical_body": DISPATCH_HOLD_PROVIDERS[tag],
                           "provided_contract": local(f"hold_provider_{tag}_{suffix}")})
        operations.append({"op": "put_function", "id": f"use_provider_{tag}",
                           "signature": "(self: deposits.Account) -> I64",
                           "canonical_body": DISPATCH_USE_PROVIDERS[tag],
                           "provided_contract": local(f"hold_provider_{tag}_{suffix}")})
        operations.append({"op": "put_contract", "id": f"credit_provider_{tag}_{suffix}",
                           "rules": [
                               *[{"kind": "requires", "predicate": bound}
                                 for bound in PROTOCOL_REQUIRES],
                               {"kind": "ensures", "predicate": "result >= 0"},
                               {"kind": "ensures", "predicate": "result <= 1000000000"},
                           ]})
        operations.append({"op": "put_function", "id": f"credit_provider_{tag}",
                           "signature": "(self: &mut deposits.Account, amount: I64) -> I64",
                           "canonical_body": DISPATCH_CREDIT_PROVIDERS[tag],
                           "provided_contract": local(f"credit_provider_{tag}_{suffix}")})
    for tag in ("a", "b", "c"):
        operations.append({"op": "put_protocol_implementation",
                           "id": f"impl_{tag}_{suffix}",
                           "protocol": local(f"protocol_{suffix}"),
                           "structure": account,
                           "providers": {"hold": {"local": f"hold_provider_{tag}"},
                                         "credit": {"local": f"credit_provider_{tag}"},
                                         "use_up": {"local": f"use_provider_{tag}"}}})
    return operations


def dispatch_driver_operations(impl_a, impl_b, batch):
    """The dispatch drivers, the rule-less contracts of the executable
    driver chain, and the entry point. A driver constructs an owning or
    shared handle over its receiver and dispatches once; the dispatch-site
    asserts of the slot contracts prove inside their state-verified bodies.
    Rule-less exported contracts keep the scalar-signature main inside the
    supported driver profile (main cannot answer caller-side precondition
    checks in this slice)."""
    suffix = batch
    return [
        {"op": "put_contract", "id": f"driver_contract_{suffix}", "rules": []},
        {"op": "put_function", "id": f"make_account_{suffix}",
         "signature": "(amount: I64) -> deposits.Account",
         "canonical_body": """{
    if amount < 0 { return deposits::Account { balance: 0 }; }
    if amount > 1000000000 { return deposits::Account { balance: 1000000000 }; }
    return deposits::Account { balance: amount };
}""",
         "provided_contract": local(f"driver_contract_{suffix}")},
        {"op": "put_interface", "id": f"make_account_api_{suffix}",
         "name": "deposits.make_account",
         "public_contract": local(f"driver_contract_{suffix}")},
        {"op": "bind", "interface": local(f"make_account_api_{suffix}"),
         "implementation": local(f"make_account_{suffix}"),
         "expected_implementation": None},
        # Two handles for one protocol over distinct instances through the
        # same call-site shape: grow_a pins implementation a, grow_b pins b.
        {"op": "put_function", "id": f"grow_a_{suffix}",
         "signature": "(held: deposits.Account) -> I64",
         "canonical_body":
             "{ let h = protocol_handle(\"" + impl_a + "\", held);"
             " return h.credit(3); }",
         "provided_contract": local(f"driver_contract_{suffix}")},
        {"op": "put_interface", "id": f"grow_a_api_{suffix}",
         "name": "deposits.grow_a",
         "public_contract": local(f"driver_contract_{suffix}")},
        {"op": "bind", "interface": local(f"grow_a_api_{suffix}"),
         "implementation": local(f"grow_a_{suffix}"), "expected_implementation": None},
        {"op": "put_function", "id": f"grow_b_{suffix}",
         "signature": "(held: deposits.Account) -> I64",
         "canonical_body":
             "{ let h = protocol_handle(\"" + impl_b + "\", held);"
             " return h.credit(3); }",
         "provided_contract": local(f"driver_contract_{suffix}")},
        {"op": "put_interface", "id": f"grow_b_api_{suffix}",
         "name": "deposits.grow_b",
         "public_contract": local(f"driver_contract_{suffix}")},
        {"op": "bind", "interface": local(f"grow_b_api_{suffix}"),
         "implementation": local(f"grow_b_{suffix}"), "expected_implementation": None},
        # Explicitly shared referenced state: two shared handles borrow one
        # receiver and both read the same balance through their hold slots.
        {"op": "put_function", "id": f"shared_pair_{suffix}",
         "signature": "(held: deposits.Account) -> I64",
         "canonical_body":
             "{ let h1 = protocol_handle(\"" + impl_a + "\", &held);"
             " let h2 = protocol_handle(\"" + impl_b + "\", &held);"
             " let first = h1.hold();"
             " let second = h2.hold();"
             " first + second }",
         "provided_contract": local(f"driver_contract_{suffix}")},
        {"op": "put_interface", "id": f"shared_pair_api_{suffix}",
         "name": "deposits.shared_pair",
         "public_contract": local(f"driver_contract_{suffix}")},
        {"op": "bind", "interface": local(f"shared_pair_api_{suffix}"),
         "implementation": local(f"shared_pair_{suffix}"),
         "expected_implementation": None},
        # The entry point observes per-instance state, alternate selection,
        # one provider with independent receivers, and the shared pair.
        {"op": "put_function", "id": f"main_{suffix}",
         "signature": "() -> ExitStatus",
         "canonical_body": """{
    let a = make_account(1);
    let b = make_account(1);
    let x = grow_a(a);
    let y = grow_b(b);
    if x + y != 11 { return 1; }
    let c = make_account(1);
    let again = grow_a(c);
    if again != 4 { return 2; }
    let pair = make_account(1);
    let z = shared_pair(pair);
    if z != 2 { return 3; }
    return 0;
}""",
         "provided_contract": local(f"driver_contract_{suffix}")},
        {"op": "put_interface", "id": f"main_api_{suffix}", "name": "deposits.main",
         "public_contract": local(f"driver_contract_{suffix}")},
        {"op": "bind", "interface": local(f"main_api_{suffix}"),
         "implementation": local(f"main_{suffix}"), "expected_implementation": None},
        {"op": "set_entry_point", "implementation": local(f"main_{suffix}"),
         "expected_implementation": None},
    ]


def check_dynamic_dispatch(executable, root, python):
    """C10 acceptance: dynamic handles and dispatch — two providers for one
    protocol through the same call-site shape, per-instance state, alternate
    selection, independent receivers, explicitly shared referenced state,
    the authoring rejects of the view and consumption rules, candidate call
    obligations scoped per reachable provider with fresh evidence on
    rebind, artifacts that retain both handled callees and omit the
    unhandled implementation, and the runtime behavior of the executable."""
    with server(executable, root / "dispatch-state", python) as client:
        workspace = client.call("create_package",
                                {"name": "deposits", "language_version": "1.5.8.0.0"})
        ws = workspace["workspace_id"]
        applied = client.call("apply_change_set", apply_request(
            ws, 0, "decl", dispatch_declaration_operations()))
        account = applied["identities"]["account"]
        protocol_batch = client.call("apply_change_set", apply_request(
            ws, applied["revision"], "protocol",
            dispatch_protocol_operations(account, "one")))
        protocol = protocol_batch["identities"]["protocol_one"]
        impl_a = protocol_batch["identities"]["impl_a_one"]
        impl_b = protocol_batch["identities"]["impl_b_one"]
        impl_c = protocol_batch["identities"]["impl_c_one"]

        revision = client.call("apply_change_set", apply_request(ws, protocol_batch["revision"], "version", [
            {"op": "set_version", "version": "1.1.0", "expected_version": "1.0.0"},
        ]))["revision"]
        drivers = client.call("apply_change_set", apply_request(
            ws, revision, "drivers", dispatch_driver_operations(impl_a, impl_b, "one")))
        revision = drivers["revision"]
        grow_a = drivers["identities"]["grow_a_one"]
        grow_b = drivers["identities"]["grow_b_one"]

        # The candidate call obligations: every reachable exact provider of
        # the protocol over the receiver revision carries its own
        # obligation, scoped by the protocol implementation identity.
        verified = client.call("verify_workspace", scope(workspace, drivers["revision"]))
        report = verified["report"]
        assert report["ok"], report
        stored = json.loads((root / "dispatch-state" / "state.json").read_bytes())
        obligations = stored["workspaces"][ws]["program"]["tables"]["verification_obligations"]
        candidates = [row for row in obligations.values()
                      if row["kind"] == "call_compatibility" and row.get("protocol_slot")]
        # One candidate obligation per (caller edge, reachable provider):
        # grow_a and grow_b dispatch credit; shared_pair dispatches hold
        # through two handles, whose edges dedupe to one obligation set;
        # three implementations over the receiver revision are candidates.
        assert len(candidates) == 9, len(candidates)
        impl_rows = stored["workspaces"][ws]["program"]["tables"]["protocol_implementations"]
        assert {row["protocol_impl_hash"] for row in candidates} == {
            impl_a, impl_b, impl_c,
        }, sorted({row["protocol_impl_hash"] for row in candidates})
        credit = [row for row in candidates if row["protocol_slot"] == "credit"]
        hold = [row for row in candidates if row["protocol_slot"] == "hold"]
        assert len(credit) == 6 and len(hold) == 3, candidates
        assert {row["caller_impl_hash"] for row in credit} == {grow_a, grow_b}
        # Each candidate obligation is scoped by its own implementation
        # identity: the callee of every credit candidate is the provider
        # that identity selects.
        for row in credit:
            selected = impl_rows[row["protocol_impl_hash"]]
            provider = next(entry["impl_hash"] for entry in selected["providers"]
                            if entry["slot"] == "credit")
            assert row["callee_impl_hash"] == provider, row

        # The refinement evidence is per provider (implementation identity),
        # and the state contour verifies every dispatch caller's body.
        floats = report["report"].get("floating_checks") or []
        refinements = {check["implementation_hash"]: check["evidence"]
                       for check in floats if check["kind"] == "public_refinement"}
        assert len(refinements) == 9, refinements  # three providers per slot
        assert all(marker == "fresh" for marker in refinements.values()), refinements
        state_functions = {entry["impl_hash"]: entry["evidence"]
                           for entry in report["report"]["state_checks"]["functions"]}
        for driver in (grow_a, grow_b):
            assert state_functions.get(driver) == "fresh", state_functions

        # The authoring rejects: each failed ChangeSet leaves the revision
        # intact.
        def rejects(key, body, needle):
            nonlocal revision
            operations = [
                {"op": "put_contract", "id": f"reject_{key}_contract", "rules": []},
                {"op": "put_function", "id": f"reject_{key}",
                 "signature": "(held: deposits.Account) -> I64",
                 "canonical_body": body,
                 "provided_contract": local(f"reject_{key}_contract")},
            ]
            failed = client.call("apply_change_set", apply_request(
                ws, revision, key, operations), succeeds=False)
            assert failed.get("code") in (
                "InvalidArguments", "MissingReference", "Conflict", "ValidationFailed",
            ), failed
            if needle:
                assert needle in json.dumps(failed), (needle, failed)
            inspected = client.call("inspect_workspace", {"workspace_id": ws})
            assert inspected["revision"] == revision, inspected

        # An exclusive slot through a shared handle.
        rejects(
            "exclusive-through-shared",
            "{ let h = protocol_handle(\"" + impl_a + "\", &held); h.credit(3) }",
            "a shared handle cannot invoke exclusive slots",
        )
        # A consuming slot through a shared and through an exclusive handle.
        rejects(
            "consuming-through-shared",
            "{ let h = protocol_handle(\"" + impl_a + "\", &held); h.use_up() }",
            "a shared handle cannot invoke owning slots",
        )
        rejects(
            "consuming-through-exclusive",
            "{ let h = protocol_handle(\"" + impl_a + "\", &mut held); h.use_up() }",
            None,
        )
        # Reuse after consumption: the consuming call consumed the handle.
        rejects(
            "reuse-after-consumption",
            "{ let h = protocol_handle(\"" + impl_a + "\", held);"
            " let first = h.use_up(); let second = h.use_up(); first + second }",
            "consumed",
        )
        # A receiver whose revision does not match the implementation.
        rejects(
            "receiver-mismatch",
            "{ let h = protocol_handle(\"sha256:" + "0" * 64 + "\", held); h.hold() }",
            "implementation",
        )
        # An unknown slot of the pinned implementation.
        rejects(
            "unknown-slot",
            "{ let h = protocol_handle(\"" + impl_a + "\", held); h.missing() }",
            "slot",
        )
        # A second exclusive handle while one is live freezes the receiver:
        # the capture of the same mutable local is rejected.
        rejects(
            "double-exclusive",
            "{ let mut mine = held;"
            " let h1 = protocol_handle(\"" + impl_a + "\", &mut mine);"
            " let h2 = protocol_handle(\"" + impl_b + "\", &mut mine);"
            " h1.credit(3) + h2.credit(1) }",
            "while a handle holds it exclusively",
        )

        # Rebind the chosen provider of grow_b through a new explicit
        # implementation identity: fresh evidence for the new provider, the
        # old provider's evidence stays cached, and the runtime behavior of
        # the rebound driver changes. The implementation identity is
        # computed in its own batch; the rebound driver and the rebound
        # entry point pin it in the next one.
        rebound_version = client.call("apply_change_set", apply_request(ws, revision, "rebind-version", [
            {"op": "set_version", "version": "1.2.0", "expected_version": "1.1.0"},
        ]))
        impl_batch = client.call("apply_change_set", apply_request(
            ws, rebound_version["revision"], "impl-2", [
                {"op": "put_contract", "id": "credit_provider_2_contract", "rules": [
                    *[{"kind": "requires", "predicate": bound} for bound in PROTOCOL_REQUIRES],
                    {"kind": "ensures", "predicate": "result >= 0"},
                    {"kind": "ensures", "predicate": "result <= 1000000000"},
                ]},
                {"op": "put_function", "id": "credit_provider_2",
                 "signature": "(self: &mut deposits.Account, amount: I64) -> I64",
                 "canonical_body":
                     "{ if self.balance + amount + amount + amount <= 1000000000"
                     " { self.balance = self.balance + amount + amount + amount; } self.balance }",
                 "provided_contract": local("credit_provider_2_contract")},
                {"op": "put_contract", "id": "use_provider_2_contract", "rules": [
                    {"kind": "ensures", "predicate": "result >= 0"},
                    {"kind": "ensures", "predicate": "result <= 1000000000"},
                ]},
                {"op": "put_function", "id": "use_provider_2",
                 "signature": "(self: deposits.Account) -> I64",
                 "canonical_body": "{ let taken = self.balance; taken }",
                 "provided_contract": local("use_provider_2_contract")},
                {"op": "put_protocol_implementation", "id": "impl_2",
                 "protocol": protocol, "structure": account,
                 "providers": {"hold": protocol_batch["identities"]["hold_provider_b"],
                               "credit": local("credit_provider_2"),
                               "use_up": local("use_provider_2")}},
            ]))
        impl_2 = impl_batch["identities"]["impl_2"]
        assert impl_2 != impl_b
        rebound = client.call("apply_change_set", apply_request(
            ws, impl_batch["revision"], "rebind", [
                {"op": "put_function", "id": "grow_b_two",
                 "signature": "(held: deposits.Account) -> I64",
                 "canonical_body":
                     "{ let h = protocol_handle(\"" + impl_2 + "\", held);"
                     " return h.credit(3); }",
                 "provided_contract": drivers["identities"]["driver_contract_one"]},
                {"op": "put_function", "id": "main_two",
                 "signature": "() -> ExitStatus",
                 "canonical_body": """{
    let a = make_account(1);
    let b = make_account(1);
    let x = grow_a(a);
    let y = grow_b(b);
    if x + y != 14 { return 1; }
    return 0;
}""",
                 "provided_contract": drivers["identities"]["driver_contract_one"]},
                {"op": "bind", "interface": drivers["identities"]["grow_b_api_one"],
                 "implementation": local("grow_b_two"),
                 "expected_implementation": grow_b},
                {"op": "bind", "interface": drivers["identities"]["main_api_one"],
                 "implementation": local("main_two"),
                 "expected_implementation": drivers["identities"]["main_one"]},
                {"op": "set_entry_point", "implementation": local("main_two"),
                 "expected_implementation": drivers["identities"]["main_one"]},
            ]))
        grow_b_two = rebound["identities"]["grow_b_two"]
        rebound_verify = client.call("verify_workspace",
                                     scope(workspace, rebound["revision"]))
        assert rebound_verify["report"]["ok"], rebound_verify
        floats = rebound_verify["report"]["report"].get("floating_checks") or []
        refinements = {check["implementation_hash"]: check["evidence"]
                       for check in floats if check["kind"] == "public_refinement"}
        credit_2 = impl_batch["identities"]["credit_provider_2"]
        hold_b = protocol_batch["identities"]["hold_provider_b"]
        assert refinements.get(credit_2) == "fresh", (
            credit_2[:16],
            [(value[:16] if isinstance(value, str) else value, key[:16])
             for key, value in list(refinements.items())[:3]],
            sorted(hash_[:16] for hash_ in refinements),
        )
        # The hold provider impl_2 reuses keeps its (provider, contract)
        # evidence; every provider the rebind did not touch is served from
        # the cache, so the rebind invalidated exactly the new credit
        # provider's keys.
        assert refinements.get(hold_b, "").startswith("cached:"), refinements
        old_b = protocol_batch["identities"]["credit_provider_b"]
        assert refinements.get(old_b, "").startswith("cached:"), refinements
        use_2 = impl_batch["identities"]["use_provider_2"]
        assert refinements.get(use_2) == "fresh", refinements

        # Commit, import into a fresh server, and rebuild: the artifact
        # retains the handled implementations and omits the unhandled one;
        # the executable observes the distinct provider behaviors.
        committed = client.call("commit_workspace",
                                scope(workspace, rebound["revision"]))
        with server(executable, root / "dispatch-import", python) as fresh:
            loaded = fresh.call("import_package", {"path": committed["package_path"]})
            assert loaded["snapshot_id"] == committed["snapshot_id"]
            snapshot = f"llmlang://snapshot/{loaded['snapshot_id']}"
            imported = read_object(fresh, object_uri(snapshot, "protocols", protocol))
            assert imported["row"]["name"] == "deposits.Growth", imported
            assert len(imported["row"]["slots"]) == 3, imported
            imported_impl = read_object(fresh, object_uri(
                snapshot, "protocol_implementations", impl_2))
            assert {provider["slot"] for provider in imported_impl["row"]["providers"]} \
                == {"hold", "credit", "use_up"}, imported_impl

        built = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
        impls = set(built["protocol_implementations"])
        assert impls == {impl_a, impl_2}, impls
        # The unhandled implementation and the rebound-away one stay out of
        # the artifact: no handle selects them.
        assert impl_c not in impls and impl_b not in impls, impls
        providers = {call["provider"]
                     for row in built["dispatch_calls"].values() for call in row}
        # The artifact dispatches to exactly the providers the drivers'
        # handles select: grow_a's credit, the rebound driver's new credit,
        # and the shared pair's two hold reads.
        assert providers == {
            protocol_batch["identities"]["credit_provider_a"],
            credit_2,
            protocol_batch["identities"]["hold_provider_a"],
            protocol_batch["identities"]["hold_provider_b"],
        }, providers
        run = subprocess.run([built["artifact"]], capture_output=True, timeout=60)
        assert run.returncode == 0, (run.returncode, run.stderr)
        # The rebound driver's new behavior: the tripled credit returns 10
        # from balance 1 with amount 3, so the summed main guard moved; the
        # rebuilt main asserts the rebound values and still exits 0.


def check_protocol_conformance(executable, root, python):
    """C09 acceptance: persist protocols and check exact implementations —
    round-trip through a fresh import, independent rejects, a new provider
    changing the implementation hash and its matching evidence, and the
    refinement and state-obligation gates."""
    sink = {}
    with server(executable, root / "protocol-state", python) as client:
        workspace, committed, identities, account = check_protocol_positive(
            client, executable, root, python, sink)
        ws = workspace["workspace_id"]
        # Round-trip: import the dump into a fresh server; the protocol and
        # implementation rows arrive byte-identical under the same
        # deterministic identities.
        with server(executable, root / "protocol-import", python) as fresh:
            loaded = fresh.call("import_package", {"path": committed["package_path"]})
            assert loaded["snapshot_id"] == committed["snapshot_id"]
            snapshot = f"llmlang://snapshot/{loaded['snapshot_id']}"
            protocol = identities["protocol"]
            implementation = identities["impl"]
            imported = read_object(fresh, object_uri(snapshot, "protocols", protocol))
            assert imported["row"] == sink["protocol_row"], imported
            assert imported["content_hash"] == sink["protocol_view_hash"], imported
            imported_impl = read_object(fresh, object_uri(
                snapshot, "protocol_implementations", implementation))
            assert imported_impl["row"] == sink["implementation_row"], imported_impl

            # Independent authoring rejects; each failed ChangeSet leaves the
            # reopened revision intact.
            reopened = fresh.call("open_workspace", {"snapshot_id": loaded["snapshot_id"]})
            fresh_ws = reopened["workspace_id"]
            revision = reopened["revision"]
            slot_contract = identities["slot_contract"]
            provider = identities["provider"]

            def rejects(key, operations, needle=None):
                nonlocal revision
                failed = fresh.call("apply_change_set", apply_request(
                    fresh_ws, revision, key, operations), succeeds=False)
                assert failed.get("code") in ("InvalidArguments", "MissingReference", "Conflict"), failed
                if needle:
                    assert needle in json.dumps(failed), (needle, failed)
                inspected = fresh.call("inspect_workspace", {"workspace_id": fresh_ws})
                assert inspected["revision"] == revision, inspected

            rejects("missing-slot", [
                {"op": "put_protocol_implementation", "id": "incomplete",
                 "protocol": protocol, "structure": account, "providers": {}},
            ], "provider map is incomplete")
            rejects("duplicate-slot", [
                {"op": "put_protocol", "id": "dup", "name": "deposits.Dup",
                 "slots": [
                     {"name": "credit", "signature": PROTOCOL_SLOT_SIGNATURE,
                      "public_contract": slot_contract},
                     {"name": "credit", "signature": PROTOCOL_SLOT_SIGNATURE,
                      "public_contract": slot_contract},
                 ]},
            ], "duplicate protocol slot")
            rejects("unresolved-method", [
                {"op": "put_protocol_implementation", "id": "unresolved",
                 "protocol": protocol, "structure": account,
                 "providers": {"credit": {"local": "ghost"}}},
            ], "ghost")
            rejects("wrong-receiver", [
                {"op": "put_function", "id": "shared_provider",
                 "signature": "(self: &deposits.Account, amount: I64) -> I64",
                 "canonical_body": "{ self.balance + amount }",
                 "provided_contract": slot_contract},
                {"op": "put_protocol_implementation", "id": "wrong",
                 "protocol": protocol, "structure": account,
                 "providers": {"credit": {"local": "shared_provider"}}},
            ], "does not match the slot signature")
            rejects("platform-scoped-provider", [
                {"op": "put_function", "id": "scoped_provider",
                 "signature": "(self: &mut deposits.Account, amount: I64) -> I64",
                 "canonical_body": "{ self.balance = self.balance + amount; self.balance }",
                 "provided_contract": slot_contract, "arch": "x86_64", "os": "linux"},
                {"op": "put_protocol_implementation", "id": "scoped",
                 "protocol": protocol, "structure": account,
                 "providers": {"credit": {"local": "scoped_provider"}}},
            ], "platform-independent")
            rejects("unsupported-self-placement", [
                {"op": "put_protocol", "id": "misplaced", "name": "deposits.Misplaced",
                 "slots": [{"name": "credit",
                            "signature": '(self: {"self":"shared"}, x: {"self":"owning"}) -> I64',
                            "public_contract": slot_contract}]},
            ], "Self")

            # A new provider changes the implementation hash and the matching
            # evidence: the refinement proof names the new provider.
            writers = fresh.call("apply_change_set", apply_request(
                fresh_ws, revision, "new-version", [
                    # The replacement publishes as a new package version;
                    # the version switch is its own batch so the writer
                    # batch's authored names resolve against the selection.
                    {"op": "set_version", "version": "1.1.0", "expected_version": "1.0.0"},
                ]))
            revision = fresh.call("inspect_workspace", {"workspace_id": fresh_ws})["revision"]
            writers = fresh.call("apply_change_set", apply_request(
                fresh_ws, revision, "new-provider", [
                    {"op": "put_contract", "id": "new_contract", "rules": [
                        {"kind": "requires", "predicate": "amount >= 0"},
                        {"kind": "requires", "predicate": "amount <= 1000"},
                        {"kind": "ensures", "predicate": "result >= 0"},
                        {"kind": "ensures", "predicate": "result <= 1000000000"},
                    ]},
                    {"op": "put_function", "id": "new_provider",
                     "signature": "(self: &mut deposits.Account, amount: I64) -> I64",
                     "canonical_body":
                         "{ if self.balance + amount <= 1000000000 { self.balance = self.balance + amount; } self.balance }",
                     "provided_contract": local("new_contract")},
                    {"op": "put_protocol_implementation", "id": "impl2",
                     "protocol": protocol, "structure": account,
                     "providers": {"credit": {"local": "new_provider"}}},
                ]))
            revision = writers["revision"]
            assert writers["identities"]["impl2"] != implementation, writers
            fresh_uri = f"llmlang://workspace/{fresh_ws}"
            protocol_row = read_object(fresh, object_uri(fresh_uri, "protocols", protocol))["row"]
            assert protocol_row == sink["protocol_row"], protocol_row
            verified = fresh.call("verify_workspace", scope(reopened, revision))
            assert verified["report"]["ok"], verified
            floating = verified["report"]["report"].get("floating_checks") or []
            refinement = [check for check in floating
                          if check["kind"] == "public_refinement"
                          and check["implementation_hash"] == writers["identities"]["new_provider"]]
            assert refinement and refinement[0]["status"] == "VERIFIED", verified
            fresh.call("commit_workspace", scope(reopened, revision))

    # A stronger precondition and a weaker guarantee are rejected at
    # verification: the refinement proof gates publication.
    with server(executable, root / "protocol-stronger", python) as client:
        workspace = client.call("create_package", {"name": "deposits", "language_version": "1.5.8.0.0"})
        ws = workspace["workspace_id"]
        applied = client.call("apply_change_set",
                              apply_request(ws, 0, "decl", protocol_declaration_operations()))
        account = applied["identities"]["account"]
        bad = client.call("apply_change_set", apply_request(
            ws, applied["revision"], "writers", [
                {"op": "put_contract", "id": "slot_contract", "rules": [
                    {"kind": "requires", "predicate": "amount >= 0"},
                    {"kind": "ensures", "predicate": "result >= 0"},
                ]},
                # The provider demands more than the slot demands: a
                # stronger public precondition.
                {"op": "put_contract", "id": "provider_contract", "rules": [
                    {"kind": "requires", "predicate": "amount >= 1"},
                    {"kind": "requires", "predicate": "amount <= 1000"},
                    {"kind": "ensures", "predicate": "result >= 0"},
                ]},
                {"op": "put_function", "id": "provider",
                 "signature": "(self: &mut deposits.Account, amount: I64) -> I64",
                 "canonical_body":
                     "{ if self.balance <= 999999000 { self.balance = self.balance + amount; } self.balance }",
                 "provided_contract": local("provider_contract")},
                {"op": "put_protocol", "id": "protocol", "name": "deposits.Depositable",
                 "slots": [{"name": "credit", "signature": PROTOCOL_SLOT_SIGNATURE,
                            "public_contract": local("slot_contract")}]},
                {"op": "put_protocol_implementation", "id": "impl",
                 "protocol": local("protocol"), "structure": account,
                 "providers": {"credit": {"local": "provider"}}},
            ]))
        rejected = client.call("verify_workspace", scope(workspace, bad["revision"]))
        assert not rejected["report"]["ok"], rejected
        assert any(failure["kind"] == "provider-precondition"
                   for failure in rejected["failures"]), rejected

    with server(executable, root / "protocol-weaker", python) as client:
        workspace = client.call("create_package", {"name": "deposits", "language_version": "1.5.8.0.0"})
        ws = workspace["workspace_id"]
        applied = client.call("apply_change_set",
                              apply_request(ws, 0, "decl", protocol_declaration_operations()))
        account = applied["identities"]["account"]
        bad = client.call("apply_change_set", apply_request(
            ws, applied["revision"], "writers", [
                {"op": "put_contract", "id": "slot_contract", "rules": [
                    {"kind": "requires", "predicate": "amount >= 0"},
                    {"kind": "requires", "predicate": "amount <= 1000"},
                    {"kind": "ensures", "predicate": "result >= 0"},
                ]},
                # The provider promises less than the slot promises: a
                # weaker public guarantee.
                {"op": "put_contract", "id": "provider_contract", "rules": [
                    {"kind": "requires", "predicate": "amount >= 0"},
                    {"kind": "requires", "predicate": "amount <= 1000"},
                    {"kind": "ensures", "predicate": "result >= -1000"},
                ]},
                {"op": "put_function", "id": "provider",
                 "signature": "(self: &mut deposits.Account, amount: I64) -> I64",
                 "canonical_body":
                     "{ if self.balance <= 999999000 { self.balance = self.balance + amount; } self.balance }",
                 "provided_contract": local("provider_contract")},
                {"op": "put_protocol", "id": "protocol", "name": "deposits.Depositable",
                 "slots": [{"name": "credit", "signature": PROTOCOL_SLOT_SIGNATURE,
                            "public_contract": local("slot_contract")}]},
                {"op": "put_protocol_implementation", "id": "impl",
                 "protocol": local("protocol"), "structure": account,
                 "providers": {"credit": {"local": "provider"}}},
            ]))
        rejected = client.call("verify_workspace", scope(workspace, bad["revision"]))
        assert not rejected["report"]["ok"], rejected
        assert any(failure["kind"] == "provider-guarantee"
                   for failure in rejected["failures"]), rejected

    # A provider that breaks the receiver's state obligation cannot publish.
    with server(executable, root / "protocol-state-negative", python) as client:
        workspace = client.call("create_package", {"name": "deposits", "language_version": "1.5.8.0.0"})
        ws = workspace["workspace_id"]
        applied = client.call("apply_change_set",
                              apply_request(ws, 0, "decl", protocol_declaration_operations()))
        account = applied["identities"]["account"]
        bad = client.call("apply_change_set", apply_request(
            ws, applied["revision"], "writers", [
                {"op": "put_contract", "id": "slot_contract", "rules": [
                    {"kind": "requires", "predicate": "amount >= 0"},
                    {"kind": "requires", "predicate": "amount <= 1000"},
                    {"kind": "ensures", "predicate": "result >= 0"},
                ]},
                {"op": "put_contract", "id": "provider_contract", "rules": [
                    {"kind": "requires", "predicate": "amount >= 0"},
                    {"kind": "requires", "predicate": "amount <= 1000"},
                    {"kind": "ensures", "predicate": "result >= 0"},
                ]},
                # The write can take the balance negative: the attached
                # invariant is due at the operation exit and fails, while the
                # provided result guarantee stays provable so the witness is
                # the one failing obligation.
                {"op": "put_function", "id": "provider",
                 "signature": "(self: &mut deposits.Account, amount: I64) -> I64",
                 "canonical_body": "{ self.balance = self.balance - amount; 0 }",
                 "provided_contract": local("provider_contract")},
                {"op": "put_protocol", "id": "protocol", "name": "deposits.Depositable",
                 "slots": [{"name": "credit", "signature": PROTOCOL_SLOT_SIGNATURE,
                            "public_contract": local("slot_contract")}]},
                {"op": "put_protocol_implementation", "id": "impl",
                 "protocol": local("protocol"), "structure": account,
                 "providers": {"credit": {"local": "provider"}}},
            ]))
        rejected = client.call("verify_workspace", scope(workspace, bad["revision"]))
        assert not rejected["report"]["ok"], rejected
        assert any(failure["kind"] == "state-invariant"
                   for failure in rejected["failures"]), rejected


def runs_table(stored, workspace_id):
    """The verification runs of one workspace's program tables."""
    return stored["workspaces"][workspace_id]["program"]["tables"]["verification_runs"]


def assert_all_cached(report):
    """Every evidence marker in the report must name a cached run."""
    entries = verification_run_entries(report)
    assert entries, report
    for entry in entries:
        marker = entry.get("evidence", "fresh")
        assert marker.startswith("cached:"), (marker, entry)


def check_verification_runs(executable, root, python):
    """Acceptance: verification runs record each discharged obligation in
    the workspace, valid positive runs skip the verifier on a repeat verify
    and after commit+import, invalidation follows obligation identities
    (footprints here), and only positive outcomes are cached."""
    state = root / "runs-state"
    with server(executable, state, python) as client:
        workspace = client.call("create_package",
                                {"name": "runlog", "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        declarations = client.call("apply_change_set", apply_request(wid, 0, "declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_state_contract", "id": "rec_contract", "kind": "structure",
             "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
                 {"name": "balance", "type": "I64"}, {"name": "floor", "type": "I64"}]}}],
                  "compatibility": "static"},
             "rules": [state_rule("invariant",
                                  "self.balance >= 0 && self.balance <= 1000000000",
                                  "operation_exit")]},
            {"op": "put_structure", "id": "rec",
             "declaration": {"name": "runlog.Rec",
                             "fields": [{"name": "balance", "type": "I64"},
                                        {"name": "floor", "type": "I64"}],
                             "parents": [], "field_access": "owner",
                             "copy_policy": "structural"},
             "contract_hash": local("rec_contract"),
             "representation_requirements": {}},
            {"op": "bind_structure", "name": "runlog.Rec", "structure": local("rec"),
             "expected_structure": None},
        ]))
        applied = client.call("apply_change_set",
                              apply_request(wid, declarations["revision"], "writers", [
            # The scalar contour: a ruled leaf and a ruled caller over it.
            # The two-sided bound keeps the checked addition provable (the
            # fragment aborts on i64 overflow, so the proof discharges the
            # operation bounds against the same premise).
            {"op": "put_contract", "id": "calc_contract",
             "rules": [{"kind": "requires", "predicate": "0 <= value <= 1000000000"},
                       {"kind": "ensures", "predicate": "result == value + 1"}]},
            {"op": "put_function", "id": "step", "signature": "(value: I64) -> I64",
             "canonical_body": "{ return value + 1; }",
             "provided_contract": local("calc_contract")},
            {"op": "put_function", "id": "main_step", "signature": "(value: I64) -> I64",
             "canonical_body": [["return", {
                 "callee_impl_hash": {"local": "step"},
                 "required_contract_hash": {"local": "calc_contract"},
                 "arguments": [["var", "value"]]}]],
             "provided_contract": local("calc_contract")},
            {"op": "put_interface", "id": "step_api", "name": "runlog.step",
             "public_contract": local("calc_contract")},
            {"op": "bind", "interface": local("step_api"),
             "implementation": local("main_step"), "expected_implementation": None},
            # The state contour: a constructor and a mutator over Rec. The
            # bounded requires keep the invariant provable (the two-sided
            # invariant's range and the fragment's overflow abort).
            {"op": "put_contract", "id": "make_contract",
             "rules": [{"kind": "requires",
                        "predicate": "amount >= 0 && amount <= 1000000000"}]},
            {"op": "put_function", "id": "make", "signature": "(amount: I64) -> runlog.Rec",
             "canonical_body": "{ runlog::Rec { balance: amount, floor: 0 } }",
             "provided_contract": local("make_contract")},
            {"op": "put_interface", "id": "make_api", "name": "runlog.Rec.make",
             "public_contract": local("make_contract")},
            {"op": "bind", "interface": local("make_api"), "implementation": local("make"),
             "expected_implementation": None},
            {"op": "put_contract", "id": "set_contract",
             "rules": [{"kind": "requires", "predicate": "next >= 0 && next <= 1000000000"}]},
            {"op": "put_function", "id": "set_balance",
             "signature": "(self: &mut runlog.Rec, next: I64) -> I64",
             "canonical_body": "{ self.balance = next; self.balance }",
             "provided_contract": local("set_contract")},
            {"op": "put_interface", "id": "set_api", "name": "runlog.Rec.set_balance",
             "public_contract": local("set_contract")},
            {"op": "bind", "interface": local("set_api"),
             "implementation": local("set_balance"), "expected_implementation": None},
        ]))
        revision = applied["revision"]

        # The first verify runs every contour and records a run per
        # discharged obligation, visibly marked fresh.
        first = client.call("verify_workspace", scope(workspace, revision))
        assert first["report"]["ok"], first
        report = first["report"]["report"]
        assert report["status"] == "VERIFIED", report
        fresh_markers = verification_run_entries(report)
        assert fresh_markers, report
        assert all(entry.get("evidence") == "fresh" for entry in fresh_markers), fresh_markers
        state_entries = {entry["impl_hash"]: entry
                         for entry in report["state_checks"]["functions"]}
        assert set(state_entries) == {applied["identities"]["make"],
                                      applied["identities"]["set_balance"]}, state_entries
        assert any(check["evidence"] == "fresh" for check in report["checks"]), report["checks"]
        probe, = report["state_checks"]["compatibility"]
        assert probe["compatibility"] == declarations["identities"]["rec_contract"], probe
        stored = json.loads((state / "state.json").read_bytes())
        runs = runs_table(stored, wid)
        assert runs, stored
        obligations = stored["workspaces"][wid]["program"]["tables"]["verification_obligations"]
        assert {run["obligation_hash"] for run in runs.values()} <= set(obligations), runs
        assert all(run["status"] == "VERIFIED" for run in runs.values()), runs
        assert all(run["verification_context_hash"]
                   == obligations[run["obligation_hash"]]["verification_context_hash"]
                   for run in runs.values()), runs

        # The second verify of the same revision serves everything from the
        # cache: identical statuses, cached markers, unchanged run rows.
        second = client.call("verify_workspace", scope(workspace, revision))
        assert second["report"]["ok"], second
        assert second["report"]["report"]["status"] == "VERIFIED", second
        assert_all_cached(second["report"]["report"])
        stored = json.loads((state / "state.json").read_bytes())
        assert runs_table(stored, wid) == runs, stored

        # A footprint change (the mutator now also writes floor) re-derives
        # the writer's obligations: the replacement provider's verify is
        # fresh, while the untouched constructor, the replaced (but still
        # active) provider, and the scalar contour stay cached. The
        # contract probe re-runs because the contract's obligations
        # changed. (A ChangeSet that removes objects clears the obligation
        # and run tables wholesale — the C05 removal rule — so this case
        # exercises exactly the hash-model invalidation.)
        uri = f"llmlang://workspace/{wid}"
        replaced = applied["identities"]["set_balance"]
        footprint = client.call("apply_change_set", apply_request(wid, revision, "footprint", [
            {"op": "put_function", "id": "set_balance2",
             "signature": "(self: &mut runlog.Rec, next: I64) -> I64",
             "canonical_body": "{ self.balance = next; self.floor = next; self.balance }",
             "provided_contract": applied["identities"]["set_contract"]},
            {"op": "bind", "interface": applied["identities"]["set_api"],
             "implementation": local("set_balance2"),
             "expected_implementation": replaced},
        ]))
        revision = footprint["revision"]
        third = client.call("verify_workspace", scope(workspace, revision))
        assert third["report"]["ok"], third
        report = third["report"]["report"]
        state_entries = {entry["impl_hash"]: entry
                         for entry in report["state_checks"]["functions"]}
        assert state_entries[footprint["identities"]["set_balance2"]][
            "evidence"] == "fresh", state_entries
        assert state_entries[applied["identities"]["make"]][
            "evidence"].startswith("cached:"), state_entries
        assert state_entries[applied["identities"]["set_balance"]][
            "evidence"].startswith("cached:"), state_entries
        assert all(check["evidence"].startswith("cached:")
                   for check in report["checks"]), report["checks"]
        probe, = report["state_checks"]["compatibility"]
        assert probe["evidence"] == "fresh", probe
        stored = json.loads((state / "state.json").read_bytes())
        grown = runs_table(stored, wid)
        assert len(grown) > len(runs), (grown, runs)
        fourth = client.call("verify_workspace", scope(workspace, revision))
        assert fourth["report"]["ok"], fourth
        assert_all_cached(fourth["report"]["report"])

        # Commit persists the runs into the package; a fresh import into a
        # new server recognizes the cache without a re-run.
        committed = client.call("commit_workspace", scope(workspace, revision))
        assert committed["snapshot_id"], committed
        with server(executable, root / "runs-state-import", python) as imported_server:
            imported = imported_server.call("import_package",
                                            {"path": str(committed["package_path"])})
            assert imported["snapshot_id"], imported
            reopened = imported_server.call("open_workspace",
                                            {"snapshot_id": imported["snapshot_id"]})
            result = imported_server.call("verify_workspace",
                                          scope(reopened, reopened["revision"]))
            assert result["report"]["ok"], result
            assert_all_cached(result["report"]["report"])
            imported_state = json.loads(
                ((root / "runs-state-import") / "state.json").read_bytes())
            imported_runs = imported_state["snapshots"][imported["snapshot_id"]][
                "tables"]["verification_runs"]
            assert imported_runs == grown, imported_runs

        # Negative outcomes are never cached: a rejected mutator records no
        # run of its own; the fixed writer runs fresh, verifies, and is
        # then served from the cache.
        rejected_ws = client.call("create_package",
                                  {"name": "rejlog", "language_version": "1.5.8.0.0"})
        rwid = rejected_ws["workspace_id"]
        rej_declarations = client.call("apply_change_set",
                                       apply_request(rwid, 0, "declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
             "state_signature": state_signature(),
             "rules": [state_rule("invariant", "self.balance >= 0", "operation_exit")]},
            {"op": "put_structure", "id": "account",
             "declaration": {"name": "rejlog.Account",
                             "fields": [{"name": "balance", "type": "I64"}],
                             "parents": [], "field_access": "owner",
                             "copy_policy": "structural"},
             "contract_hash": local("account_contract"),
             "representation_requirements": {}},
            {"op": "bind_structure", "name": "rejlog.Account", "structure": local("account"),
             "expected_structure": None},
        ]))
        rej = client.call("apply_change_set",
                          apply_request(rwid, rej_declarations["revision"], "writers", [
            {"op": "put_contract", "id": "loose_contract", "rules": []},
            {"op": "put_function", "id": "bad_set",
             "signature": "(self: &mut rejlog.Account, next: I64) -> I64",
             "canonical_body": "{ self.balance = next; next }",
             "provided_contract": local("loose_contract")},
            {"op": "put_interface", "id": "set_api", "name": "rejlog.Account.set",
             "public_contract": local("loose_contract")},
            {"op": "bind", "interface": local("set_api"),
             "implementation": local("bad_set"), "expected_implementation": None},
        ]))
        failed = client.call("verify_workspace", scope(rejected_ws, rej["revision"]))
        assert not failed["report"]["ok"], failed
        assert failed["report"]["report"]["status"] == "REJECTED", failed
        stored = json.loads((state / "state.json").read_bytes())
        rejected_runs = runs_table(stored, rwid)
        bad_set = rej["identities"]["bad_set"]
        assert all(run["implementation_hash"] != bad_set
                   for run in rejected_runs.values()), rejected_runs
        bad_set_hash = read_object(
            client, object_uri(f"llmlang://workspace/{rwid}", "functions", bad_set)
        )["content_hash"]
        fixed = client.call("apply_change_set", apply_request(rwid, rej["revision"], "fix", [
            {"op": "put_function", "id": "guarded_set",
             "signature": "(self: &mut rejlog.Account, next: I64) -> I64",
             "canonical_body": "{ if next >= 0 { self.balance = next; } self.balance }",
             "provided_contract": rej["identities"]["loose_contract"]},
            {"op": "bind", "interface": rej["identities"]["set_api"],
             "implementation": local("guarded_set"), "expected_implementation": bad_set},
            {"op": "remove_object", "table": "functions", "identity": bad_set,
             "expected_hash": bad_set_hash},
        ]))
        fixed_verify = client.call("verify_workspace", scope(rejected_ws, fixed["revision"]))
        assert fixed_verify["report"]["ok"], fixed_verify
        report = fixed_verify["report"]["report"]
        state_entries = {entry["impl_hash"]: entry
                         for entry in report["state_checks"]["functions"]}
        assert state_entries[fixed["identities"]["guarded_set"]][
            "evidence"] == "fresh", state_entries
        stored = json.loads((state / "state.json").read_bytes())
        fixed_runs = runs_table(stored, rwid)
        assert any(run["implementation_hash"] == fixed["identities"]["guarded_set"]
                   for run in fixed_runs.values()), fixed_runs
        again = client.call("verify_workspace", scope(rejected_ws, fixed["revision"]))
        assert again["report"]["ok"], again
        assert_all_cached(again["report"]["report"])


# ---------------------------------------------------------------------------
# C11: production examples, ABI checks, and release evidence
# ---------------------------------------------------------------------------

def release_declarations(package, version="1.0.0"):
    """The consolidated example's declarations: a contracted pair whose
    invariant is observed at an intermediate read, a parent subobject with a
    child rule over the parent path, and nothing else."""
    return [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_state_contract", "id": "pair_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "left", "type": "I64"}, {"name": "right", "type": "I64"}]}}],
              "compatibility": "static"},
         "rules": [state_rule("invariant",
                              "self.left >= 0 && self.left <= self.right"
                              " && self.right <= 1000000000",
                              "operation_exit")]},
        {"op": "put_structure", "id": "pair",
         "declaration": {"name": f"{package}.Pair",
                         "fields": [{"name": "left", "type": "I64"},
                                    {"name": "right", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("pair_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": f"{package}.Pair", "structure": local("pair"),
         "expected_structure": None},
        {"op": "put_state_contract", "id": "base_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "id", "type": "I64"}]}}],
              "compatibility": "static"},
         "rules": [state_rule("invariant", "self.id >= 0", "operation_exit")]},
        {"op": "put_structure", "id": "base",
         "declaration": {"name": f"{package}.Base",
                         "fields": [{"name": "id", "type": "I64"}],
                         "parents": [], "field_access": "owner",
                         "copy_policy": "structural"},
         "contract_hash": local("base_contract"), "representation_requirements": {}},
        {"op": "put_state_contract", "id": "node_contract", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"name": "base.id", "type": "I64"}, {"name": "delta", "type": "I64"}]}}],
              "compatibility": "static"},
         "rules": [state_rule("invariant",
                              "self.base.id >= 0 && self.delta <= 1000000000",
                              "operation_exit")]},
        {"op": "put_structure", "id": "node",
         "declaration": {"name": f"{package}.Node",
                         "fields": [{"name": "delta", "type": "I64"}],
                         "parents": [{"name": "base",
                                      "struct_impl_hash": local("base")}],
                         "field_access": "owner", "copy_policy": "structural"},
         "contract_hash": local("node_contract"), "representation_requirements": {}},
        {"op": "bind_structure", "name": f"{package}.Base", "structure": local("base"),
         "expected_structure": None},
        {"op": "bind_structure", "name": f"{package}.Node", "structure": local("node"),
         "expected_structure": None},
    ]


def bound_operation(op_id, name, signature, body, package, rules=None):
    """One bound operation under the package's associated-operation naming."""
    return [
        {"op": "put_contract", "id": f"{op_id}_contract", "rules": rules or []},
        {"op": "put_function", "id": op_id, "signature": signature,
         "canonical_body": body, "provided_contract": local(f"{op_id}_contract")},
        {"op": "put_interface", "id": f"{op_id}_api", "name": name,
         "public_contract": local(f"{op_id}_contract")},
        {"op": "bind", "interface": local(f"{op_id}_api"),
         "implementation": local(op_id), "expected_implementation": None},
    ]


def release_operations(package):
    """The consolidated example's operations: explicit receivers with an
    observed invariant boundary, ordered parent subobjects with a child rule
    over the parent path, and the conforming dynamic calls of the protocol."""
    return [
        # The observation boundary: the reader between the two writes only
        # observes a valid interval because the upper bound lands first.
        *bound_operation("stage_upper_first", f"{package}.Pair.stage_upper_first",
                         f"(self: &mut {package}.Pair) -> I64",
                         "{ self.right = 1000000000; self.observe(); self.left = 3; self.left }",
                         package),
        *bound_operation("observe", f"{package}.Pair.observe",
                         f"(self: &{package}.Pair) -> I64",
                         "{ self.left }", package),
        # The parent subobject: explicit parent initialization first, the
        # qualified parent path in a reader, and a parent-path write whose
        # guard re-establishes the child invariant.
        *bound_operation("make_node", f"{package}.Node.make",
                         f"(base_id: I64, delta: I64) -> {package}.Node",
                         f"{{ if base_id >= 0 && base_id <= 1000000000"
                         f" && delta <= 1000000000 {{"
                         f" let node = {package}::Node {{ base: {package}::Base {{ id: base_id }},"
                         f" delta: delta }};"
                         f" return node; }}"
                         f" return {package}::Node {{ base: {package}::Base {{ id: 0 }},"
                         f" delta: 0 }}; }}", package),
        *bound_operation("read_total", f"{package}.Node.read_total",
                         f"(self: &{package}.Node) -> I64",
                         "{ self.base.id + self.delta }", package),
        *bound_operation("bump_base", f"{package}.Node.bump_base",
                         f"(self: &mut {package}.Node, next: I64) -> I64",
                         "{ if next >= 0 && next <= 1000000000 { self.base.id = next; }"
                         " self.base.id }", package),
    ]


RELEASE_REQUIRES = ["amount >= 0", "amount <= 1000"]


def release_protocol_operations(package, pair):
    """The protocol, two exact implementations with distinct credit
    behaviors, and their per-provider refinement duties. The exact receiver
    revision arrives from the declarations batch."""
    operations = [
        {"op": "put_contract", "id": "peek_slot", "rules": [
            {"kind": "ensures", "predicate": "result >= 0"}]},
        {"op": "put_contract", "id": "credit_slot", "rules": [
            *[{"kind": "requires", "predicate": bound} for bound in RELEASE_REQUIRES],
            {"kind": "ensures", "predicate": "result >= 0"}]},
        {"op": "put_protocol", "id": "protocol", "name": f"{package}.Growth",
         "slots": [
             {"name": "peek", "signature": f'(self: {{"self":"shared"}}) -> I64',
              "public_contract": local("peek_slot")},
             {"name": "credit",
              "signature": f'(self: {{"self":"exclusive"}}, amount: I64) -> I64',
              "public_contract": local("credit_slot")},
         ]},
    ]
    for tag in ("a", "b"):
        operations.extend([
            {"op": "put_contract", "id": f"peek_provider_{tag}_contract", "rules": [
                {"kind": "ensures", "predicate": "result >= 0"},
                {"kind": "ensures", "predicate": "result <= 1000000000"}]},
            {"op": "put_function", "id": f"peek_provider_{tag}",
             "signature": f"(self: &{package}.Pair) -> I64",
             "canonical_body": "{ self.right }" if tag == "a"
             else "{ let value = self.right; value }",
             "provided_contract": local(f"peek_provider_{tag}_contract")},
            {"op": "put_contract", "id": f"credit_provider_{tag}_contract", "rules": [
                *[{"kind": "requires", "predicate": bound} for bound in RELEASE_REQUIRES],
                {"kind": "ensures", "predicate": "result >= 0"},
                {"kind": "ensures", "predicate": "result <= 1000000000"}]},
            {"op": "put_function", "id": f"credit_provider_{tag}",
             "signature": f"(self: &mut {package}.Pair, amount: I64) -> I64",
             "canonical_body":
                 "{ if self.right <= 999999000 - amount"
                 " { self.right = self.right + amount; } self.right }"
             if tag == "a" else
             "{ if self.right <= 999999000 - amount - amount"
             " { self.right = self.right + amount + amount; } self.right }",
             "provided_contract": local(f"credit_provider_{tag}_contract")},
            {"op": "put_protocol_implementation", "id": f"impl_{tag}",
             "protocol": local("protocol"), "structure": pair,
             "providers": {"peek": {"local": f"peek_provider_{tag}"},
                           "credit": {"local": f"credit_provider_{tag}"}}},
        ])
    return operations


def release_drivers(package, impl_a, impl_b):
    """The dispatch drivers and the executable entry point. Rule-less driver
    contracts keep the scalar-signature main inside the supported profile."""
    return [
        {"op": "put_contract", "id": "driver_contract", "rules": []},
        {"op": "put_function", "id": "grow_a",
         "signature": f"(held: {package}.Pair) -> I64",
         "canonical_body":
             "{ let h = protocol_handle(\"" + impl_a + "\", held);"
             " return h.credit(3); }",
         "provided_contract": local("driver_contract")},
        {"op": "put_interface", "id": "grow_a_api", "name": f"{package}.grow_a",
         "public_contract": local("driver_contract")},
        {"op": "bind", "interface": local("grow_a_api"),
         "implementation": local("grow_a"), "expected_implementation": None},
        {"op": "put_function", "id": "grow_b",
         "signature": f"(held: {package}.Pair) -> I64",
         "canonical_body":
             "{ let h = protocol_handle(\"" + impl_b + "\", held);"
             " return h.credit(3); }",
         "provided_contract": local("driver_contract")},
        {"op": "put_interface", "id": "grow_b_api", "name": f"{package}.grow_b",
         "public_contract": local("driver_contract")},
        {"op": "bind", "interface": local("grow_b_api"),
         "implementation": local("grow_b"), "expected_implementation": None},
        # Explicitly shared referenced state: two shared handles read one
        # receiver through their peek slots.
        {"op": "put_function", "id": "shared_pair",
         "signature": f"(held: {package}.Pair) -> I64",
         "canonical_body":
             "{ let h1 = protocol_handle(\"" + impl_a + "\", &held);"
             " let h2 = protocol_handle(\"" + impl_b + "\", &held);"
             " let first = h1.peek();"
             " let second = h2.peek();"
             " first + second }",
         "provided_contract": local("driver_contract")},
        {"op": "put_interface", "id": "shared_pair_api", "name": f"{package}.shared_pair",
         "public_contract": local("driver_contract")},
        {"op": "bind", "interface": local("shared_pair_api"),
         "implementation": local("shared_pair"), "expected_implementation": None},
        {"op": "put_function", "id": "main",
         "signature": "() -> ExitStatus",
         "canonical_body": """{
    let mut pair = release::Pair { left: 0, right: 0 };
    let observed = pair.stage_upper_first();
    if observed != 3 { return 1; }
    let first = grow_a(release::Pair { left: 0, right: 0 });
    let second = grow_b(release::Pair { left: 0, right: 0 });
    if first + second != 9 { return 2; }
    let shared = shared_pair(release::Pair { left: 1, right: 4 });
    if shared != 8 { return 3; }
    let mut node = make(2, 40);
    if node.read_total() != 42 { return 4; }
    if node.bump_base(7) != 7 { return 5; }
    0
}""",
         "provided_contract": local("driver_contract")},
        {"op": "put_interface", "id": "main_api", "name": f"{package}.main",
         "public_contract": local("driver_contract")},
        {"op": "bind", "interface": local("main_api"),
         "implementation": local("main"), "expected_implementation": None},
        {"op": "set_entry_point", "implementation": local("main"),
         "expected_implementation": None},
    ]


def check_release_evidence(executable, root, python):
    """C11 acceptance: the full production pipeline over an independently
    authored package that carries structures, explicit receivers, observed
    invariant boundaries, ordered parent subobjects, and conforming dynamic
    calls; the rejected violation with resolved state evidence; the
    unsupported required proof that blocks commit; fresh versus cached proof
    evidence across the contours; imports that reject forged structure and
    protocol references; a build that leaves package contents intact; and
    artifacts that omit an unreachable provider."""
    with server(executable, root / "release", python) as client:
        package = "release"
        workspace = client.call("create_package", {"name": package,
                                                   "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        declarations = client.call("apply_change_set",
                                   apply_request(wid, 0, "declarations",
                                                 release_declarations(package)))
        applied = client.call("apply_change_set",
                              apply_request(wid, declarations["revision"], "operations",
                                            release_operations(package)))
        protocol_batch = client.call("apply_change_set",
                                     apply_request(wid, applied["revision"], "protocol",
                                                   release_protocol_operations(
                                                       package,
                                                       declarations["identities"]["pair"])))
        impl_a = protocol_batch["identities"]["impl_a"]
        impl_b = protocol_batch["identities"]["impl_b"]
        drivers = client.call("apply_change_set",
                              apply_request(wid, protocol_batch["revision"], "drivers",
                                            release_drivers(package, impl_a, impl_b)))
        revision = drivers["revision"]

        # Demonstration (1): the verified passing structure contracts, with
        # every due obligation fresh on the first proof run.
        verified = client.call("verify_workspace", scope(workspace, revision))
        assert verified["report"]["ok"], verified
        report = verified["report"]["report"]
        assert report["status"] == "VERIFIED", report
        fresh_markers = verification_run_entries(report)
        assert fresh_markers and all(entry.get("evidence") == "fresh"
                                     for entry in fresh_markers), fresh_markers
        state_functions = {entry["impl_hash"]: entry["body"]
                           for entry in report["state_checks"]["functions"]}
        assert state_functions.get(applied["identities"]["stage_upper_first"]) == "verified"
        assert state_functions.get(applied["identities"]["bump_base"]) == "verified"
        refinements = {check["implementation_hash"]: check["evidence"]
                       for check in report.get("floating_checks") or []
                       if check["kind"] == "public_refinement"}
        assert len(refinements) == 4 and all(value == "fresh"
                                             for value in refinements.values()), refinements

        # Demonstration (2): the rejected violation carries resolved state
        # evidence at the observation boundary and blocks commit. The lower
        # write lands first, so the reader observes [3, 0].
        lower_first = client.call("apply_change_set", apply_request(wid, revision, "lower-first", [
            *bound_operation("stage_lower_first", f"{package}.Pair.stage_lower_first",
                             f"(self: &mut {package}.Pair) -> I64",
                             "{ self.left = 3; self.observe(); self.right = 5; self.left }",
                             package),
        ]))
        rejected = client.call("verify_workspace", scope(workspace, lower_first["revision"]))
        assert not rejected["report"]["ok"], rejected
        assert rejected["report"]["report"]["status"] == "REJECTED", rejected
        exposure, = [row for row in rejected["failures"]
                     if row["function"]["impl_hash"]
                     == lower_first["identities"]["stage_lower_first"]]
        assert exposure["kind"] == "state-invariant", rejected
        assert exposure["evidence"]["boundary"] == "observation", rejected
        assert exposure["evidence"]["status"] == "confirmed-contract", rejected
        blocked = client.call("commit_workspace", scope(workspace, lower_first["revision"]),
                              succeeds=False)
        assert blocked["code"] == "VerificationFailed", blocked

        # Demonstration (3): an unsupported required proof blocks commit; the
        # report names the callable whose contracted surface the state
        # contour cannot model. Removing the callable unblocks publication.
        annotated = client.call("apply_change_set", apply_request(
            wid, lower_first["revision"], "annotated", [
                {"op": "put_contract", "id": "annotated_contract", "rules": []},
                {"op": "put_function", "id": "annotated",
                 "signature": f"(self: &{package}.Pair) -> Bool",
                 "canonical_body": '{ let note = "unsupported note"; self.left <= self.right }',
                 "provided_contract": local("annotated_contract")},
            ]))
        unsupported = client.call("verify_workspace", scope(workspace, annotated["revision"]))
        assert not unsupported["report"]["ok"], unsupported
        entries = unsupported["report"]["report"].get("unsupported", [])
        assert any(entry.get("kind") == "state_program"
                   and entry.get("implementation_hash")
                   == annotated["identities"]["annotated"]
                   for entry in entries), entries
        blocked = client.call("commit_workspace", scope(workspace, annotated["revision"]),
                              succeeds=False)
        assert blocked["code"] == "VerificationFailed", blocked
        annotated_hash = read_object(
            client, object_uri(f"llmlang://workspace/{wid}", "functions",
                               annotated["identities"]["annotated"]))["content_hash"]
        cleaned = client.call("apply_change_set", apply_request(wid, annotated["revision"], "clean", [
            {"op": "remove_object", "table": "functions",
             "identity": annotated["identities"]["annotated"], "expected_hash": annotated_hash},
        ]))
        # Remove the rejected lower-first provider as well; the honest upper-
        # first staging is the surviving demonstration.
        lower_hash = read_object(
            client, object_uri(f"llmlang://workspace/{wid}", "functions",
                               lower_first["identities"]["stage_lower_first"]))["content_hash"]
        lower_api_hash = read_object(
            client, object_uri(f"llmlang://workspace/{wid}", "interfaces",
                               lower_first["identities"]["stage_lower_first_api"]))["content_hash"]
        final = client.call("apply_change_set", apply_request(wid, cleaned["revision"], "final", [
            {"op": "unbind", "name": "release.Pair.stage_lower_first", "arch": "", "os": "",
             "expected_implementation": lower_first["identities"]["stage_lower_first"]},
            {"op": "remove_object", "table": "functions",
             "identity": lower_first["identities"]["stage_lower_first"],
             "expected_hash": lower_hash},
            {"op": "remove_object", "table": "interfaces",
             "identity": lower_first["identities"]["stage_lower_first_api"],
             "expected_hash": lower_api_hash},
        ]))
        committed = client.call("commit_workspace", scope(workspace, final["revision"]))
        assert committed["snapshot_id"], committed

        # Round-trip through a fresh import; the committed rows arrive under
        # the same deterministic identities.
        with server(executable, root / "release-import", python) as fresh:
            loaded = fresh.call("import_package", {"path": committed["package_path"]})
            assert loaded["snapshot_id"] == committed["snapshot_id"]
            snapshot = f"llmlang://snapshot/{loaded['snapshot_id']}"
            protocol_row = read_object(fresh, object_uri(snapshot, "protocols",
                                                         protocol_batch["identities"]["protocol"]))
            assert protocol_row["row"]["name"] == f"{package}.Growth", protocol_row

            # A second, independently authored workspace with the same
            # batches reproduces the exact identities and the same snapshot:
            # the normal server path is deterministic end to end.
            twin = fresh.call("create_package", {"name": package,
                                                 "language_version": "1.5.8.0.0"})
            twid = twin["workspace_id"]
            fresh.call("apply_change_set", apply_request(
                twid, 0, "declarations", release_declarations(package, "1.0.1")))
            twin_applied = fresh.call("apply_change_set",
                                      apply_request(twid, 1, "operations",
                                                    release_operations(package)))
            assert twin_applied["identities"] == applied["identities"], twin_applied
            fresh.call("apply_change_set", apply_request(
                twid, 2, "protocol",
                release_protocol_operations(package, declarations["identities"]["pair"])))
            fresh.call("apply_change_set", apply_request(
                twid, 3, "drivers", release_drivers(package, impl_a, impl_b)))
            twin_committed = fresh.call("commit_workspace", scope(twin, 4))
            # The proof cache carries wall-clock run stamps and the twin
            # publishes as its own version, so snapshot ids differ; every
            # content table (everything the version digest does not touch)
            # is identical.
            for table in ("structures.json", "protocols.json",
                          "protocol_implementations.json", "functions.json",
                          "interfaces.json", "contract_rules.json"):
                assert (Path(twin_committed["package_path"]) / table).read_bytes() \
                    == (Path(committed["package_path"]) / table).read_bytes(), table

            # Imports reject forged references. The dump storage is
            # compressed and digest-indexed, so a tampered structure
            # declaration breaks the dump frame; a tampered package identity
            # breaks the recomputed snapshot identity.
            def forged(source, mutate, needle, error_code):
                target = root / "release-forged" / needle
                if target.exists():
                    for item in sorted(target.rglob("*"), reverse=True):
                        item.unlink() if item.is_file() else item.rmdir()
                target.mkdir(parents=True)
                for name, content in source.items():
                    (target / name).write_bytes(mutate(name, content))
                refused = fresh.call("import_package", {"path": str(target)}, succeeds=False)
                assert refused.get("code") == error_code, (needle, refused)

            files = {item.name: item.read_bytes()
                     for item in Path(committed["package_path"]).iterdir()}

            def flip_structure_declaration(name, content):
                if name == "structures.dump":
                    return content.replace(b"structural", b"forbidden", 1)
                return content

            forged(files, flip_structure_declaration, "structure", "ValidationFailed")

            def forge_package_identity(name, content):
                if name == "package.json":
                    metadata = json.loads(content)
                    metadata["snapshot_id"] = "sha256:" + "f" * 64
                    return json.dumps(metadata).encode()
                return content

            forged(files, forge_package_identity, "identity", "ValidationFailed")

        # Build the committed snapshot: the artifact keeps both handled
        # implementations, omits nothing reachable, and leaves the package
        # contents byte-identical.
        before = {item.name: item.read_bytes()
                  for item in Path(committed["package_path"]).iterdir()}
        built = client.call("build_package", {"snapshot_id": committed["snapshot_id"],
                                              "target": "linux-x86_64"})
        after = {item.name: item.read_bytes()
                 for item in Path(committed["package_path"]).iterdir()}
        assert before == after, "the build must leave package contents intact"
        retained = set(built["protocol_implementations"])
        assert retained == {impl_a, impl_b}, retained
        providers = {call["provider"]
                     for row in built["dispatch_calls"].values() for call in row}
        assert providers == {protocol_batch["identities"]["peek_provider_a"],
                             protocol_batch["identities"]["peek_provider_b"],
                             protocol_batch["identities"]["credit_provider_a"],
                             protocol_batch["identities"]["credit_provider_b"]}, providers
        run = subprocess.run([built["artifact"]], capture_output=True, timeout=60)
        assert run.returncode == 0, (run.returncode, run.stderr)

        # The ported example: the committed proof cache serves the imported
        # revision; the process cases run through the normal pipeline.
        client.call("import_package", {"path": str(DRAFT / "packages/builtin-classes")})
        imported = client.call("import_package",
                               {"path": str(DRAFT / "examples/0010-balance-transfer")})
        ported_snapshot = imported["snapshot_id"]
        reopened = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        ported = client.call("verify_workspace", scope(reopened))
        assert not ported["report"]["ok"], ported
        assert ported["report"]["report"]["status"] == "PROCESS_CASES_PENDING", ported
        # The evidence classification stays fail-closed on a fresh import;
        # whether the committed cache serves depends on the verifying
        # environment matching the authoring toolchain (the same-process
        # commit-import reuse is fixated by check_verification_runs).
        markers = verification_run_entries(ported["report"]["report"])
        assert markers, markers
        assert all(isinstance(entry.get("evidence"), str)
                   and (entry["evidence"] == "fresh"
                        or entry["evidence"].startswith("cached:"))
                   for entry in markers), markers
        imported_state = json.loads((root / "release" / "state.json").read_bytes())
        imported_runs = imported_state["snapshots"][ported_snapshot][
            "tables"]["verification_runs"]
        disk_runs = json.loads(
            (DRAFT / "examples/0010-balance-transfer/verification_runs.json").read_text())

        def obligation_hashes(rows):
            values = list(rows.values()) if isinstance(rows, dict) else list(rows)
            hashes = set()
            for row in values:
                for key in ("obligationHash", "obligation_hash"):
                    if key in row:
                        hashes.add(row[key])
            return hashes

        # The committed rows must all travel with the package; the import
        # workspace's own re-verification may add fresh rows on top.
        disk_hashes = obligation_hashes(disk_runs)
        assert disk_hashes <= obligation_hashes(imported_runs), \
            "the committed runs must travel with the package"
        assert len(disk_runs) == 7, len(disk_runs)
        tested = client.call("verify_workspace",
                             {**scope(reopened), "run_process_cases": True})
        assert tested["report"]["ok"], tested
        assert tested["report"]["report"]["status"] == "PARTIALLY_VERIFIED_AND_TESTED", tested


def exercise(executable, root, python):
    state = root / "author"
    with server(executable, state, python) as client:
        check_documentation(client)
        check_program_contracts(client, state)
        check_scalar_source(client)
        check_contract_reuse(client)
        check_source_arithmetic(client)
        check_structure_authoring(executable, root, python)
        check_structure_records(executable, root, python)
        check_structure_operations(executable, root, python)
        check_state_verification(executable, root, python)
        check_verification_runs(executable, root, python)
        check_composition(executable, root, python)
        check_inheritance(executable, root, python)
        check_managed_regions(executable, root, python)
        check_protocol_conformance(executable, root, python)
        check_dynamic_dispatch(executable, root, python)
        check_release_evidence(executable, root, python)
        templates = client.request("resources/templates/list")["resourceTemplates"]
        workspace_template = next(template["uriTemplate"] for template in templates
                                  if template["name"] == "workspace")
        tools = {tool["name"]: tool for tool in client.request("tools/list")["tools"]}
        names = {
            "create_package", "open_workspace", "inspect_workspace", "apply_change_set",
            "verify_workspace", "commit_workspace", "build_package", "import_package",
        }
        assert names <= tools.keys(), tools
        for tool in tools.values():
            assert tool["inputSchema"]["type"] == "object", tool
            assert tool["outputSchema"]["type"] == "object", tool
        check_scalar_builtin_access(client)
        workspace = create(client, "demo")
        args = apply_request(workspace["workspace_id"], workspace["revision"], "first", first_operations())
        applied = client.call("apply_change_set", args)
        assert applied["revision"] == workspace["revision"] + 1, applied
        check_rejected_edits(client, workspace, applied, args)
        identities = applied["identities"]
        stored = json.loads((state / "state.json").read_bytes())
        assert stored["workspaces"][workspace["workspace_id"]]["program"]["tables"]["functions"], stored
        workspace_uri = workspace_template.format(workspace_id=workspace["workspace_id"])
        main = read_object(client, f"{workspace_uri}/object/functions/{identities['main']}")
        helper = read_object(client, f"{workspace_uri}/object/functions/{identities['add']}")
        assert any(link["uri"].endswith(f"/functions/{identities['add']}") for link in main["outgoing"]), main
        assert any(link["uri"].endswith(f"/functions/{identities['main']}") for link in helper["incoming"]), helper
        content_hashes = {"add": helper["content_hash"], "main": main["content_hash"]}

        assert client.call("apply_change_set", args) == applied
        verified = client.call("verify_workspace", scope(workspace, applied["revision"]))
        assert verified["report"]["ok"], verified
        stale = client.call("commit_workspace", scope(workspace), succeeds=False)
        assert stale["code"] == "StaleRevision" and "verification" not in stale, stale

        bad = create(client, "incorrect")
        bad_version = client.call("apply_change_set", apply_request(
            bad["workspace_id"], bad["revision"], "bad", first_operations(result=41),
        ))
        rejected = client.call("verify_workspace", scope(bad, bad_version["revision"]))
        assert not rejected["report"]["ok"], rejected

        second = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], applied["revision"], "second", second_operations(identities, content_hashes),
        ))
        assert second["identities"]["add_v2"] != identities["add"], second
        new_main = read_object(client, f"{workspace_uri}/object/functions/{second['identities']['main_v2']}")
        assert second["identities"]["add_v2"] in json.dumps(new_main), new_main

        bind = {
            "op": "bind", "interface": second["identities"]["public_v2"],
            "implementation": second["identities"]["main_v2"], "expected_implementation": None,
        }
        invalid = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], second["revision"], "bad-target", [{**bind, "arch": "armv7", "os": "linux"}],
        ), succeeds=False)
        assert invalid["code"] == "InvalidArguments", invalid
        variants = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], second["revision"], "target", [{**bind, "arch": "x86_64", "os": "linux"}, {**bind, "os": "linux"}],
        ))
        assert {(row["arch"], row["os"]) for row in variants["exports"]} == {("", ""), ("x86_64", "linux"), ("", "linux")}, variants
        removed = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], variants["revision"], "remove-target", [{
                "op": "unbind", "name": "main", "arch": "x86_64", "os": "linux",
                "expected_implementation": bind["implementation"],
            }],
        ))
        assert {(row["arch"], row["os"]) for row in removed["exports"]} == {("", ""), ("", "linux")}, removed
        assert not list((state / "packages").iterdir())
        assert not (state / "pending-package").exists()
        stored = json.loads((state / "state.json").read_bytes())
        assert stored["workspaces"][workspace["workspace_id"]]["program"]["tables"]["functions"], stored

    with server(executable, state, python) as client:
        reopened = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert reopened["revision"] == removed["revision"]
        check_committed_library(client, executable, root, python)

    # A fresh CLI session discovers the same schemas and reads the saved workspace.
    command = [sys.executable, "-B", CLIENT]
    launch = ["--server", executable, "--state-dir", state, "--python", python]
    listed = subprocess.check_output([*command, "tools/list", *launch], timeout=10)
    assert json.loads(listed)["tools"] == list(tools.values())
    saved = subprocess.check_output(
        [*command, "resources/read", "-", *launch], input=json.dumps({"uri": workspace_uri}),
        text=True, timeout=10,
    )
    assert json.loads(json.loads(saved)["contents"][0]["text"])["revision"] == removed["revision"]

    narrowing_state = root / "narrowing-state"
    with server(executable, narrowing_state, python) as client:
        check_integer_narrowing(client, root, narrowing_state, executable, python)

    floating_state = root / "floating-state"
    with server(executable, floating_state, python) as client:
        check_floating_contracts(client, floating_state)
        check_floating_calls(client)
        check_f80(client, root)
        check_f80_integer(client, executable, root, floating_state, python)
        check_function_targets(client)

    print("MCP editing, verification, publication, and compilation checks passed")

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--python", default="python3")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="llmlang-mcp-e2e-") as directory:
        exercise(args.executable.resolve(), Path(directory), args.python)


if __name__ == "__main__":
    main()
