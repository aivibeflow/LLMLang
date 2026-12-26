"""Exercise llmlang-server through MCP Streamable HTTP.

Run with the built server executable as the first argument. Every session
attaches to a detached daemon that the suite manages for its state directory,
and the suite stops those daemons when it ends. Run a group with
--suite NAME; the default runs all groups. Within a group, a daemon serves
one state directory, so blocks run against the same
daemon when they share a catalog and every session for that directory reuses
it. Isolated catalogs remain only where a block genuinely needs a different
daemon argument tuple or a catalog with different contents (the persisted
restart catalog on the json store, the proof-free reload catalog, the seeded
unproved-build and json-store catalogs, the solver-recovery, solver-free, and
wrapped-compiler catalogs). The server process inherits
the verifier and compiler tool paths from the test environment.
"""

import argparse
import hashlib
from contextlib import contextmanager
import json
import os
import re
from pathlib import Path
from shutil import copyfile, copytree
import signal
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

CLIENT = Path(__file__).resolve().parents[1] / "mcp_client.py"
DRAFT = CLIENT.parents[2]
sys.path.insert(0, str(CLIENT.parent))
from mcp_client import DEFAULT_TIMEOUT, RpcError, connect_http, ensure_daemon, read_endpoint
from mcp_test_daemon import daemon
import run_timing

if __name__ == "__main__":
    # The target modules import this file by name. Reuse the running script
    # module so every block shares one suite daemon registry.
    sys.modules.setdefault("mcp_e2e", sys.modules[__name__])


class TestSession:
    def __init__(self, client, state_dir=None):
        self.client = client
        self.state_dir = state_dir

    def install_archives(self, *archives, target="linux-x86_64"):
        directory = Path(self.state_dir) / "native-libraries" / target
        directory.mkdir(parents=True, exist_ok=True)
        for archive in archives:
            archive = Path(archive)
            copyfile(archive, directory / archive.name)

    def request(self, method, **params):
        with run_timing.step("mcp", method):
            return self.client.request(method, **params)

    def call(self, name, arguments, *, succeeds=True):
        with run_timing.step("mcp", name):
            result = self.client.call_tool(name, arguments)
            assert result.get("isError", False) == (not succeeds), (name, result)
            if succeeds:
                assert "structuredContent" in result, result
                return result["structuredContent"]
            if "structuredContent" in result:
                return result["structuredContent"]
            return json.loads(result["content"][0]["text"])


SUITE_DAEMONS = {}
DAEMON_STOP_TIMEOUT = 10.0


def suite_daemon(executable, state_dir, state_store="memory"):
    """Ensure a suite-owned daemon serves the state directory and connect to it.

    The suite registry keys detached daemons by resolved state directory.
    Every session for that directory reuses one daemon through ensure_daemon,
    and the suite terminates all registered daemons when it finishes. A block
    that must observe a different daemon argument tuple (a different state
    store, a broken solver in the environment, a wrapped compiler) or a
    catalog with different contents keeps its own state directory and
    therefore its own registered daemon.
    """
    key = str(Path(state_dir).resolve())
    registered = SUITE_DAEMONS.get(key)
    assert registered is None or registered["store"] == state_store, (
        key, registered and registered["store"], state_store)
    url, token = ensure_daemon(state_dir, executable, args=("--state-store", state_store))
    endpoint = read_endpoint(state_dir)
    SUITE_DAEMONS[key] = {
        "path": Path(state_dir), "pid": endpoint["pid"], "store": state_store,
    }
    return url, token


def stop_daemon(entry, timeout=DAEMON_STOP_TIMEOUT):
    """Terminate one suite daemon gracefully and confirm its endpoint removal."""
    path, pid = entry["path"], entry["pid"]
    try:
        os.kill(pid, signal.SIGTERM)
    except ProcessLookupError:
        pass
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if not (path / "endpoint").exists():
            break
        time.sleep(0.05)
    else:
        os.kill(pid, signal.SIGKILL)
        raise AssertionError(f"Daemon {pid} kept its endpoint file in {path} for over {timeout}s")
    while time.monotonic() < deadline:
        try:
            done, _ = os.waitpid(pid, os.WNOHANG)
        except ChildProcessError:
            return  # Not a child of this process; nothing left to reap.
        if done == pid:
            return
        time.sleep(0.05)
    os.kill(pid, signal.SIGKILL)
    try:
        os.waitpid(pid, 0)
    except ChildProcessError:
        return
    raise AssertionError(f"Daemon {pid} in {path} ignored SIGTERM for over {timeout}s")


def stop_suite_daemon(state_dir):
    """Stop one registered suite daemon early and forget it.

    Blocks that must restart their daemon (persisted-verification history)
    stop the suite-owned process before starting a replacement; the
    replacement manages its own lifetime.
    """
    entry = SUITE_DAEMONS.pop(str(Path(state_dir).resolve()), None)
    if entry is not None:
        stop_daemon(entry)


def shutdown_suite_daemons():
    """Stop every daemon the suite started; report without masking failures."""
    failures = []
    for key, entry in SUITE_DAEMONS.items():
        try:
            stop_daemon(entry)
        except (AssertionError, OSError) as error:
            failures.append(f"{key}: {error}")
    SUITE_DAEMONS.clear()
    if not failures:
        return
    message = "Suite daemon shutdown failures:\n" + "\n".join(failures)
    if sys.exc_info()[0] is not None:
        print(f"mcp_e2e: {message}", file=sys.stderr)
    else:
        raise AssertionError(message)


@contextmanager
def server(executable, state_dir, *, state_store="memory", timeout=DEFAULT_TIMEOUT):
    url, token = suite_daemon(executable, state_dir, state_store)
    with connect_http(url, token=token, timeout=timeout) as client:
        assert {"tools", "resources"} <= client.server["capabilities"].keys(), client.server
        assert client.request("ping") == {}
        yield TestSession(client, state_dir)


def local(name):
    return {"local": name}


def unique_version(base, block_key):
    """Deterministic publication version for blocks that share one catalog.

    commit_workspace renames a package into packages/<name>/<version> and
    rejects an existing directory even when the snapshot is identical, so two
    blocks publishing the same package name into one shared catalog must not
    reuse a version. The deterministic block-key suffix keeps every
    publication unique without reordering blocks.
    """
    return f"{base}-{block_key}"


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


def published_verification_obligations(package):
    runs = json.loads((package / "verification_runs.json").read_text())
    verified = {row["obligationHash"] for row in runs if row["status"] == "VERIFIED"}
    obligations = json.loads((package / "verification_obligations.json").read_text())
    return {(row["callerImplHash"], row["kind"]) for row in obligations
            if row["obligationHash"] in verified}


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
            "op": "pin_dependency", "name": "unavailable", "version": "1.0.0",
            "expected_version": None,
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


def check_retired_io_primitives(client):
    workspace = client.call("create_package", {"name": "builtin", "language_version": "2.5.8.1.1"})
    workspace_id = workspace["workspace_id"]
    for primitive in ("file_open", "file_read", "file_write", "file_seek", "file_close", "write_utf8"):
        name = f"builtin__{primitive}"
        result = client.call("apply_change_set", apply_request(workspace_id, 0, name, [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "retired", "signature": "() -> Unit",
             "canonical_body": f"{{ {name}(); }}", "provided_contract": local("plain")},
        ]), succeeds=False)
        assert result["code"] == "ValidationFailed", result
        assert result["message"] == f"{name} has been retired. Use stdlib.io", result
    assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == 0


def read_object(client, uri):
    result = client.request("resources/read", uri=uri)
    assert result["contents"][0]["uri"] == uri, result
    return json.loads(result["contents"][0]["text"])


def published_verification_runs(package):
    package = Path(package)
    runs = json.loads((package / "verification_runs.json").read_text())
    obligations = {row["obligationHash"]: row for row in
                   json.loads((package / "verification_obligations.json").read_text())}
    return [(run, obligations[run["obligationHash"]]) for run in runs]


def check_portable_integer_interface_contracts(executable, root):
    edition = "2.5.8.1.1"
    package = "portable_integer_providers"
    cases = (("weak", 37, []), ("bounded", 81, [{"kind": "ensures", "predicate": "result >= 0"}]))
    with server(executable, root / "providers") as client:
        workspace = client.call("create_package", {"name": package, "language_version": edition})
        operations = [{"op": "set_version", "version": "1", "expected_version": None}]
        for name, value, rules in cases:
            operations.extend([
                {"op": "put_contract", "id": name + "_provided",
                 "rules": [{"kind": "ensures", "predicate": f"result == {value}"}]},
                {"op": "put_contract", "id": name + "_public", "rules": rules},
                {"op": "put_function", "id": name, "signature": "() -> I32",
                 "canonical_body": f"{{ return {value}i32; }}", "provided_contract": local(name + "_provided")},
                {"op": "put_interface", "id": name + "_api", "name": name,
                 "public_contract": local(name + "_public")},
                {"op": "bind", "interface": local(name + "_api"), "implementation": local(name),
                 "expected_implementation": None},
            ])
        operations.extend([
            {"op": "put_interface", "id": "variant_api", "name": "variant",
             "public_contract": local("bounded_public")},
            {"op": "bind", "interface": local("variant_api"), "implementation": local("weak"),
             "expected_implementation": None},
            {"op": "bind", "interface": local("variant_api"), "implementation": local("bounded"),
             "expected_implementation": None, "arch": "aarch64", "os": "macos"},
        ])
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, package, operations))
        pins = edited["identities"]
        assert pins["weak"] != pins["bounded"], pins
        provider_report = client.call("verify_workspace", scope(edited))["report"]
        assert provider_report["ok"], provider_report
        report = provider_report["report"]
        verified = {
            (identity["implementation_hash"], identity["required_or_public_contract_hash"])
            for check in report["checks"]
            if check["body"] == check["refinement"] == "verified"
            if (identity := report["identities"][check["function"]])
        }
        expected_providers = {(pins[name], pins[name + "_public"]) for name, _, _ in cases}
        expected_providers.add((pins["weak"], pins["bounded_public"]))
        assert expected_providers <= verified, verified
        published = client.call("commit_workspace", scope(edited))

    with server(executable, root / "consumers") as client:
        restored = client.call("import_package", {"path": published["package_path"]})
        assert restored["snapshot_id"] == published["snapshot_id"], restored
        def author_caller(name, body, goal):
            workspace = client.call("create_package", {"name": name, "language_version": edition})
            return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "pin_dependency", "name": package, "version": restored["version"],
                 "expected_version": None},
                {"op": "put_contract", "id": "goal", "rules": [{"kind": "ensures", "predicate": goal}]},
                {"op": "put_function", "id": "probe", "signature": "() -> I32",
                 "canonical_body": body, "provided_contract": local("goal")},
                {"op": "put_interface", "id": "probe_api", "name": "probe", "public_contract": local("goal")},
                {"op": "bind", "interface": local("probe_api"), "implementation": local("probe"),
                 "expected_implementation": None},
            ]))

        mismatches = []
        for form in ("qualified", "pinned"):
            for label, callee, goal, expected in (
                ("public", "bounded", "result >= 0", True),
                ("plain", "weak", "result >= 0", False),
                ("literal", "bounded", "result == 81", False),
            ):
                name = f"portable_{form}_{label}"
                required = pins[callee + "_public"]
                body = (f"{{ {package}::{callee}() }}" if form == "qualified" else
                        f'{{ return call("{pins[callee]}", "{required}"); }}')
                edited = author_caller(name, body, goal)
                result = client.call("verify_workspace", scope(edited))["report"]
                report = result["report"]
                committed = client.call("commit_workspace", scope(edited), succeeds=result["ok"])
                pin = {"caller_impl_hash": edited["identities"]["probe"],
                       "callee_impl_hash": pins[callee], "required_contract_hash": required}
                if result["ok"] != expected or pin not in report.get("calls", []):
                    mismatches.append((name, report["status"], report.get("calls", [])))
                if not result["ok"]:
                    assert committed["code"] == "VerificationFailed", committed["message"]
        variant = f"{package}::variant()"
        portable = author_caller("portable_variant_bare_public", f"{{ {variant} }}", "result >= 0")
        result = client.call("verify_workspace", scope(portable))
        assert result["report"]["ok"] and len(result["run_ids"]) == 2, result
        client.call("commit_workspace", scope(portable))
        for name, body, goal, code, reason in (
            ("portable_variant_bare", f"{{ {variant} }}", "result == 37",
             "VerificationFailed", "conditional portable caller did not verify"),
            ("portable_variant_conditional", f"{{ if true {{ {variant} }} else {{ 0i32 }} }}", "result == 37",
             "UnsupportedProfile", "same implementation on every supported target"),
            ("portable_variant_public", f"{{ if true {{ {variant} }} else {{ 0i32 }} }}", "result >= 0",
             "UnsupportedProfile", "same implementation on every supported target"),
        ):
            edited = author_caller(name, body, goal)
            for method in ("verify_workspace", "commit_workspace"):
                result = client.client.call_tool(method, scope(edited))
                refusal = result.get("structuredContent") or json.loads(result["content"][0]["text"])
                if (not result.get("isError") or refusal.get("code") != code
                        or reason not in refusal.get("message", "")):
                    mismatches.append((name, method, refusal.get("code"), refusal.get("message")))
        floating = author_caller("target_variant_with_float",
                                 f"{{ if 1.0f64 < 2.0f64 {{ {variant} }} else {{ 37i32 }} }}",
                                 "result == 37")
        result = client.call("verify_workspace", scope(floating))["report"]
        assert result["ok"], result
        assert any(check["implementation_hash"] == floating["identities"]["probe"]
                   and check["kind"] == "body_conformance" and check["status"] == "VERIFIED"
                   for check in result["report"]["floating_checks"]), result
        assert not mismatches, mismatches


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


def check_documentation(client):
    prefix = "llmlang://doc/"
    pages = {
        "bootstrap.md": "docs/bootstrap.md",
        "server.md": "docs/server.md",
        "lang.md": "docs/lang.md",
        "examples.md": "examples/README.md",
        "native-package-authoring.md": "docs/native-package-authoring.md",
        "example-publishing.md": "docs/example-publishing.md",
        "toolchain-environment.md": "docs/toolchain-environment.md",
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


def check_unsigned_abs_contract(client, package, snapshot):
    interfaces = json.loads((package / "interfaces.json").read_text())
    interface = next(row for row in interfaces if row["name"] == "stdlib.unsigned_abs")
    bindings = json.loads((package / "bindings.json").read_text())
    implementation = next(row["implHash"] for row in bindings
                          if row["interfaceHash"] == interface["interfaceHash"])
    functions = json.loads((package / "functions.json").read_text())
    source = next(row["canonicalBody"] for row in functions if row["implHash"] == implementation)
    mutant_source = source.replace("one_less + 1u64", "one_less")
    assert mutant_source != source
    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    report = client.call("verify_workspace", scope(workspace))["report"]["report"]
    proof, = (row for row in report["checks"]
              if report["identities"][row["function"]]["implementation_hash"] == implementation)
    assert proof["body"] == proof["refinement"] == "verified", proof

    mutant = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, "unsigned-abs-off-by-one", [
            {"op": "set_version", "version": "test-unsigned-abs", "expected_version": workspace["version"]},
            {"op": "put_function", "id": "mutant", "signature": "(value: I64) -> U64",
             "canonical_body": mutant_source, "provided_contract": interface["publicContractHash"]},
            {"op": "bind", "interface": interface["interfaceHash"], "implementation": local("mutant"),
             "expected_implementation": implementation},
        ]))
    rejected = client.call("commit_workspace", scope(mutant), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failure, = rejected["verification"]["failures"]
    assert failure["kind"] == "body-postcondition", failure
    counterexample = failure["evidence"]
    assert counterexample["status"] == "confirmed-source", counterexample
    assert counterexample["arguments"]["value"] < 0, counterexample


def check_program_contracts(client, state, *, execute_process_cases=False):
    for name in ("builtin", "syscalls", "darwin_io", "stdlib"):
        package = DRAFT / "packages" / name
        imported = client.call("import_package", {"path": str(package)})
        expected = json.loads((package / "package.json").read_text())
        assert imported["snapshot_id"] == expected["snapshot_id"], imported
        if name == "builtin":
            check_primitive_boundaries(client, imported["snapshot_id"])
        if name == "stdlib":
            check_unsigned_abs_contract(client, package, imported["snapshot_id"])
    workspaces = {}
    for name, scalar_proof_count, sequence_predicates in (
        ("0001-hello-world", 0, ()),
        ("0002-echo", 0, ("appends_bytes_within_capacity(output, input)",
                         "joins_byte_sequences(values, separator)",
                         "moves_to_vector_tail(output, value)")),
        ("0003-calculator", 5, ()),
        ("0010-balance-transfer", 4, ()),
    ):
        has_formal_proofs = bool(scalar_proof_count or sequence_predicates)
        package = DRAFT / "examples" / name
        imported = client.call("import_package", {"path": str(package)})
        workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        workspaces[name] = workspace
        result = client.call("verify_workspace", scope(workspace))["report"]
        pending = result["report"]
        assert pending["formal_status"] == ("PARTIALLY_VERIFIED" if has_formal_proofs else "ASSUMPTIONS_RECORDED"), pending
        assert pending["primitive_boundaries"]
        assert all(row["status"] == "ASSUMED" for row in pending["primitive_boundaries"])
        syscalls = {row["syscall_contract"]["entry"]["syscall"] for row in pending["syscall_boundaries"]}
        expected_syscalls = {"fcntl", "write"}
        if name == "0003-calculator":
            expected_syscalls.add("read")
        assert expected_syscalls <= syscalls, pending["syscall_boundaries"]
        assert len(pending["checks"]) == scalar_proof_count, pending
        assert all(row["body"] == row["refinement"] == "verified" for row in pending["checks"])
        if sequence_predicates:
            sequence_proofs = pending["sequence_checks"]
            expected_sequence_proofs = {(kind, predicate) for predicate in sequence_predicates
                                        for kind in ("body_conformance", "call_refinement")}
            assert len(sequence_proofs) == len(expected_sequence_proofs), sequence_proofs
            assert {(row["kind"], row["predicate"]) for row in sequence_proofs
                    if row["status"] == "VERIFIED"} == expected_sequence_proofs, sequence_proofs
        if execute_process_cases:
            assert not result["ok"] and pending["status"] == "PROCESS_CASES_PENDING", pending
            assert pending["process_status"] == "NOT_RUN"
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
                "PARTIALLY_VERIFIED_AND_TESTED" if has_formal_proofs else "TESTED_WITH_ASSUMPTIONS"
            ), report
            assert report["report"]["process_status"] == "PASSED"
            assert all(row["status"] == "PASSED" for row in report["report"]["process_cases"])

    if execute_process_cases:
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
            {"op": "set_version", "version": "0.3.0", "expected_version": workspace["version"]},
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
    }, {"op": "set_version", "version": "0.3.0", "expected_version": workspace["version"]}]))
    refused = client.call("commit_workspace", scope(changes), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    rejected = refused["verification"]
    assert rejected["report"]["report"]["status"] == "REJECTED", rejected
    assert any(item["function"]["impl_hash"] == changes["identities"]["broken"]
               and item["kind"] == "body-postcondition"
               and item["contract"]["contract_hash"] == core["providedContractHash"]
               for item in rejected["failures"]), rejected
    assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["state"] == "open"

    if execute_process_cases:
        main = next(row for row in functions if "Reconcile the candidate balances" in row["canonicalBody"])
        binding, = json.loads((DRAFT / "examples/0010-balance-transfer/bindings.json").read_text())
        body = main["canonicalBody"].replace(
            '(&b"committed"[..], (source_after, destination_after, &entry[..]), 0)',
            '(&b"committed"[..], (source_after, destination, &entry[..]), 0)',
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
        assert not (state / "packages" / "0010-balance-transfer" / "0.3.0").exists()


def check_stdlib_read_prefix(client):
    stdlib = DRAFT / "packages" / "stdlib"
    snapshot = json.loads((stdlib / "package.json").read_text())["snapshot_id"]
    interface, = (row for row in json.loads((stdlib / "interfaces.json").read_text())
                  if row["name"] == "stdlib.io.read")
    binding, = (row for row in json.loads((stdlib / "bindings.json").read_text())
                if row["interfaceHash"] == interface["interfaceHash"] and (row["arch"], row["os"]) == ("x86_64", "linux"))
    original, = (row for row in json.loads((stdlib / "functions.json").read_text())
                 if row["implHash"] == binding["implHash"])
    signature, = (row["functionSignatureContent"]
                  for row in json.loads((stdlib / "function_signatures.json").read_text())
                  if row["functionSignatureHash"] == original["functionSignatureHash"])
    predicate = "read_writes_prefix(dst)"
    contract_hash = interface["publicContractHash"]
    assert contract_hash == original["providedContractHash"]
    rule, = (row for row in json.loads((stdlib / "contract_rules.json").read_text())
             if row["contractHash"] == contract_hash and row["kind"] == "ensures"
             and row["predicate"] == {"expression": predicate})
    proved = {row["obligationHash"] for row in json.loads((stdlib / "verification_runs.json").read_text())
              if row["status"] == "PROVED_UNDER_ASSUMPTION"}
    stored = {row["kind"] for row in json.loads((stdlib / "verification_obligations.json").read_text())
              if row["callerImplHash"] == original["implHash"] and row["obligationHash"] in proved}
    assert {"body_conformance", "public_refinement"} <= stored, stored

    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    accepted = client.call("verify_workspace", scope(workspace))["report"]
    assert accepted["ok"], accepted
    checks = [row for row in accepted["report"]["syscall_checks"]
              if row["implementation_hash"] == original["implHash"] and row["predicate"] == predicate]
    assert {row["kind"] for row in checks} >= {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "PROVED_UNDER_ASSUMPTION" and row["rule_hash"] == rule["ruleHash"]
               for row in checks), checks
    assumed_read, = (row for row in accepted["report"]["syscall_boundaries"]
                     if row["syscall_contract"]["entry"]["syscall"] == "read" and row["status"] == "ASSUMED")
    assert all(row["syscall_contract_hash"] == assumed_read["syscall_contract_hash"] for row in checks), checks
    assert all("length_primitive_contract_hash" not in row for row in checks), checks

    portable = client.call("create_package", {"name": "portable-read", "language_version": "2.5.8.1.1"})
    forwarded = client.call("apply_change_set", apply_request(portable["workspace_id"], 0, "forward-read", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "stdlib", "version": workspace["version"], "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "read", "signature": signature,
         "canonical_body": "{ stdlib::io::read(file, dst) }", "provided_contract": local("plain")},
        {"op": "put_interface", "id": "api", "name": "read", "public_contract": local("plain")},
        {"op": "bind", "interface": local("api"), "implementation": local("read"), "expected_implementation": None},
    ]))
    portable_report = client.call("verify_workspace", scope(forwarded))["report"]
    assert portable_report["ok"], portable_report
    assert all(row["implementation_hash"] != forwarded["identities"]["read"]
               for row in portable_report["report"].get("syscall_checks", [])), portable_report
    client.call("commit_workspace", scope(forwarded))

    from libc_fixtures import export, publish_package
    shadow = publish_package(client.call, "slice", {}, [
        {**operation, "arch": "", "os": ""} if operation["op"] in {"put_function", "bind"} else operation
        for operation in export("slice.len", "(value: ByteSlice) -> Usize", "{ 0 }")
    ])
    shadowed = client.call("open_workspace", {"snapshot_id": snapshot})
    shadowed = client.call("apply_change_set", apply_request(
        shadowed["workspace_id"], shadowed["revision"], "shadow-read-length", [
            {"op": "pin_dependency", "name": "slice", "version": shadow["version"],
             "expected_version": None},
        ],
    ))
    shadow_report = client.call("verify_workspace", scope(shadowed))["report"]
    assert not shadow_report["ok"], shadow_report
    assert not any(row.get("predicate") == predicate
                   for row in shadow_report["report"].get("syscall_checks", [])), shadow_report

    body, replacements = re.subn(r"\bOk\s*\(\s*(?:\w+\s*::\s*)+Bytes\s*\(",
                                 lambda match: "if result < count as I64 { dst[result as Usize] = 90u8; } " + match[0],
                                 original["canonicalBody"])
    assert replacements == 1, body
    workspace_id = workspace["workspace_id"]
    old_uri = f"llmlang://workspace/{workspace_id}/object/functions/{original['implHash']}"
    changed = client.call("apply_change_set", apply_request(workspace_id, 0, "write-read-suffix", [
        {"op": "set_version", "version": "test-read-prefix-violation", "expected_version": workspace["version"]},
        {"op": "put_function", "id": "bad_read", "signature": signature, "canonical_body": body,
         "provided_contract": contract_hash, "arch": binding["arch"], "os": binding["os"]},
        {"op": "bind", "interface": interface["interfaceHash"], "implementation": local("bad_read"),
         "expected_implementation": original["implHash"], "arch": binding["arch"], "os": binding["os"]},
        {"op": "remove_object", "table": "functions", "identity": original["implHash"],
         "expected_hash": read_object(client, old_uri)["content_hash"]},
    ]))
    refused = client.call("commit_workspace", scope(changed), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    rejected = refused["verification"]
    report = rejected["report"]["report"]
    assert report["status"] == "REJECTED" and not report.get("unsupported"), report
    assert any(failure["kind"] == "read-writes-outside-prefix"
               and failure["function"]["impl_hash"] == changed["identities"]["bad_read"]
               and failure["evidence"]["counterexample"]
               == {"dst_len": 2, "bytes_read": 1, "index": 1, "value_before": 0, "value_after": 90}
               for failure in rejected["failures"]), rejected


def check_transitive_cleanup_obligation(client):
    stdlib = DRAFT / "packages" / "stdlib"
    version = json.loads((stdlib / "package.json").read_text())["selection"]["version"]
    stdout, = (row["interfaceHash"] for row in json.loads((stdlib / "interfaces.json").read_text())
               if row["name"] == "stdlib.io.stdout")
    stdout_impl, = (row["implHash"] for row in json.loads((stdlib / "bindings.json").read_text())
                    if row["interfaceHash"] == stdout and (row["arch"], row["os"]) == ("x86_64", "linux"))
    workspace = client.call("create_package", {"name": "cleanup-scope", "language_version": "2.5.8.1.1"})
    workspace_id = workspace["workspace_id"]
    helper = client.call("apply_change_set", apply_request(workspace_id, 0, "plain-cleanup-helper", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "stdlib", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "touch", "signature": "() -> I64",
         "canonical_body": "{ let _ = stdlib::io::stdout(); 9i64 }",
         "provided_contract": local("plain")},
    ]))
    preview = client.call("verify_workspace", scope(helper))["report"]
    assert preview["ok"], preview

    helper_impl = helper["identities"]["touch"]
    helper_contract = helper["identities"]["plain"]
    claimed = client.call("apply_change_set", apply_request(workspace_id, helper["revision"], "require-proof", [
        contract("claim", 9),
        {"op": "put_function", "id": "claimed", "signature": "(arg: ByteSlice) -> I64",
         "canonical_body": f'{{ return call("{helper_impl}", "{helper_contract}"); }}',
         "provided_contract": local("claim")},
    ]))
    blocked = client.call("verify_workspace", scope(claimed))["report"]
    assert not blocked["ok"], blocked
    assert any(row["kind"] == "structure_cleanup" and row["implementation_hash"] == stdout_impl
               for row in blocked["report"]["unsupported"]), blocked


def check_primitive_boundaries(client, snapshot):
    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    accepted = client.call("verify_workspace", scope(workspace))
    report = accepted["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED" and not report["checks"], report
    boundaries = report["primitive_boundaries"]
    registry = json.loads((DRAFT / "src/server/primitive_contracts.json").read_text())["contracts"]
    wrappers = json.loads((DRAFT / "packages/builtin/functions.json").read_text())
    assert {row["implementation_hash"]: row["primitive"] for row in boundaries} == {
        row["implHash"]: re.search(r"\bbuiltin__\w+", row["canonicalBody"])[0]
        for row in wrappers if "builtin__" in row["canonicalBody"]
    }
    for row in boundaries:
        assert row["status"] == "ASSUMED", row
        if row["implementation_hash"] in registry:
            assert row["primitive_contract"]["outcomes"], row
        else:
            assert row["primitive"] in {"builtin__libc_task_errno_slot", "builtin__libc_thread_errno_slot"}, row
            slot = row["primitive_contract"]
            task_local = row["primitive"] == "builtin__libc_task_errno_slot"
            assert slot["operation"] == row["primitive"].removeprefix("builtin__"), row
            assert slot["origin"] == ("task" if task_local else "thread"), row
            assert slot["nullable"] == task_local, row
        assert row["target"] == {"arch": "x86_64", "os": "linux"}, row
        assert re.fullmatch(r"sha256:[0-9a-f]{64}", row["primitive_contract_hash"]), row
    trap = next(row for row in boundaries if row["primitive"] == "builtin__trap")
    operations = [
        {"op": "set_version", "version": "test-primitive-boundaries", "expected_version": workspace["version"]},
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
        {"op": "set_version", "version": "test-primitive-boundaries", "expected_version": workspace["version"]},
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


def check_committed_library(client, executable, root):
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
    args = scope(workspace, applied["revision"])
    preview = client.call("verify_workspace", args)
    assert preview["report"]["ok"] and len(preview["run_ids"]) == 2, preview
    workspace_uri = f"llmlang://workspace/{workspace['workspace_id']}"
    for run_id in preview["run_ids"]:
        run = read_object(client, f"{workspace_uri}/object/verification_runs/{run_id}")
        assert run["row"]["status"] == "VERIFIED", run
    committed = client.call("commit_workspace", args)
    final_report = read_object(client, f"{workspace_uri}/verification/{applied['revision']}")
    assert final_report["report"]["report"]["reused_checks"] == 1, final_report
    package = Path(committed["package_path"])
    assert json.loads((package / "manifest.json").read_text())["profile"] == "llmlang.spg.tables.v15"
    assert all("profile" not in row and "typedSignature" not in row for row in json.loads((package / "contracts.json").read_text()))
    runs = json.loads((package / "verification_runs.json").read_text())
    obligations = json.loads((package / "verification_obligations.json").read_text())
    assert len(runs) == 4 and len({run["checkedAt"] for run in runs}) == 2, runs
    assert {run["runId"] for run in runs} == set(preview["run_ids"] + final_report["run_ids"]), runs
    assert {row["kind"] for row in obligations} == {"body_conformance", "public_refinement"}
    assert {run["obligationHash"] for run in runs} == {row["obligationHash"] for row in obligations}
    for run in runs:
        assert set(run) == {"runId", "obligationHash", "status", "toolchainDigest", "checkedAt"}, run
        assert run["status"] == "VERIFIED" and run["checkedAt"].isdecimal(), run
        payload = ["llmlang-verification-run/v2", run["obligationHash"], run["status"],
                   run["toolchainDigest"], run["checkedAt"]]
        assert run["runId"] == hashlib.sha256(json.dumps(payload, separators=(",", ":")).encode()).hexdigest()
    # The reload catalog must be proof-free: importing the package reports
    # "unchecked" and the first verification of the imported workspace reports
    # no reused checks only in a catalog that has not verified these
    # obligations before, so this block shares the reload catalog with the
    # other proof-free import blocks instead of the suite catalog that
    # committed the package.
    with server(executable, root / "reload") as fresh:
        loaded = fresh.call("import_package", {"path": str(package)})
        assert loaded["snapshot_id"] == committed["snapshot_id"]
        assert loaded["verification_status"] == "unchecked"
        for run in runs:
            uri = f"llmlang://snapshot/{loaded['snapshot_id']}/object/verification_runs/{run['runId']}"
            assert read_object(fresh, uri)["row"]["status"] == "VERIFIED"
        imported_workspace = fresh.call("open_workspace", {"snapshot_id": loaded["snapshot_id"]})
        checked = fresh.call("verify_workspace", scope(imported_workspace))["report"]["report"]
        assert checked["status"] == "VERIFIED" and "reused_checks" not in checked, checked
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


def check_total_scalar(client, executable, root):
    workspace = client.call("create_package", {"name": "magnitude", "language_version": "2.5.8.1.1"})
    contract_rules = [{"kind": "ensures",
                       "predicate": "(value < 0 and result == -value) or (value >= 0 and result == value)"}]
    body = """{
        total_scalar({
            if value >= 0 {
                let nonnegative: U64 = value;
                return nonnegative;
            }
            let one_less: U64 = 0 - (value + 1);
            return one_less + 1u64;
        })
    }"""
    declarations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "magnitude_contract", "rules": contract_rules},
        {"op": "put_function", "id": "unsigned_abs", "signature": "(value: I64) -> U64",
         "canonical_body": body, "provided_contract": local("magnitude_contract")},
        {"op": "put_interface", "id": "magnitude_api", "name": "magnitude.unsigned_abs",
         "public_contract": local("magnitude_contract")},
        {"op": "bind", "interface": local("magnitude_api"), "implementation": local("unsigned_abs"),
         "expected_implementation": None},
    ]
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, "total-magnitude", declarations))
    proof = client.call("verify_workspace", scope(edited))["report"]["report"]
    assert proof["status"] == "VERIFIED" and len(proof["checks"]) == 1, proof
    assert all(row["body"] == row["refinement"] == "verified" for row in proof["checks"]), proof
    committed = client.call("commit_workspace", scope(edited))
    # The consumer catalog must be proof-free: importing the just-committed
    # provider reports "unchecked" only where the suite catalog has no
    # verification history for it, so this block shares the reload catalog
    # with the other proof-free import blocks. Its own publication (absolute)
    # shares obligations with no other reload block.
    with server(executable, root / "reload") as fresh:
        loaded = fresh.call("import_package", {"path": committed["package_path"]})
        assert loaded["verification_status"] == "unchecked", loaded
        caller = fresh.call("create_package", {"name": "absolute", "language_version": "2.5.8.1.1"})
        operations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "pin_dependency", "name": "magnitude", "version": loaded["version"],
             "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "abs", "signature": "safe (value: I64) -> U64",
             "canonical_body": "{ magnitude::unsigned_abs(value) }", "provided_contract": local("plain")},
            {"op": "put_interface", "id": "abs_api", "name": "absolute.abs", "public_contract": local("plain")},
            {"op": "bind", "interface": local("abs_api"), "implementation": local("abs"),
             "expected_implementation": None},
        ]
        consumer = fresh.call("apply_change_set", apply_request(
            caller["workspace_id"], 0, "total-caller", operations))
        snapshot = fresh.call("commit_workspace", scope(consumer))
        output = fresh.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64"})
        assert "absolute.abs" in output["exports"], output


def check_checked_arithmetic_option(client):
    signature = "(left: I64, right: I64) -> Option<I64>"
    operators = [("add", "+"), ("sub", "-"), ("mul", "*")]
    edition = "2.5.8.1.1"
    workspace = client.call("create_package", {"name": "arithmetic", "language_version": edition})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name, operator in operators:
        expression = f"left {operator} right"
        contract_id = f"{name}_contract"
        interface = f"{name}_api"
        operations.extend([
            {"op": "put_contract", "id": contract_id, "rules": [
                {"kind": "ensures", "predicate": f"result == {expression}"},
                {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                {"kind": "error_guard", "error_label": "ArithmeticOverflow",
                 "predicate": f"{expression} < -9223372036854775808 or {expression} > 9223372036854775807"},
            ]},
            {"op": "put_function", "id": name, "signature": signature,
             "canonical_body": f"{{ return try_arithmetic({expression}); }}",
             "provided_contract": local(contract_id)},
            {"op": "put_interface", "id": interface, "name": f"arithmetic.checked_{name}",
             "public_contract": local(contract_id)},
            {"op": "bind", "interface": local(interface), "implementation": local(name),
             "expected_implementation": None},
        ])
    applied = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, "arithmetic-options", operations))
    proof = client.call("verify_workspace", scope(applied))["report"]["report"]
    assert proof["status"] == "VERIFIED", proof
    assert len(proof["checks"]) == len(operators), proof
    assert all(row["body"] == row["refinement"] == "verified" for row in proof["checks"]), proof
    provider = client.call("commit_workspace", scope(applied))

    consumer = client.call("create_package", {"name": "arithmetic_client", "language_version": edition})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "arithmetic", "version": provider["version"],
         "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
    ]
    for name, _ in operators:
        interface = f"{name}_api"
        operations.extend([
            {"op": "put_function", "id": name, "signature": signature,
             "canonical_body": f"{{ arithmetic::checked_{name}(left, right) }}",
             "provided_contract": local("plain")},
            {"op": "put_interface", "id": interface, "name": f"arithmetic_client.{name}",
             "public_contract": local("plain")},
            {"op": "bind", "interface": local(interface), "implementation": local(name),
             "expected_implementation": None},
        ])
    imported = client.call("apply_change_set", apply_request(
        consumer["workspace_id"], 0, "import-options", operations))
    artifact = client.call("commit_workspace", scope(imported))
    build = client.call("build_package", {
        "snapshot_id": artifact["snapshot_id"], "target": "linux-x86_64",
    })
    assert set(build["exports"]) == {f"arithmetic_client.{name}" for name, _ in operators}, build

    ids = applied["identities"]
    for name, operator in operators:
        mutant = client.call("open_workspace", {"snapshot_id": provider["snapshot_id"]})
        wrong_operator = "-" if operator == "+" else "+"
        changed = client.call("apply_change_set", apply_request(
            mutant["workspace_id"], 0, f"wrong-{name}", [
                {"op": "set_version", "version": f"wrong-{name}", "expected_version": "1"},
                {"op": "put_function", "id": "wrong", "signature": signature,
                 "canonical_body": f"{{ return try_arithmetic(left {wrong_operator} right); }}",
                 "provided_contract": ids[f"{name}_contract"]},
                {"op": "bind", "interface": ids[f"{name}_api"], "implementation": local("wrong"),
                 "expected_implementation": ids[name]},
            ]))
        rejected = client.call("commit_workspace", scope(changed), succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        verified = rejected["verification"]
        assert verified["report"]["report"]["status"] == "REJECTED", rejected
        assert any(row["evidence"]["status"] == "confirmed-source" for row in verified["failures"]), rejected


def check_integer_narrowing(client, root, state, executable):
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

    # A structurally valid snapshot can be available without a successful commit
    # proof. Return the unproved program; check_unproved_builds seeds it into
    # one synthetic catalog together with the other unproved programs and
    # exercises the compiler boundary there.
    stored = json.loads((state / "state.json").read_bytes())
    return stored["workspaces"][workspace["workspace_id"]]["program"]


def check_float_bitcasts(client):
    edition = "2.5.8.1.1"
    path = DRAFT / "packages/libm"
    client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    provider = client.call("import_package", {"path": str(path)})

    def declare(package, name, signature, body, ensures):
        operations.extend([
            {"op": "put_contract", "id": f"{name}_contract",
             "rules": [{"kind": "ensures", "predicate": ensures}]},
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": local(f"{name}_contract")},
            {"op": "put_interface", "id": f"{name}_api", "name": f"{package}.{name}",
             "public_contract": local(f"{name}_contract")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ])

    pairs = [("e4m3fn", "F8E4M3FN", 8), ("e5m2", "F8E5M2", 8),
             ("f16", "F16", 16), ("f32", "F32", 32), ("f64", "F64", 64)]
    interfaces = {f"libm.{direction}_bits_{name}" for direction in ("from", "to")
                  for name, _, _ in pairs}
    exported = {row["interfaceHash"] for row in json.loads((path / "interfaces.json").read_text())
                if row["name"] in interfaces}
    providers = {row["implHash"] for row in json.loads((path / "bindings.json").read_text())
                 if row["interfaceHash"] in exported}
    assert len(providers) == len(interfaces), providers
    verified = published_verification_obligations(path)
    assert {(implementation, kind) for implementation in providers
            for kind in ("body_conformance", "public_refinement")} <= verified

    consumer = client.call("create_package", {"name": "readwords", "language_version": edition})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "pin_dependency", "name": "libm", "version": provider["version"],
                   "expected_version": None}]
    for name, _, width in pairs:
        declare("readwords", f"roundtrip_{name}", f"(word: U{width}) -> U{width}",
                f"{{ libm::to_bits_{name}(libm::from_bits_{name}(word)) }}",
                "result == word")
    edited = client.call("apply_change_set", apply_request(
        consumer["workspace_id"], 0, "check-roundtrips", operations,
    ))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert report["ok"], report
    roundtrips = {edited["identities"][f"roundtrip_{name}"] for name, _, _ in pairs}
    checks = [row for row in report["report"]["floating_checks"]
              if row["implementation_hash"] in roundtrips and row["kind"] == "body_conformance"]
    assert {row["implementation_hash"] for row in checks} == roundtrips, checks
    assert all(row["status"] == "VERIFIED" for row in checks), checks
    committed = client.call("commit_workspace", scope(edited))

    operations = [{"op": "set_version", "version": "2", "expected_version": "1"}]
    for name, kind, width in pairs:
        word = f"U{width}"
        declare("readwords", f"wrong_decode_{name}", f"(word: {word}) -> {kind}",
                f"{{ bitcast::<{word}, {kind}>(word ^ 1u{width}) }}", "bits(result) == word")
        declare("readwords", f"wrong_encode_{name}", f"(value: {kind}) -> {word}",
                f"{{ bitcast::<{kind}, {word}>(value) ^ 1u{width} }}", "result == bits(value)")
    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, "incorrect-representations", operations,
    ))
    rejected = client.call("commit_workspace", scope(edited), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = {failure["function"]["impl_hash"]: failure
                for failure in rejected["verification"]["failures"]}
    for name, _, _ in pairs:
        for direction in ("decode", "encode"):
            failure = failures[edited["identities"][f"wrong_{direction}_{name}"]]
            assert failure["kind"] == "body-postcondition", failure

    operations = []
    declare("readwords", "mismatched_width", "(word: U64) -> F32",
            "{ bitcast::<U64, F32>(word) }", "bits(result) == 0")
    rejected = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], edited["revision"], "mismatched-representations", operations,
    ), succeeds=False)
    assert rejected["code"] == "ValidationFailed" and "unsupported bitcast pair" in rejected["message"], rejected


def check_floating_contracts(client, state):
    primitive_package = client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    math_package = client.call("import_package", {"path": str(DRAFT / "packages/libm")})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "pin_dependency", "name": "libm", "version": math_package["version"],
                   "expected_version": None},
                  {"op": "pin_dependency", "name": "builtin", "version": primitive_package["version"],
                   "expected_version": None}]

    linux_x86_64 = {"arch": "x86_64", "os": "linux"}

    def declare(name, signature, source, ensures, requires=None, public=None, **target):
        rules = [{"kind": "ensures", "predicate": ensures}]
        if requires is not None:
            rules.append({"kind": "requires", "predicate": requires})
        operations.extend([
            {"op": "put_contract", "id": f"{name}_contract", "rules": rules},
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": source,
             "provided_contract": local(f"{name}_contract"), **target},
            {"op": "put_interface", "id": f"{name}_api", "name": f"floating.{name}",
             "public_contract": public or local(f"{name}_contract")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None, **target},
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
                f"{{ let value: {kind} = libm::from_bits_{suffix}(word); value }}", "bits(result) == word")

    for suffix, kind, operator, bound in [
        ("f16", "F16", "<", 65520), ("e4m3fn", "F8E4M3FN", "<=", 464), ("e5m2", "F8E5M2", "<", 61440),
    ]:
        declare(f"finite_{suffix}", f"(x: F64) -> {kind}", f"{{ libm::from_f64_{suffix}(x) }}",
                "is_finite(result)", f"is_finite(x) and abs(x) {operator} {bound}")
        target = linux_x86_64 if suffix == "f16" else {}
        declare(f"widen_{suffix}", f"(x: {kind}) -> F32", f"{{ libm::to_f32_{suffix}(x) }}",
                "exact(x, result)", "is_finite(x)", **target)

    declare("exact_e4m3fn", "(x: F64) -> F8E4M3FN", "{ libm::from_f64_e4m3fn(x) }",
            "exact(x, result)", "x == 448 or x == -448 or x == 0")
    declare("guarded_e4m3fn", "(x: F64) -> F8E4M3FN",
            """{
                if libm::is_finite_f64(x) && libm::abs_f64(x) <= 464.0 {
                    libm::from_f64_e4m3fn(x)
                } else {
                    libm::from_bits_e4m3fn(0u8)
                }
            }""", "is_finite(result)")
    declare("narrow_f16_f32", "(x: F32) -> F16", "{ libm::from_f32_f16(x) }",
            "rounds_to(x, result)", **linux_x86_64)
    declare("guarded_f16", "(x: F64) -> F16",
            """{
                if !libm::is_finite_f64(x) || libm::abs_f64(x) >= 65520.0 {
                    return libm::from_bits_f16(0u16);
                }
                libm::from_f64_f16(x)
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

    workspace = client.call("create_package", {"name": "floating", "language_version": "2.5.8.1.1"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "float-proof", operations))
    preview = client.call("verify_workspace", scope(edited))["report"]
    assert preview["ok"] and preview["report"]["status"] == "PARTIALLY_VERIFIED", preview
    checks = preview["report"]["floating_checks"]
    authored = set(edited["identities"].values())
    assert len([row for row in checks if row["implementation_hash"] in authored
                and row["kind"] in {"body_conformance", "public_refinement"}]) == 58
    assert all(row["status"] == "VERIFIED" for row in checks)
    widen = next(row for row in checks if row["kind"] == "body_conformance"
                 and row["implementation_hash"] == edited["identities"]["widen_f16"])
    assumptions = {row["primitive_contract_hash"]: row for row in preview["report"]["primitive_boundaries"]
                   if row.get("primitive_contract_hash")}
    provider, = (assumptions[identity] for identity in widen["primitive_assumptions"])
    assert provider["primitive"] == "guarded_floating_provider", provider
    assert provider["primitive_contract"]["outcome"] == {
        "kind": "source_operation", "operation": "to_f32_f16",
    }, provider
    narrowing = next(row for row in checks if row["kind"] == "body_conformance"
                     and row["implementation_hash"] == edited["identities"]["narrow_f16_f32"])
    guarded_narrow, = (assumptions[identity] for identity in narrowing["primitive_assumptions"])
    assert guarded_narrow["primitive"] == "guarded_floating_provider", guarded_narrow
    assert guarded_narrow["primitive_contract"]["outcome"] == {
        "kind": "source_operation", "operation": "from_f32_f16",
    }, guarded_narrow
    assert bindings["libm.from_f64_f16"] in guarded_narrow["primitive_contract"]["callees"], guarded_narrow
    repeated = client.call("verify_workspace", scope(edited))["report"]["report"]
    assert any(row.get("reused") for row in repeated["floating_checks"]), repeated
    assert all(bool(row.get("reused")) == (not row.get("primitive_assumptions"))
               for row in repeated["floating_checks"]), repeated
    assert len(preview["report"]["checks"]) == 1
    committed = client.call("commit_workspace", scope(edited))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    assert len(built["exports"]) == 30

    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    operations = [{"op": "set_version", "version": "2", "expected_version": "1"}]
    declare("lost_value", "(x: F64) -> F8E4M3FN", "{ libm::from_f64_e4m3fn(x) }",
            "exact(x, result)", "x == 464")
    declare("overflow", "(x: F32) -> F16", "{ libm::from_f32_f16(x) }",
            "is_finite(result)", "x == 65520", **linux_x86_64)
    declare("wrong_widen_zero_sign", "(x: F16) -> F32", "{ libm::to_f32_f16(x) }",
            "bits(result) == 0", "bits(x) == 0x8000", **linux_x86_64)
    declare("overflow_e5m2", "(x: F64) -> F8E5M2", "{ libm::from_f64_e5m2(x) }",
            "is_finite(result)", "x == 61440")
    declare("spurious_mask", "(value: F16) -> F16", "{ libm::abs_f16(value) }",
            "bits(result) == bits(value)", "bits(value) == 0x8000")
    overflow_source = """{
    let product = x * x;
    if libm::is_finite_f32(product) {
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
    declare("narrow_provider", "(x: F64) -> F8E4M3FN", "{ libm::from_f64_e4m3fn(x) }",
            "is_finite(result)", "x == 464", public=local("wide_public"))
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "bad-float-proof", operations))
    refused = client.call("commit_workspace", scope(edited), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused
    failures = {failure["function"]["impl_hash"]: failure for failure in refused["verification"]["failures"]}
    for name, result_type, result_bits in [
        ("lost_value", "F8E4M3FN", "0x7e"), ("overflow", "F16", "0x7c00"),
        ("overflow_e5m2", "F8E5M2", "0x7c"),
        ("wrong_widen_zero_sign", "F32", "0x80000000"),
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

    workspace = client.call("create_package", {"name": "floating", "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "3", "expected_version": None}]
    declare("unknown_math", "(x: F32) -> F32", "{ let mut value = x; value = x; value }",
            "is_finite(result)", "x == 4")
    unsupported = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, "unsupported-float-body", operations,
    ))
    report = client.call("verify_workspace", scope(unsupported))["report"]
    assert not report["ok"] and report["report"]["status"] == "UNSUPPORTED", report

    # The F16C guard checks capability only. A finite input can still be
    # subnormal, outside the verified domain of hardware widening.
    operations = []
    declare("unreviewed_register", "(x: F16) -> F32",
            '{ if cpu_supports("f16c") { asm_xmm_f16c("vcvtph2ps", x) } else { 0.0f32 } }',
            "exact(x, result)", "is_finite(x)", **linux_x86_64)
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], unsupported["revision"], "unguarded-f16c-widening", operations,
    ))
    report = client.call("verify_workspace", scope(edited))["report"]
    assert not report["ok"] and report["report"]["status"] == "REJECTED", report
    pin = edited["identities"]["unreviewed_register"]
    bodies = {row["implementation_hash"]: row for row in report["report"]["floating_checks"]
              if row["kind"] == "body_conformance"}
    assert bodies[unsupported["identities"]["unknown_math"]]["status"] == "UNSUPPORTED", bodies
    failed = bodies[pin]
    assert failed["status"] == "REJECTED" and failed["failed"] == "word-definedness", failed
    assert failed["contract_hash"] == edited["identities"]["unreviewed_register_contract"], failed
    x = failed["counterexample"]["x"]
    assert x["type"] == "F16" and 0 < (int(x["bits"], 16) & 0x7fff) < 0x0400, x
    boundaries = [row for row in report["report"]["primitive_boundaries"] if row["implementation_hash"] == pin]
    assert sorted(row["primitive"] for row in boundaries) == ["cpu_supports", "register_asm"], boundaries
    assert all(row["status"] == "ASSUMED" and row["target"] == linux_x86_64 for row in boundaries)
    assert sorted(failed["primitive_assumptions"]) == sorted(row["primitive_contract_hash"] for row in boundaries)
    refused = client.call("commit_workspace", scope(edited), succeeds=False)
    assert refused["code"] == "VerificationFailed", refused


def check_f80(client, root):
    version = "2.5.8.1.1"
    workspace = client.call("create_package", {"name": "extended", "language_version": version})
    workspace_id = workspace["workspace_id"]
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name in ("builtin", "libm"):
        dependency = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
        operations.append({"op": "pin_dependency", "name": name,
                           "version": dependency["version"], "expected_version": None})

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
    declare("sign", "() -> F80", "{ libm::copysignl(2.0f80, -0.0f80) }", "result == -2.0")
    edited = client.call("apply_change_set", apply_request(workspace_id, 0, "f80", operations))
    committed = client.call("commit_workspace", scope(edited))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    harness = root / "f80.rs"
    imports = [f'use llmlang_native::{symbol} as {name.split(".")[1]};'
               for name, symbol in built["exports"].items() if name != "extended.sign"]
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


def check_f80_integer(client, state):
    workspace = client.call("create_package", {"name": "integral", "language_version": "2.5.8.1.1"})
    workspace_id = workspace["workspace_id"]
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name in ("builtin", "libm"):
        dependency = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
        operations.append({"op": "pin_dependency", "name": name,
                           "version": dependency["version"], "expected_version": None})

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

    declare("to_i32", "(value: F80) -> I32", "libm::to_i32_f80(libm::trunc_f80(value))",
            requires="value >= -2147483648.0 and value < 2147483648.0")
    declare("negative", "() -> I32", "libm::to_i32_f80(libm::truncl(-1.75f80))", ensures="result == -1")
    declare("low_edge", "() -> I8", "libm::to_i8_f80(libm::trunc_f80(-128.75f80))", ensures="result == -128")
    declare("negative_unsigned", "() -> U32", "libm::to_u32_f80(libm::trunc_f80(-0.75f80))",
            ensures="result == 0")
    declare("max_unsigned", "() -> U64",
            "libm::to_u64_f80(libm::trunc_f80(libm::from_u64_f80(18446744073709551615u64)))",
            ensures="result == 18446744073709551615")
    declare("min_signed", "() -> I64",
            "libm::to_i64_f80(libm::trunc_f80(libm::from_i64_f80(-9223372036854775808i64)))",
            ensures="result == -9223372036854775808")
    declare("runtime", "(value: F80) -> Option<I32>", "libm::try_to_i32_f80(libm::trunc_f80(value))")
    declare("one", "() -> F80", "1.75f80")
    declare("overflow", "() -> F80", "2147483648.0f80")
    declare("nan", "() -> F80", "0.0f80 / 0.0f80")
    declare("infinite", "() -> F80", "1.0f80 / 0.0f80")
    applied = client.call("apply_change_set", apply_request(workspace_id, 0, "integral", operations))
    committed = client.call("commit_workspace", scope(applied))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    harness = state / "f80-integer.rs"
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
    program = state / "f80-integer"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                    f"llmlang_native={built['artifact']}", "-o", program, harness], check=True, timeout=30)
    subprocess.run([program], check=True, timeout=10)

    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    workspace_id = workspace["workspace_id"]
    for name, expression in [
        ("missing_trunc", "libm::to_i32_f80(value)"),
        ("uses_floor", "libm::to_i32_f80(libm::floor_f80(value))"),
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
    declare("out_of_range", "() -> I8", "libm::to_i8_f80(libm::trunc_f80(128.0f80))")
    applied = client.call("apply_change_set", apply_request(workspace_id, 0, "out-of-range", operations))
    rejected = client.call("commit_workspace", scope(applied), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failure, = rejected["verification"]["failures"]
    assert failure["kind"] == "callee-precondition", failure
    assert failure["evidence"]["predicate"] == "fits_i8(value)", failure

    # Return the unproved program; check_unproved_builds seeds it into one
    # synthetic catalog with the other unproved programs.
    stored = json.loads((state / "state.json").read_bytes())
    return stored["workspaces"][workspace_id]["program"]


def check_unproved_builds(executable, root, state, programs, proof_cache=None):
    """Build structurally valid but unproved snapshots in one seeded catalog.

    The json suite catalog holds committed proofs, so the unproved programs
    are seeded into a synthetic state directory: the json suite catalog's
    snapshots (dependency packages included) plus the unproved programs,
    without any workspaces. The catalog must be a json store: the suite hands
    the seeded state.json to the server on disk. One daemon serves every
    seeded snapshot: each build must refuse the snapshot for its failed
    verification and must not leave artifacts behind.
    """
    stored = json.loads((state / "state.json").read_bytes())
    stored["workspaces"] = {}
    identities = []
    for program in programs:
        identity = hashlib.sha256(json.dumps(
            ["llmlang-server-snapshot/v1", program], ensure_ascii=False, separators=(",", ":"),
        ).encode()).hexdigest()
        stored["snapshots"][identity] = program
        identities.append(identity)
    unchecked = root / "unchecked-builds"
    unchecked.mkdir(mode=0o700)
    (unchecked / "state.json").write_text(json.dumps(stored))
    if proof_cache is not None and proof_cache.is_dir():
        copytree(proof_cache, unchecked / "proof-cache")
    with server(executable, unchecked, state_store="json", timeout=360) as fresh:
        for identity in identities:
            error = fresh.call("build_package", {
                "snapshot_id": identity, "target": "linux-x86_64",
            }, succeeds=False)
            assert error["code"] == "VerificationFailed", error
            assert error["verification"]["report"]["report"]["status"] == "REJECTED", error
    assert not list((unchecked / "artifacts").iterdir())


def check_floating_calls(client):
    primitives = client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    dependency = client.call("import_package", {"path": str(DRAFT / "packages/libm")})
    workspace = client.call("create_package", {"name": "floatcalls", "language_version": "2.5.8.1.1"})
    workspace_id = workspace["workspace_id"]
    first = client.call("apply_change_set", apply_request(workspace_id, 0, "sqrt-provider", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "libm", "version": dependency["version"],
         "expected_version": None},
        {"op": "pin_dependency", "name": "builtin", "version": primitives["version"],
         "expected_version": None},
        {"op": "put_contract", "id": "root_contract", "rules": [
            {"kind": "requires", "predicate": "input == 4"},
            {"kind": "ensures", "predicate": "exact(result, sqrt(input)) and result == 2"},
        ]},
        {"op": "put_function", "id": "root", "signature": "(input: F32) -> F32",
         "canonical_body": "{ libm::sqrt_f32(input) }", "provided_contract": local("root_contract")},
    ]))
    callee, required = (first["identities"][name] for name in ("root", "root_contract"))
    for key, source, message in [
        ("method-bypass", "{ input.sqrt() }", "requires a known record receiver type"),
        ("raw-method-bypass", "{ input.r#sqrt() }", "requires a known record receiver type"),
        ("function-value-bypass", "{ let operation = f32::sqrt; input }", "qualified value path"),
        ("undeclared-method", "{ input.recip() }", "requires a known record receiver type"),
        ("wrong-method-arity", "{ input.to_bits(0) }", "requires a known record receiver type"),
        ("old-constructor", "{ F32::from_bits(0u32) }", "has no interface"),
        ("wrong-builtin-arity", "{ libm::to_bits_f32(input, 0) }", "wrong native argument count"),
        ("wrong-library-arity", "{ libm::abs_f32(input, 0) }", "wrong native argument count"),
        ("host-function", "{ std::convert::identity(input) }", "has no interface"),
        ("host-macro", "{ vec![input][0] }", "macros are unsupported"),
        ("host-type", "{ let other: std::primitive::f32 = input; other }", "type is outside"),
        ("host-record", "{ let range = std::ops::Range { start: 0, end: 1 }; input }",
         "record is outside"),
        ("host-function-value", "{ (|value| value)(input) }", "require a direct source name"),
        ("primitive-bypass", "{ builtin__sqrt_f32(input) }", "builtin__sqrt_f32"),
        ("retired-f32-interface", "{ builtin::sqrt_f32(input) }", "has no interface"),
    ]:
        denied = client.call("apply_change_set", apply_request(workspace_id, 1, key, [
            {"op": "put_function", "id": "bypass", "signature": "(input: F32) -> F32",
             "canonical_body": source, "provided_contract": required},
        ]), succeeds=False)
        assert message in denied["message"], denied

    def export(name, signature, body, rules, **target):
        return [
            {"op": "put_contract", "id": f"{name}_contract", "rules": rules},
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": local(f"{name}_contract"), **target},
            {"op": "put_interface", "id": f"{name}_api", "name": f"floatcalls.{name}",
             "public_contract": local(f"{name}_contract")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None, **target},
        ]

    guarded = f'{{ if x == 4.0 {{ call("{callee}", "{required}", x) }} else {{ 2.0f32 }} }}'
    half_rules = [
        {"kind": "requires", "predicate": "bits(x) == 0x4000"},
        {"kind": "ensures", "predicate": "bits(result) == 0x3da8"},
    ]
    applied = client.call("apply_change_set", apply_request(workspace_id, 1, "verified-calls", [
        *export("guarded", "(x: F32) -> F32", guarded,
                [{"kind": "ensures", "predicate": "result == 2"}]),
        *export("library_root", "(x: F32) -> F32", "{ libm::sqrt_f32(x) }", [
            {"kind": "requires", "predicate": "x == 16"},
            {"kind": "ensures", "predicate": "result == 4"},
        ]),
        *export("half_root", "(x: F16) -> F16", "{ libm::sqrt_f16(x) }", half_rules,
                arch="x86_64", os="linux"),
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
    assert all(not row["primitive"].startswith("builtin__sqrt_")
               for row in assumptions.values()), assumptions
    checks = report["floating_checks"]
    proof = next(row for row in checks if row["kind"] == "body_conformance"
                 and row["implementation_hash"] == applied["identities"]["half_root"])
    assumption, = proof["primitive_assumptions"]
    guarded = assumptions[assumption]
    assert guarded["primitive"] == "guarded_floating_provider" and guarded["status"] == "ASSUMED", proof
    assert guarded["primitive_contract"]["outcome"] == {
        "kind": "floating_square_root", "parameter": "value",
    }, guarded
    libm = DRAFT / "packages/libm"
    interface, = [row["interfaceHash"] for row in json.loads((libm / "interfaces.json").read_text())
                  if row["name"] == "libm.sqrt_f16"]
    portable, = [row["implHash"] for row in json.loads((libm / "bindings.json").read_text())
                 if row["interfaceHash"] == interface and row["arch"] == "" and row["os"] == ""]
    assert portable in guarded["primitive_contract"]["callees"], guarded
    for function in ("library_root", "fp8_root", "e5m2_root"):
        proof = next(row for row in checks if row["kind"] == "body_conformance"
                     and row["implementation_hash"] == applied["identities"][function])
        assert proof["status"] == "VERIFIED" and not proof.get("primitive_assumptions"), proof
    proof = next(row for row in checks if row["kind"] == "body_conformance"
                 and row["implementation_hash"] == callee)
    assert proof["status"] == "VERIFIED" and not proof.get("primitive_assumptions"), proof
    assert any(row["kind"] == "callee_precondition" and row["callee_impl_hash"] == callee
               and row["status"] == "VERIFIED" for row in checks), checks
    committed = client.call("commit_workspace", scope(applied))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    assert len(built["exports"]) == 5, built

    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    # The published sqrt_f16 interface has an empty contract. This
    # stronger result therefore needs the scoped guarded-provider model.
    unscoped = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "unscoped-half-root", [
        {"op": "set_version", "version": "unscoped-half-root", "expected_version": "1"},
        *export("portable_half_root", "(x: F16) -> F16", "{ libm::sqrt_f16(x) }", half_rules),
    ]))
    preview = client.call("verify_workspace", scope(unscoped))
    assert not preview["report"]["ok"], preview
    refusal = client.call("commit_workspace", scope(unscoped), succeeds=False)
    for failures in (preview["failures"], refusal["verification"]["failures"]):
        assert any(row["kind"] == "unsupported-platform-premise"
                   and row["function"]["impl_hash"] == unscoped["identities"]["portable_half_root"]
                   for row in failures), failures

    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    bad_source = f'{{\n    call("{callee}", "{required}", x)\n}}'
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "invalid-call", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        *export("unguarded", "(x: F32) -> F32", bad_source, []),
        *export("negative_root", "(x: F32) -> F32", "{ libm::sqrt_f32(x) }", [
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
    assert failure["kind"] == "body-postcondition", failure
    assert failure["evidence"]["counterexample"]["result"] == {
        "type": "F32", "bits": "0xffc00000",
    }, failure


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


def check_persisted_verification(executable, state, tools):
    with server(executable, state, state_store="json") as client:
        workspace = create(client, "persisted")
        applied = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], "incorrect", first_operations(result=41),
        ))
        preview = client.call("verify_workspace", scope(applied))["report"]["report"]
        assert preview["status"] == "REJECTED", preview

    # The restart is the point of this block: the verification history must
    # survive a daemon restart on the json store. Stop the suite-owned daemon
    # first so the restarted process serves the directory alone; the restarted
    # daemon terminates itself when the block ends and is not suite-managed.
    stop_suite_daemon(state)

    args = ["--state-store", "json", "--state-dir", state]
    with daemon(executable, *args) as (url, token):
        with connect_http(url, token=token) as connected:
            client = TestSession(connected)
            reopened = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
            assert reopened["revision"] == applied["revision"]
            report = client.call("verify_workspace", scope(reopened))["report"]["report"]
            assert report["status"] == "REJECTED" and report["reused_obligations"] > 0, report

        command = [sys.executable, "-B", CLIENT, "--url", url]
        env = {**os.environ, "LLMLANG_MCP_TOKEN": token}
        listed = subprocess.check_output([*command, "tools/list"], env=env, timeout=10)
        assert json.loads(listed)["tools"] == list(tools.values())
        saved = subprocess.check_output(
            [*command, "resources/read", "-"], input=json.dumps({"uri": workspace["resource_uri"]}),
            env=env, text=True, timeout=10,
        )
        assert json.loads(json.loads(saved)["contents"][0]["text"])["revision"] == applied["revision"]


def check_spg_inspection(client, workspace, applied):
    workspace_id = workspace["workspace_id"]
    selector = {"workspace_id": workspace_id}
    identities = applied["identities"]
    raw = client.call("inspect_spg", selector)
    assert raw == client.call("inspect_spg", {**selector, "mode": "raw"}), raw
    assert raw["name"] == "demo" and raw["version"] == "1.0.0", raw
    assert raw["revision"] == applied["revision"], raw
    tables = raw["tables"]
    main_id = identities["main"]
    main = tables["functions"][main_id]
    assert main["implHash"] == main_id and main["providedContractHash"] == identities["contract"], main
    assert "functionSignatureHash" in main and "function_signature" not in main, main
    graph = raw["call_graph"]
    assert {node["id"] for node in graph["nodes"]} >= {main_id, identities["add"]}, graph
    assert any(edge["caller"] == main_id and edge["callee"] == identities["add"]
               and edge["required_contract_hash"] == identities["contract"]
               for edge in graph["edges"]), graph

    inline = client.call("inspect_spg", {
        **selector, "table": "functions", "key": main_id, "mode": "inline",
    })
    assert set(inline["tables"]) == {"functions"}, inline
    assert set(inline["tables"]["functions"]) == {main_id}, inline
    assert inline["call_graph"] == graph, inline
    row = inline["tables"]["functions"][main_id]
    assert row["impl_hash"] == main_id and row["provided_contract_hash"] == identities["contract"], row
    assert row["function_signature"]["text"] == SIGNATURE, row
    assert row["provided_contract"]["rules"], row
    assert any(record["obligation"]["kind"] == "call_compatibility"
               for record in row["verifications"]), row

    for fields, code in [
        ({"mode": "unknown"}, "InvalidArguments"),
        ({"snapshot_id": workspace["base_snapshot"], **selector}, "InvalidArguments"),
        ({**selector, "key": main_id}, "InvalidArguments"),
        ({**selector, "table": "functions", "key": "unknown"}, "MissingReference"),
    ]:
        rejected = client.call("inspect_spg", fields, succeeds=False)
        assert rejected["code"] == code, rejected
    assert client.call("inspect_workspace", selector)["revision"] == applied["revision"]


def check_published_spg_inspection(client):
    packages = DRAFT / "packages"
    builtin = client.call("import_package", {"path": str(packages / "builtin")})
    libm_path = packages / "libm"
    libm = client.call("import_package", {"path": str(libm_path)})
    catalog = client.call("inspect_spg", {})["packages"]
    for name, imported in [("builtin", builtin), ("libm", libm)]:
        assert {"name": name, "version": imported["version"],
                "snapshot_id": imported["snapshot_id"]} in catalog, catalog

    selector = {"snapshot_id": libm["snapshot_id"], "table": "functions"}
    raw = client.call("inspect_spg", selector)
    proto_functions = json.loads((libm_path / "functions.json").read_text())
    assert raw["tables"]["functions"] == {row["implHash"]: row for row in proto_functions}
    records = published_verification_runs(libm_path)
    call = next(obligation for _, obligation in records
                if obligation["kind"] == "call_compatibility")
    function_id = call["callerImplHash"]
    graph = raw["call_graph"]
    assert {"caller": function_id, "callee": call["calleeImplHash"],
            "required_contract_hash": call["callerRequiredContractHash"]} in graph["edges"]
    inline = client.call("inspect_spg", {**selector, "mode": "inline", "key": function_id})
    row = inline["tables"]["functions"][function_id]
    evidence = {run["run_id"] for item in row["verifications"] for run in item["runs"]}
    assert evidence == {run["runId"] for run, obligation in records
                        if obligation.get("callerImplHash") == function_id}, row


def exercise_authoring(executable, root):
    from verification_reuse_target import check_scalar_verification_reuse, check_public_contract_rebind
    run_timing.scenario(check_scalar_verification_reuse, executable, root)
    run_timing.scenario(check_public_contract_rebind, executable, root / "public-proof-rebind")
    with server(executable, root / "spg-inspection") as client:
        run_timing.scenario(check_published_spg_inspection, client)
    state = root
    with server(executable, state) as client:
        run_timing.scenario(check_documentation, client)
        run_timing.scenario(check_program_contracts, client, state)
        run_timing.scenario(check_stdlib_read_prefix, client)
        run_timing.scenario(check_transitive_cleanup_obligation, client)
        run_timing.scenario(check_contract_reuse, client)
        run_timing.scenario(check_source_arithmetic, client)
        templates = client.request("resources/templates/list")["resourceTemplates"]
        workspace_template = next(template["uriTemplate"] for template in templates
                                  if template["name"] == "workspace")
        tools = {tool["name"]: tool for tool in client.request("tools/list")["tools"]}
        names = {
            "create_package", "open_workspace", "inspect_workspace", "inspect_spg", "apply_change_set",
            "verify_workspace", "commit_workspace", "build_package", "import_package",
        }
        assert names <= tools.keys(), tools
        for tool in tools.values():
            assert tool["inputSchema"]["type"] == "object", tool
            assert tool["outputSchema"]["type"] == "object", tool
        run_timing.scenario(check_scalar_builtin_access, client)
        run_timing.scenario(check_retired_io_primitives, client)
        from f80_narrowing_target import check_retired_f80_narrowing
        run_timing.scenario(check_retired_f80_narrowing, client)
        published_before_edits = set((state / "packages").iterdir())
        workspace = create(client, "demo")
        args = apply_request(workspace["workspace_id"], workspace["revision"], "first", first_operations())
        applied = client.call("apply_change_set", args)
        assert applied["revision"] == workspace["revision"] + 1, applied
        run_timing.scenario(check_rejected_edits, client, workspace, applied, args)
        identities = applied["identities"]
        run_timing.scenario(check_spg_inspection, client, workspace, applied)
        workspace_uri = workspace_template.format(workspace_id=workspace["workspace_id"])
        main = read_object(client, f"{workspace_uri}/object/functions/{identities['main']}")
        helper = read_object(client, f"{workspace_uri}/object/functions/{identities['add']}")
        assert any(link["uri"].endswith(f"/functions/{identities['add']}") for link in main["outgoing"]), main
        assert any(link["uri"].endswith(f"/functions/{identities['main']}") for link in helper["incoming"]), helper
        content_hashes = {"add": helper["content_hash"], "main": main["content_hash"]}

        assert client.call("apply_change_set", args) == applied
        verified = client.call("verify_workspace", scope(workspace, applied["revision"]))
        assert verified["report"]["ok"], verified
        assert len(verified["run_ids"]) == 4, verified
        stale = client.call("commit_workspace", scope(workspace), succeeds=False)
        assert stale["code"] == "StaleRevision" and "verification" not in stale, stale

        bad = create(client, "incorrect")
        bad_version = client.call("apply_change_set", apply_request(
            bad["workspace_id"], bad["revision"], "bad", first_operations(result=41),
        ))
        rejected = client.call("verify_workspace", scope(bad, bad_version["revision"]))
        assert not rejected["report"]["ok"], rejected
        bad_runs = [
            read_object(client, f"llmlang://workspace/{bad['workspace_id']}/object/verification_runs/{key}")["row"]
            for key in rejected["run_ids"]
        ]
        assert any(row["status"] == "REJECTED" for row in bad_runs), bad_runs
        repeated = client.call("verify_workspace", scope(bad, bad_version["revision"]))["report"]["report"]
        assert repeated["status"] == "REJECTED" and repeated["reused_obligations"] > 0, repeated
        assert any(row["body"] == "error" and row["body_procedure"] not in row.get(
            "reused_procedures", ()
        ) for row in repeated["checks"]), repeated
        bad_version = client.call("apply_change_set", apply_request(
            bad["workspace_id"], bad_version["revision"], "independent-proof", [
                contract("independent_contract", 77),
                implementation("independent", constant(77), local("independent_contract")),
            ],
        ))
        after_independent_edit = client.call(
            "verify_workspace", scope(bad_version)
        )["report"]["report"]
        assert after_independent_edit["status"] == "REJECTED", after_independent_edit
        assert after_independent_edit["reused_obligations"] == repeated["reused_obligations"]
        assert len(after_independent_edit["checks"]) == len(repeated["checks"]) + 1

        second = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], applied["revision"], "second", second_operations(identities, content_hashes),
        ))
        assert second["identities"]["add_v2"] != identities["add"], second
        for key in verified["run_ids"]:
            try:
                read_object(client, f"{workspace_uri}/object/verification_runs/{key}")
            except RpcError as error:
                assert error.error["data"]["code"] == "MissingReference", error.error
            else:
                raise AssertionError(f"Invalidated verification run remains visible: {key}")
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
        assert set((state / "packages").iterdir()) == published_before_edits
        assert not (state / "pending-package").exists()
        remaining = read_object(client, f"{workspace_uri}/object/functions/{second['identities']['main_v2']}")
        assert remaining["content_hash"] == new_main["content_hash"]
        run_timing.scenario(check_committed_library, client, executable, root)

    run_timing.scenario(check_persisted_verification, executable, root / "persisted", tools)

    with server(executable, state) as client:
        run_timing.scenario(check_scalar_source, client)
        run_timing.scenario(check_portable_integer_interface_contracts, executable, root / "integer-interfaces")
        run_timing.scenario(check_total_scalar, client, executable, root)
        run_timing.scenario(check_checked_arithmetic_option, client)
        from generic_checked_arithmetic import check_generic_checked_arithmetic
        run_timing.scenario(check_generic_checked_arithmetic, client)
    with server(executable, state) as client:
        run_timing.scenario(check_parameterized_constructors, client)

    from libc_errno_origins_target import check_libc_errno_origins
    with server(executable, state) as client:
        run_timing.scenario(check_libc_errno_origins, client, root)


def exercise_numeric(executable, root):
    json_suite = root / "json-suite"
    # The narrowing and f80-integer blocks read the catalog's state.json from
    # disk to recover their unproved programs, so they share the json store
    # catalog. Every other shared suite catalog keeps the default memory
    # store: a shared catalog is valid while its blocks run through one
    # long-lived daemon, and the memory store covers that.
    with server(executable, json_suite, state_store="json") as client:
        narrowing_seed = run_timing.scenario(
            check_integer_narrowing, client, root, json_suite, executable)

    from solver_recovery_target import check_floating_solver_recovery
    run_timing.scenario(check_floating_solver_recovery, executable, root)

    from e4m3fn_narrowing_target import check_e4m3fn_narrowing
    from f80_copysign_target import check_f80_copysign
    from f80_narrowing_target import check_f80_narrowing, check_published_f80_narrowing
    from f80_widenings_target import check_f80_widenings
    from e5m2_narrowing_target import check_e5m2_narrowing
    from e5m2_sqrt_target import check_e4m3fn_sqrt, check_e5m2_sqrt
    from f16_narrowing_target import check_f16_narrowing
    from f16_sqrt_target import check_f16_sqrt
    from f32_sqrt_core_target import check_f32_sqrt_core
    from f32_sqrt_target import check_f32_sqrt, check_published_f32_sqrt
    from f64_sqrt_cuts_target import check_f64_sqrt_cuts
    from f16_widening_target import check_f16_widening
    from f80_integer_option_target import check_f80_integer_option
    from f80_integral_admission_target import check_f80_integral_admission
    from fp8_widening_target import check_fp8_widening
    floating_state = root / "floating-state"
    with server(executable, floating_state, timeout=360) as client:
        run_timing.scenario(check_fp8_widening, client, root)
        run_timing.scenario(check_f16_widening, client, root)
        run_timing.scenario(check_f80_integer_option, client)
        from f80_integer_narrowing_target import check_f80_integer_narrowing, check_f80_integer_narrowing_provider
        run_timing.scenario(check_f80_integer_narrowing, client)
        run_timing.scenario(check_f80_integer_narrowing_provider, client)
        run_timing.scenario(check_f80_integral_admission, client)
        run_timing.scenario(check_f16_narrowing, client)
        run_timing.scenario(check_e5m2_sqrt, client)
        run_timing.scenario(check_e4m3fn_sqrt, client)
        run_timing.scenario(check_f16_sqrt, client)
        run_timing.scenario(check_f32_sqrt_core, client)
        run_timing.scenario(check_f32_sqrt, client)
        run_timing.scenario(check_published_f32_sqrt)
        run_timing.scenario(check_f64_sqrt_cuts, client)
        run_timing.scenario(check_e5m2_narrowing, client)
        run_timing.scenario(check_e4m3fn_narrowing, client)
        run_timing.scenario(check_f80_copysign, client)
        run_timing.scenario(check_f80_widenings, client)
        run_timing.scenario(check_f80_narrowing, client)
        run_timing.scenario(check_published_f80_narrowing, client)

        from wide_sqrt_target import check_wide_sqrt
        run_timing.scenario(check_wide_sqrt, client)
        run_timing.scenario(check_floating_calls, client)
        run_timing.scenario(check_float_bitcasts, client)
        run_timing.scenario(check_floating_contracts, client, floating_state)
        from floating_call_summaries_target import check_floating_call_summaries
        run_timing.scenario(check_floating_call_summaries, client)
        run_timing.scenario(check_f80, client, root)
        from f80_words_target import check_f80_words
        run_timing.scenario(check_f80_words, client)
        from f80_integer_widening_target import check_f80_integer_provider, check_f80_integer_widening
        run_timing.scenario(check_f80_integer_widening, client)
        run_timing.scenario(check_f80_integer_provider, client)
        from f80_integral_target import check_f80_integral, check_published_f80_integral_aliases
        run_timing.scenario(check_f80_integral, client)
        run_timing.scenario(check_published_f80_integral_aliases)
        integer_state = root / "f80-integer-state"
        integer_state.mkdir(mode=0o700)
        # Preserve state isolation for the JSON tamper test and reuse exact dependency receipts.
        proof_cache = floating_state / "proof-cache"
        if proof_cache.is_dir():
            copytree(proof_cache, integer_state / "proof-cache")
        with server(executable, integer_state, state_store="json", timeout=360) as integer_client:
            f80_seed = run_timing.scenario(check_f80_integer, integer_client, integer_state)
        run_timing.scenario(check_function_targets, client)
        run_timing.scenario(check_callable_effects, client, executable, root)
        run_timing.scenario(check_structure_declarations, client, executable, root)
        run_timing.scenario(check_state_contracts, client, executable, root)
        run_timing.scenario(check_unknown_state_compatibility, executable, root)
        from state_composition_target import check_state_composition
        run_timing.scenario(check_state_composition, client)
        from state_mutation_target import check_state_mutations
        run_timing.scenario(check_state_mutations, executable, root)
        run_timing.scenario(check_native_records, client, executable, root)
        run_timing.scenario(check_c_exports, client, executable, root)
        run_timing.scenario(check_c_aggregate_exports, client, executable, root)
        from errno_provenance_target import check_errno_provenance
        run_timing.scenario(check_errno_provenance, client, root)

    run_timing.scenario(check_unproved_builds, executable, root, integer_state,
                        (narrowing_seed, f80_seed), proof_cache)


def exercise_abi(executable, root):
    from state_composition_target import (
        check_composed_constructor,
        check_disjoint_parent_writes,
        check_composed_parent_observer,
        check_parent_path_proof_reuse,
    )
    run_timing.scenario(check_composed_constructor, executable, root)
    run_timing.scenario(check_disjoint_parent_writes, executable, root)
    run_timing.scenario(check_parent_path_proof_reuse, executable, root)
    run_timing.scenario(check_composed_parent_observer, executable, root)

    from state_observation_target import check_staged_projected_observation, check_state_observation
    run_timing.scenario(check_state_observation, executable, root)
    run_timing.scenario(check_staged_projected_observation, executable, root)

    from state_exclusive_call_target import check_projected_exclusive_call, check_state_exclusive_call
    run_timing.scenario(check_state_exclusive_call, executable, root)
    run_timing.scenario(check_projected_exclusive_call, executable, root)

    from c_import_target import check_c_imports
    run_timing.scenario(check_c_imports, executable, root)

    from c_pointer_target import check_c_pointers
    run_timing.scenario(check_c_pointers, executable, root)

    from borrowed_c_str_target import check_borrowed_c_str
    run_timing.scenario(check_borrowed_c_str, executable, root)

    from owned_c_string_target import check_owned_c_string
    run_timing.scenario(check_owned_c_string, executable, root)

    from c_callback_target import check_c_callbacks
    run_timing.scenario(check_c_callbacks, executable, root)

    from region_admission_target import check_region_admission
    run_timing.scenario(check_region_admission, executable, root)

    from region_package_read_target import check_region_factory, check_region_package_reads
    run_timing.scenario(check_region_package_reads, executable, root)
    run_timing.scenario(check_region_factory, executable, root)

    from region_static_proof_target import (
        check_region_checked_transfer, check_region_static_proof, check_region_symbolic_proof,
    )
    run_timing.scenario(check_region_static_proof, executable, root)
    run_timing.scenario(check_region_symbolic_proof, executable, root)
    run_timing.scenario(check_region_checked_transfer, executable, root)

    from associated_operations_target import check_associated_operations
    run_timing.scenario(check_associated_operations, executable, root)
    from parameter_discovery import check_parameter_discovery
    run_timing.scenario(check_parameter_discovery, executable, root)
    from dependent_record_target import check_dependent_records
    run_timing.scenario(check_dependent_records, executable, root)
    from record_layout_size_target import check_record_layout_size
    run_timing.scenario(check_record_layout_size, executable, root)
    from sockaddr_target import check_sockaddr_package
    run_timing.scenario(check_sockaddr_package, executable, root)

    from structure_cleanup_target import check_parent_cleanup, check_structure_cleanup
    run_timing.scenario(check_structure_cleanup, executable, root)
    run_timing.scenario(check_parent_cleanup, executable, root)
    from classes_managed_package_target import check_classes_managed_package
    run_timing.scenario(check_classes_managed_package, executable, root)

    from constants_target import check_constants
    for edition in ("1.5.7.0.0", "2.5.8.1.1"):
        run_timing.scenario(check_constants, executable, root, edition)


def exercise_io(executable, root):
    from libc_io_target import check_libc_io
    run_timing.scenario(check_libc_io, executable, root)

    from shared_errno_target import check_shared_errno
    run_timing.scenario(check_shared_errno, executable, root)


def exercise_scheduling(executable, root):
    from blocking_offload_target import check_blocking_offload, check_coroutine_cleanup_blocking, check_coroutine_host_blocking
    builtin = run_timing.scenario(check_coroutine_host_blocking, executable, root)
    run_timing.scenario(check_coroutine_cleanup_blocking, executable, root, builtin)
    run_timing.scenario(check_blocking_offload, executable, root)

    from stackless_handoff_target import check_stackless_handoff
    run_timing.scenario(check_stackless_handoff, executable, root)

    from local_tasks_target import check_local_tasks
    run_timing.scenario(check_local_tasks, executable, root)

    from local_semaphore_target import check_local_semaphore
    run_timing.scenario(check_local_semaphore, executable, root)

    from serialized_executor_target import check_serialized_executor
    run_timing.scenario(check_serialized_executor, executable, root)

    from pinned_fiber_target import check_pinned_fiber
    run_timing.scenario(check_pinned_fiber, executable, root)

    from pinned_heavy_loop_target import check_pinned_heavy_loop
    run_timing.scenario(check_pinned_heavy_loop, executable, root)


# Keep shared catalogs and seeded proof/rejection checks in the same shard.
SUITE_GROUPS = {
    "authoring": exercise_authoring,
    "numeric": exercise_numeric,
    "abi": exercise_abi,
    "io": exercise_io,
    "scheduling": exercise_scheduling,
}


def exercise(executable, root):
    for group in SUITE_GROUPS.values():
        group(executable, root)


def check_callable_effects(client, executable, root):
    workspace = client.call("create_package", {
        "name": "effects", "language_version": "2.5.8.1.1",
    })
    workspace_id = workspace["workspace_id"]

    def function(name, signature, body="{ return input; }", contract=local("plain")):
        return {"op": "put_function", "id": name, "signature": signature,
                "canonical_body": body, "provided_contract": contract}

    def bind(name, provider):
        return [
            {"op": "put_interface", "id": f"{name}_api", "name": name,
             "public_contract": local("plain")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(provider),
             "expected_implementation": None},
        ]

    plain = {"op": "put_contract", "id": "plain", "rules": []}
    ordinary = "(input: I64) -> I64"
    asynchronous = f"async {ordinary}"
    suspending = f"{ordinary} effects(suspends)"
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None}, plain,
        function("ordinary", ordinary),
        function("async_leaf", asynchronous),
        function("async_zero", "async () -> I64", "{ 43i64 }"),
        function("stackful", suspending),
        *bind("leaf", "async_leaf"),
        function("await_leaf", asynchronous, "{ effects::leaf(input).await }"),
        *bind("work", "await_leaf"),
    ]
    first = client.call("apply_change_set", apply_request(workspace_id, 0, "effects", operations))
    ids = first["identities"]
    assert len({ids["ordinary"], ids["async_leaf"], ids["stackful"]}) == 3, ids
    revision = first["revision"]
    prefix = f"call(\"{ids['stackful']}\", \"{ids['plain']}\", input)"
    missing_pin = "0" * 64
    for label, rejected_ops, message in [
        ("inactive-scheduling-rule", [{"op": "put_contract", "id": "blocked", "rules": [
            {"kind": "scheduling_effects", "predicate": {"scheduling_effects": {"allowed_mask": 0}}},
        ]}], "scheduling_effects requires a unified contract"),
        ("combined", [function("bad", f"async {suspending}", contract=ids["plain"])],
         "cannot declare the stackful"),
        ("await-sync", [function("bad", suspending, "{ effects::leaf(input).await }", ids["plain"])],
         "await requires an async function body"),
        ("stackful-call", [function("bad", asynchronous, f"{{ {prefix} }}", ids["plain"])],
         "stackful suspension requires"),
        ("async-main", [plain, function("entry", "async () -> ExitStatus", "{ 0 }"),
                        *bind("main", "entry")], "main requires an ordinary"),
        ("stackful-main", [plain, function("entry", "() -> ExitStatus effects(suspends)", "{ 0 }"),
                           *bind("main", "entry")], "main requires an ordinary"),
        ("await-ordinary", [
            function("bad", asynchronous,
                     f'{{ call("{ids["ordinary"]}", "{ids["plain"]}", input).await }}', ids["plain"])
        ], "await requires an async computation"),
        ("await-missing-provider", [
            function("bad", "async () -> I64",
                     f'{{ call("{missing_pin}", "{ids["plain"]}").await }}', ids["plain"])
        ], "missing direct callee"),
        ("await-missing-contract", [
            function("bad", "async () -> I64",
                     f'{{ call("{ids["async_zero"]}", "{missing_pin}").await }}', ids["plain"])
        ], "missing required direct call contract"),
    ]:
        error = client.call("apply_change_set", apply_request(workspace_id, revision, label, rejected_ops),
                            succeeds=False)
        assert message in error["message"], error
        assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == revision

    old = create(client, "old_effects")
    rejected = client.call("apply_change_set", apply_request(old["workspace_id"], 0, "old", [
        plain, function("bad", asynchronous),
    ]), succeeds=False)
    assert "callable effects are unavailable" in rejected["message"], rejected

    second = client.call("apply_change_set", apply_request(workspace_id, revision, "exact", [
        plain,
        function("exact", asynchronous,
                 f'{{ call("{ids["async_leaf"]}", "{ids["plain"]}", input).await }}'),
        *bind("exact", "exact"),
        function("exact_zero", "async () -> I64",
                 f'{{ call("{ids["async_zero"]}", "{ids["plain"]}").await }}'),
        *bind("exact_zero", "exact_zero"),
        function("cold_zero", "async () -> I64",
                 f'{{ let _ = call("{ids["async_zero"]}", "{ids["plain"]}"); 17i64 }}'),
        *bind("cold_zero", "cold_zero"),
    ]))
    scheduling = client.call("verify_workspace", scope(second))["scheduling_projection"]
    rows = scheduling["functions"]
    pins = second["identities"]
    exact = rows[pins["exact_zero"]]
    cold = rows[pins["cold_zero"]]
    target = ids["async_zero"]
    assert exact["inline"] == [[target, target]] and exact["known_may_mask"] == 6
    assert cold["cold"] == [[target, target]] and cold["inline"] == [] and cold["known_may_mask"] == 0
    assert rows[ids["await_leaf"]]["inline"] == [["effects::leaf", ids["async_leaf"]]]
    assert rows[ids["stackful"]]["intrinsic_allowed_mask"] == 15
    assert rows[ids["ordinary"]]["intrinsic_allowed_mask"] == 31
    committed = client.call("commit_workspace", scope(second))
    package = Path(committed["package_path"])
    before = {path.name: path.read_bytes() for path in package.iterdir() if path.is_file()}
    # The fresh-import blocks below share the suite catalog: importing a
    # just-published package again is idempotent there, and the read-only
    # package-bytes assertions are unaffected by the other catalog contents.
    with server(executable, root) as fresh:
        loaded = fresh.call("import_package", {"path": str(package)})
        assert loaded["snapshot_id"] == committed["snapshot_id"], loaded
        uri = f"llmlang://snapshot/{loaded['snapshot_id']}/object"
        function_row = read_object(fresh, f"{uri}/functions/{ids['await_leaf']}")["row"]
        signature_hash = function_row["function_signature_hash"]
        signature_row = read_object(fresh, f"{uri}/function_signatures/{signature_hash}")["row"]
        assert signature_row["function_signature_content"] == asynchronous, signature_row
        for optimize in (False, True):
            artifact = fresh.call("build_package", {
                "snapshot_id": loaded["snapshot_id"], "target": "linux-x86_64",
                "optimize": optimize,
            })
            paths = artifact["exports"]
            source = root / "effects-harness.rs"
            source.write_text(f"""
use std::future::Future;
use std::task::{{Context, Poll, Waker}};
fn main() {{
    let mut context = Context::from_waker(Waker::noop());
    let mut named = std::pin::pin!(llmlang_native::{paths['effects.work']}(41));
    let mut exact = std::pin::pin!(llmlang_native::{paths['effects.exact']}(42));
    let mut zero = std::pin::pin!(llmlang_native::{paths['effects.exact_zero']}());
    let mut cold = std::pin::pin!(llmlang_native::{paths['effects.cold_zero']}());
    assert_eq!(named.as_mut().poll(&mut context), Poll::Ready(41));
    assert_eq!(exact.as_mut().poll(&mut context), Poll::Ready(42));
    assert_eq!(zero.as_mut().poll(&mut context), Poll::Ready(43));
    assert_eq!(cold.as_mut().poll(&mut context), Poll::Ready(17));
}}
""")
            harness = root / "effects-harness"
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                            f"llmlang_native={artifact['artifact']}", "-o", harness, source],
                           check=True, timeout=30)
            subprocess.run([harness], check=True, timeout=10)
    assert before == {path.name: path.read_bytes() for path in package.iterdir() if path.is_file()}

    proof = client.call("create_package", {"name": "effect_proof", "language_version": "2.5.8.1.1"})
    claim = {"op": "put_contract", "id": "plain",
             "rules": [{"kind": "ensures", "predicate": "result == input"}]}
    awaiting_proof = client.call("apply_change_set", apply_request(proof["workspace_id"], 0, "required", [
        {"op": "set_version", "version": "1", "expected_version": None},
        claim, function("provider", asynchronous), *bind("work", "provider"),
    ]))
    unsupported = client.call("commit_workspace", scope(awaiting_proof), succeeds=False)
    assert unsupported["code"] == "VerificationFailed", unsupported
    assert unsupported["verification"]["report"]["report"]["status"] == "UNSUPPORTED", unsupported


def check_structure_declarations(client, executable, root):
    workspace = client.call("create_package", {
        "name": "records", "language_version": "2.5.8.1.1",
    })
    workspace_id = workspace["workspace_id"]

    def structure(id, name, fields, parents=None, copy_policy="copyable"):
        return {
            "op": "put_structure", "id": id, "name": name, "fields": fields,
            "parents": parents or [], "copy_policy": copy_policy,
        }

    def member(name, type):
        return {"name": name, "type": type}

    def named_identity(id):
        return {
            "op": "put_function", "id": id, "provided_contract": local("plain"),
            "signature": "(value: Structure<records.Pair>) -> Structure<records.Pair>",
            "canonical_body": "{ value }",
        }

    def signature_for(session, uri, function):
        row = read_object(session, f"{uri}/functions/{function}")["row"]
        signature_uri = f"{uri}/function_signatures/{row['function_signature_hash']}"
        return read_object(session, signature_uri)

    def expected_signature(pin):
        exact = json.dumps({"struct_impl_hash": pin}, separators=(",", ":"))
        return f"(value: {exact}) -> {exact}"

    first = client.call("apply_change_set", apply_request(workspace_id, 0, "records", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "bind_structure", "name": "records.Pair", "structure": local("pair"),
         "expected_structure": None},
        named_identity("original"),
        structure("wrapper", "records.Wrapper", [member("inner", {"struct_impl_hash": local("pair")})]),
        structure("pair", "records.Pair", [member("first", "I32"), member("second", "U8")]),
        structure("axes", "records.Axes", [member("x", "I32"), member("y", "U8")]),
        structure("reordered", "records.Reordered", [member("y", "U8"), member("x", "I32")]),
        structure("left", "records.Left", [member("left_tag", "I32")], parents=[
            {"name": "pair", "struct_impl_hash": local("pair")},
        ]),
        structure("right", "records.Right", [member("right_tag", "I32")], parents=[
            {"name": "pair", "struct_impl_hash": local("pair")},
        ]),
        structure("diamond", "records.Diamond", [member("tag", "I32")], parents=[
            {"name": "left", "struct_impl_hash": local("left")},
            {"name": "right", "struct_impl_hash": local("right")},
        ]),
        structure("owned", "records.Owned", [member("value", "I64")], copy_policy="forbidden"),
        structure("owned_wrapper", "records.OwnedWrapper", [
            member("owned", {"struct_impl_hash": local("owned")}),
        ], copy_policy="forbidden"),
        {"op": "put_contract", "id": "plain", "rules": []},
        implementation("scalar", constant(1), local("plain")),
        {"op": "put_interface", "id": "scalar_api", "name": "scalar", "public_contract": local("plain")},
        {"op": "bind", "interface": local("scalar_api"), "implementation": local("scalar"),
         "expected_implementation": None},
    ]))
    ids = first["identities"]
    uri = f"llmlang://workspace/{workspace_id}/object"
    original = signature_for(client, uri, ids["original"])
    assert original["row"]["function_signature_content"] == expected_signature(ids["pair"])
    assert any(edge["uri"] == f"{uri}/structures/{ids['pair']}" for edge in original["outgoing"])
    pair, axes, reordered = [
        read_object(client, f"{uri}/structures/{ids[key]}")["row"]
        for key in ("pair", "axes", "reordered")
    ]
    assert ids["pair"] != ids["axes"] and pair["type_hash"] == axes["type_hash"]
    assert "field_access" not in pair["canonical_declaration"], pair
    assert pair["type_hash"] != reordered["type_hash"]
    shapes = [read_object(client, f"{uri}/structure_types/{row['type_hash']}")["row"]
              for row in (pair, reordered)]
    assert shapes[0]["identity_hash"] != shapes[1]["identity_hash"]
    assert all("representation_requirements" not in row for row in shapes), shapes
    for label, operations, message in [
        ("duplicate", [structure("bad", "records.Bad", [member("x", "I32"), member("x", "U8")])],
         "duplicate structure member"),
        ("old-representation-field", [{**structure("bad", "records.Bad", [member("x", "I32")]),
                                        "representation_requirements": "c"}],
         "unknown field `representation_requirements`"),
        ("old-copy-policy", [structure("bad", "records.Bad", [member("x", "I32")],
                                       copy_policy="structural")], "unknown variant `structural`"),
        ("old-field-access", [{**structure("bad", "records.Bad", [member("x", "I32")]),
                               "field_access": "owner"}], "unknown field `field_access`"),
        ("removed-field-visibility", [{**structure("bad", "records.Bad", [member("x", "I32")]),
                                       "field_visibility": "private"}], "unknown field `field_visibility`"),
        ("copyable-with-forbidden-field", [structure("bad", "records.Bad", [
            member("owned", {"struct_impl_hash": ids["owned"]}),
        ])], "member owned has copy policy forbidden"),
        ("copyable-with-forbidden-parent", [structure("bad", "records.Bad", [], parents=[
            {"name": "parent", "struct_impl_hash": ids["owned_wrapper"]},
        ])], "member parent has copy policy forbidden"),
        ("redefined-parent-field", [structure("bad", "records.Bad", [member("first", "I32")], parents=[
            {"name": "base", "struct_impl_hash": ids["pair"]},
        ])], "redefines inherited field first"),
        ("redefined-transitive-field", [structure("bad", "records.Bad", [member("second", "I32")], parents=[
            {"name": "diamond", "struct_impl_hash": ids["diamond"]},
        ])], "redefines inherited field second"),
        ("empty-c-record", [structure("bad", "records.Bad", [])], "requires a nonempty record"),
        ("missing", [structure("bad", "records.Bad", [member("x", {"struct_impl_hash": "0"*64})])],
         "missing structure pin"),
        ("wrong-kind", [{"op": "put_contract", "id": "rule", "rules": []},
                        structure("bad", "records.Bad", [member("x", {"struct_impl_hash": local("rule")})])],
         "does not identify a structures"),
        ("cycle", [structure("bad", "records.Bad", [member("x", {"struct_impl_hash": local("bad")})])],
         "cyclic local identities"),
        ("wrong-owner", [structure("bad", "foreign.Bad", [member("x", "I32")])], "package namespace"),
        ("stale", [{"op": "unbind_structure", "name": "records.Pair", "expected_structure": ids["axes"]}],
         "structure selection"),
        ("unbound-in-batch", [
            {"op": "unbind_structure", "name": "records.Pair", "expected_structure": ids["pair"]},
            {"op": "put_contract", "id": "plain", "rules": []},
            named_identity("unbound"),
        ], "no selected structure records.Pair"),
    ]:
        rejected = client.call("apply_change_set", apply_request(workspace_id, first["revision"], label, operations),
                               succeeds=False)
        assert message in rejected["message"], rejected
        assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == first["revision"]

    committed = client.call("commit_workspace", scope(first))
    package1 = Path(committed["package_path"])
    revised = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    second = client.call("apply_change_set", apply_request(revised["workspace_id"], revised["revision"], "version-2", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        structure("new_pair", "records.Pair", [member("wide", "I64"), member("second", "U8")]),
        {"op": "bind_structure", "name": "records.Pair", "structure": local("new_pair"),
         "expected_structure": ids["pair"]},
        {**named_identity("updated"), "provided_contract": ids["plain"]},
    ]))
    new_pin = second["identities"]["new_pair"]
    published = client.call("commit_workspace", scope(second))
    consumer = client.call("create_package", {"name": "record_consumer", "language_version": "2.5.8.1.1"})
    embedded = structure("embedded", "record_consumer.Embedded", [
        member("value", {"struct_impl_hash": ids["pair"]}),
    ])
    edits = client.call("apply_change_set", apply_request(consumer["workspace_id"], 0, "external", [
        embedded,
        {"op": "pin_dependency", "name": "records", "version": committed["version"],
         "expected_version": None},
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        named_identity("dependency_name"),
        implementation("scalar", constant(2), local("plain")),
        {"op": "put_interface", "id": "scalar_api", "name": "scalar", "public_contract": local("plain")},
        {"op": "bind", "interface": local("scalar_api"), "implementation": local("scalar"),
         "expected_implementation": None},
    ]))
    external = client.call("commit_workspace", scope(edits))
    with server(executable, root) as fresh:
        for commit, pin in [(committed, ids["pair"]), (published, new_pin)]:
            path = Path(commit["package_path"])
            loaded = fresh.call("import_package", {"path": str(path)})
            assert loaded["snapshot_id"] == commit["snapshot_id"]
            selection, = json.loads((path / "structure_bindings.json").read_text())
            version, = json.loads((path / "versions.json").read_text())
            assert selection["structImplHash"] == pin
            assert selection["versionHash"] == version["versionHash"]
            previous = f"llmlang://snapshot/{loaded['snapshot_id']}/object/structures/{ids['pair']}"
            assert read_object(fresh, previous)["row"] == pair
            uri = f"llmlang://snapshot/{loaded['snapshot_id']}/object"
            assert signature_for(fresh, uri, ids["original"])["row"] == original["row"]
            if pin == new_pin:
                updated = signature_for(fresh, uri, second["identities"]["updated"])
                assert updated["row"]["function_signature_content"] == expected_signature(new_pin)
        path = Path(external["package_path"])
        loaded = fresh.call("import_package", {"path": str(path)})
        assert loaded["snapshot_id"] == external["snapshot_id"]
        rows = json.loads((path / "structures.json").read_text())
        assert [row["structImplHash"] for row in rows] == [edits["identities"]["embedded"]]
        uri = f"llmlang://snapshot/{loaded['snapshot_id']}/object/structures/{edits['identities']['embedded']}"
        row = read_object(fresh, uri)["row"]
        assert row["canonical_declaration"]["fields"][0]["type"]["struct_impl_hash"] == ids["pair"]
        uri = f"llmlang://snapshot/{loaded['snapshot_id']}/object"
        resolved = signature_for(fresh, uri, edits["identities"]["dependency_name"])
        assert resolved["row"]["function_signature_content"] == expected_signature(ids["pair"])
    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    unbound = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
        "unbind", [{"op": "unbind_structure", "name": "records.Pair", "expected_structure": new_pin}]))
    assert unbound["structure_bindings"] == []
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
    assert read_object(client, f"{uri}/structures/{new_pin}")["row"]["struct_impl_hash"] == new_pin
    still_selected, = json.loads((package1 / "structure_bindings.json").read_text())
    assert still_selected["structImplHash"] == ids["pair"]


def check_unknown_state_compatibility(executable, root):
    from exact_layout_target import EDITION, TARGET

    name = "unknown_compatibility"
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_state_contract", "id": "contract", "kind": "structure",
         "state_signature": {"compatibility": "static", "roles": [{"name": "self",
             "shape": {"fields": [{"path": ["balance"], "type": "I64"}]}}]},
         "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
             "predicate": {"op": "binary", "operator": "ge",
                 "left": {"op": "field", "role": "self", "state": "current", "path": ["balance"]},
                 "right": {"op": "int", "value": 0}}}]},
        {"op": "put_structure", "id": "account", "name": f"{name}.Account",
         "fields": [{"name": "balance", "type": "I64"}], "parents": [],
         "copy_policy": "copyable", "contract_hash": local("contract")},
        {"op": "put_structure_layout", "id": "layout", "structure": local("account"),
         "target_abi_profile": TARGET, "fields": []},
        {"op": "put_structure_type", "id": "type", "layout": local("layout")},
        {"op": "bind_structure_type", "name": f"{name}.Account", "target_abi_profile": TARGET,
         "chosen_type": local("type"), "expected_type": None},
    ]

    def author(client):
        workspace = client.call("create_package", {"name": name, "language_version": EDITION})
        return client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, "static-compatibility", operations,
        ))

    with server(executable, root / "compatibility-sat") as client:
        valid = author(client)
        verification = client.call("verify_workspace", scope(valid))
        assert verification["report"]["ok"], verification
        proven, = verification["report"]["report"]["state_compatibility_checks"]
        assert proven["status"] == "VERIFIED" and proven["mode"] == "static", proven
        assert proven["contract_hash"] == valid["identities"]["contract"], proven
        witness, = proven["witness"]
        assert witness["role"] == "self" and witness["path"] == ["balance"], witness
        assert int(witness["value"]) >= 0, witness
        assert client.call("commit_workspace", scope(valid))["snapshot_id"]

    # This catalog has a single static query and no function proofs. Give it a
    # deterministic SMT-LIB unknown response without relying on a timeout.
    reason = "fixture cannot decide state compatibility"
    solver = root / "compatibility-unknown-z3"
    solver.write_text(f"""#!{sys.executable}
import sys

for line in sys.stdin:
    command = line.strip()
    if command == "(get-info :version)":
        print('(:version "compatibility-fixture")', flush=True)
    elif command == "(check-sat)":
        print("unknown", flush=True)
    elif command == "(get-info :reason-unknown)":
        print('(:reason-unknown "{reason}")', flush=True)
    elif command.startswith('(echo "'):
        print(command.split('"')[1], flush=True)
""")
    solver.chmod(0o700)

    state = root / "compatibility-unknown"
    with patch.dict(os.environ, {"Z3": str(solver)}), server(executable, state) as client:
        candidate = author(client)
        assert candidate["identities"] == valid["identities"], candidate
        workspace = {"workspace_id": candidate["workspace_id"]}
        before = client.call("inspect_workspace", workspace)
        assert before["state"] == "open" and before["revision"] == candidate["revision"], before

        def check_refusal(verification):
            assert verification["workspace_id"] == candidate["workspace_id"], verification
            assert verification["revision"] == candidate["revision"], verification
            report = verification["report"]
            assert not report["ok"], verification
            check, = report["report"]["state_compatibility_checks"]
            expected = {key: proven[key] for key in ("kind", "contract_hash", "mode", "rule_hashes")}
            assert check == {**expected, "status": "UNKNOWN", "reason": reason}, check
            failure, = verification["failures"]
            assert failure["kind"] == "unknown-state-invariant-compatibility", failure
            assert failure["evidence"] == check, failure

        check_refusal(client.call("verify_workspace", scope(candidate)))
        refused = client.call("commit_workspace", scope(candidate), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        check_refusal(refused["verification"])
        after = client.call("inspect_workspace", workspace)
        assert after["state"] == before["state"] and after["revision"] == before["revision"], after
        assert not (state / "packages" / name / "1").exists()


def check_state_contracts(client, executable, root):
    workspace = client.call("create_package", {"name": "state_rules", "language_version": "2.5.8.1.1"})
    workspace_id = workspace["workspace_id"]

    def field(role, state="current", name="balance"):
        return {"op": "field", "role": role, "state": state, "path": [name]}

    def compare(operator, left, right):
        return {"op": "binary", "operator": operator, "left": left, "right": right}

    rule = {"kind": "invariant", "check_boundary": "operation_exit",
            "predicate": compare("ge", field("self"), {"op": "int", "value": 0})}
    contract = {
        "op": "put_state_contract", "id": "account_contract", "kind": "structure",
        "state_signature": {"roles": [{"name": "self",
            "shape": {"fields": [{"path": ["balance"], "type": "I64"}]}}]},
        "rules": [rule],
    }
    account = {
        "op": "put_structure", "id": "account", "name": "state_rules.Account",
        "fields": [{"name": "balance", "type": "I64"}], "parents": [],
        "copy_policy": "copyable",
        "contract_hash": local("account_contract"),
    }
    transfer = {
        "op": "put_state_contract", "id": "transfer", "kind": "domain",
        "state_signature": {"compatibility": "runtime", "roles": [
            {"name": name, "shape": {"struct_impl_hash": local("account")}}
            for name in ("source", "destination")
        ]},
        "rules": [{"kind": "transition", "check_boundary": "transaction_commit",
            "predicate": compare("le", field("source", "after"), field("source", "before"))}],
    }
    scalar = [
        {"op": "put_contract", "id": "plain", "rules": []},
        implementation("scalar", constant(1), local("plain")),
        {"op": "put_interface", "id": "scalar_api", "name": "scalar", "public_contract": local("plain")},
        {"op": "bind", "interface": local("scalar_api"), "implementation": local("scalar"),
         "expected_implementation": None},
    ]
    uncontracted_account = {key: value for key, value in account.items() if key != "contract_hash"}
    good = client.call("apply_change_set", apply_request(workspace_id, 0, "contracts", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "bind_structure", "name": "state_rules.Account", "structure": local("account"),
         "expected_structure": None},
        transfer, account, {**uncontracted_account, "id": "uncontracted"}, contract, *scalar,
    ]))
    ids = good["identities"]
    uri = f"llmlang://workspace/{workspace_id}/object"
    account_node = read_object(client, f"{uri}/structures/{ids['account']}")
    uncontracted = read_object(client, f"{uri}/structures/{ids['uncontracted']}")["row"]
    contract_node = read_object(client, f"{uri}/contracts/{ids['account_contract']}")
    transfer_node = read_object(client, f"{uri}/contracts/{ids['transfer']}")
    assert account_node["row"]["contract_hash"] == ids["account_contract"]
    assert ids["account"] != ids["uncontracted"] and account_node["row"]["type_hash"] == uncontracted["type_hash"]
    assert contract_node["row"]["state_signature"]["compatibility"] == "static"
    assert {"relation": "OwningContract", "uri": f"{uri}/contracts/{ids['account_contract']}"} in account_node["outgoing"]
    assert any(edge["uri"] == f"{uri}/structures/{ids['account']}" for edge in transfer_node["outgoing"])
    assert any("/contract_rules/" in edge["uri"] for edge in contract_node["incoming"])

    for label, operations, message in [
        ("bad-attachment", [{**account, "contract_hash": ids["transfer"]}], "requires a structure contract"),
        ("bad-view", [{**account, "fields": [{"name": "balance", "type": "U64"}]}, contract], "self view type mismatch"),
        ("bad-local", [{**account, "contract_hash": local("scalar")}, *scalar], "does not identify a contracts"),
        ("bad-boundary", [{**contract, "rules": [{**rule, "check_boundary": "return"}]}], "unknown variant"),
        ("bad-phase", [{**contract, "rules": [{**rule,
            "predicate": compare("ge", field("self", "before"), {"op": "int", "value": 0})}]}],
         "invariants read current state"),
        ("bad-predicate", [{**contract, "rules": [{**rule,
            "predicate": compare("ge", field("self"), {"op": "bool", "value": True})}]}], "incompatible operands"),
        ("removed", [{"op": "remove_object", "table": "contracts", "identity": ids["account_contract"],
            "expected_hash": contract_node["content_hash"]}], "retained references"),
    ]:
        rejected = client.call("apply_change_set", apply_request(workspace_id, good["revision"], label, operations),
                               succeeds=False)
        assert message in rejected["message"], rejected
        assert client.call("inspect_workspace", {"workspace_id": workspace_id})["revision"] == good["revision"]

    report = client.call("verify_workspace", scope(good))["report"]
    assert report["ok"], report
    compatibility, = report["report"]["state_compatibility_checks"]
    assert compatibility["contract_hash"] == ids["account_contract"], compatibility
    assert compatibility["status"] == "VERIFIED", compatibility
    assert int(compatibility["witness"][0]["value"]) >= 0, compatibility
    committed = client.call("commit_workspace", scope(good))
    with server(executable, root) as fresh:
        imported = fresh.call("import_package", {"path": committed["package_path"]})
        assert imported["snapshot_id"] == committed["snapshot_id"]
        uri = f"llmlang://snapshot/{imported['snapshot_id']}/object"
        assert read_object(fresh, f"{uri}/contracts/{ids['account_contract']}")["row"] == contract_node["row"]
        assert read_object(fresh, f"{uri}/contracts/{ids['transfer']}")["row"] == transfer_node["row"]
        assert read_object(fresh, f"{uri}/structures/{ids['account']}")["row"] == account_node["row"]

        candidate = fresh.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        wrapper = "state_rules.Wrapper"
        borrowed = json.dumps({"borrow": "exclusive", "type": f"Structure<{wrapper}>"},
                              separators=(",", ":"))
        changed = fresh.call("apply_change_set", apply_request(
            candidate["workspace_id"], candidate["revision"], "require-state-proof", [
                {"op": "set_version", "version": "2", "expected_version": "1"},
                {"op": "put_structure", "id": "wrapper", "name": wrapper, "parents": [],
                 "fields": [{"name": "account", "type": {"struct_impl_hash": ids["account"]}}],
                 "copy_policy": "copyable"},
                {"op": "bind_structure", "name": wrapper, "structure": local("wrapper"),
                 "expected_structure": None},
                {"op": "put_function", "id": "construct", "signature": "() -> Structure<state_rules.Account>",
                 "canonical_body": "{ record::state_rules::Account { balance: 1i64 } }",
                 "provided_contract": ids["plain"]},
                {"op": "put_function", "id": "update", "signature": f"(wrapper: {borrowed}) -> I64",
                 "canonical_body": "{ wrapper.account.balance = -1i64; wrapper.account.balance }",
                 "provided_contract": ids["plain"]},
                {"op": "put_function", "id": "discard", "signature": "() -> I64",
                 "canonical_body": "{ let unused = record::state_rules::Account { balance: -1i64 }; 0i64 }",
                 "provided_contract": ids["plain"]},
            ]))
        verification = fresh.call("verify_workspace", scope(changed))
        report = verification["report"]["report"]
        assert report["status"] == "UNSUPPORTED", verification
        failures = verification["failures"]
        assert {failure["function"]["impl_hash"] for failure in failures} == {
            changed["identities"][name] for name in ("update", "discard")
        }, failures
        construction, = report["state_construction_checks"]
        assert construction["status"] == "VERIFIED" and construction["state"] == {"balance": 1}, report
        for failure in failures:
            assert failure["kind"] == "unsupported-state-contract", failure
            assert failure["structure"]["struct_impl_hash"] == ids["account"], failure
            assert failure["contract"]["contract_hash"] == ids["account_contract"], failure
            evidence = failure["evidence"]
            assert evidence["rule_kind"] == "invariant" and evidence["check_boundary"] == "operation_exit", failure
            assert evidence["rule_hash"] == failure["contract"]["rules"][0]["rule_hash"], failure
            assert evidence["implementation_hash"] not in report["no_behavioral_obligations"], failure
        prefix = f"llmlang://workspace/{changed['workspace_id']}/object"
        assert len(verification["run_ids"]) == 3, verification
        statuses = []
        for run_id in verification["run_ids"]:
            run = read_object(fresh, f"{prefix}/verification_runs/{run_id}")["row"]
            statuses.append(run["status"])
            obligation = read_object(fresh, f"{prefix}/verification_obligations/{run['obligation_hash']}")["row"]
            assert obligation["kind"] == "structure_contract_check", obligation
            assert obligation["struct_impl_hash"] == ids["account"], obligation
        assert sorted(statuses) == ["UNSUPPORTED", "UNSUPPORTED", "VERIFIED"], statuses
        refused = fresh.call("commit_workspace", scope(changed), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
        assert refused["verification"]["report"]["report"]["status"] == "UNSUPPORTED", refused

        for mode, status in (("static", "REJECTED"), ("runtime", "DEFERRED"), ("disabled", "DISABLED")):
            branch = fresh.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
            shape = {"fields": [{"path": ["balance"], "type": "I64"}]}
            lower = {**rule, "predicate": compare("ge", field("source"), {"op": "int", "value": 0})}
            upper = {**rule, "predicate": compare("lt", field("source"), {"op": "int", "value": 0})}
            conflict = {
                "op": "put_state_contract", "id": "conflict", "kind": "domain",
                "state_signature": {"compatibility": mode, "roles": [
                    {"name": "source", "shape": {"struct_impl_hash": ids["account"]}},
                    {"name": "destination", "shape": shape},
                ]}, "rules": [lower, upper],
            }
            edited = fresh.call("apply_change_set", apply_request(
                branch["workspace_id"], branch["revision"], f"compatibility-{mode}", [
                    {"op": "set_version", "version": "2", "expected_version": "1"}, conflict,
                ]))
            verification = fresh.call("verify_workspace", scope(edited))
            evidence = next(check for check in verification["report"]["report"]["state_compatibility_checks"]
                            if check["contract_hash"] == edited["identities"]["conflict"])
            assert evidence["status"] == status, evidence
            if mode == "static":
                assert set(evidence["conflicting_rule_hashes"]) == set(evidence["rule_hashes"]), evidence
                refused = fresh.call("commit_workspace", scope(edited), succeeds=False)
                assert refused["code"] == "VerificationFailed", refused
                failure, = refused["verification"]["failures"]
                assert failure["kind"] == "incompatible-state-invariants", failure
                assert failure["contract"]["contract_hash"] == evidence["contract_hash"], failure
            else:
                assert verification["report"]["ok"], verification

        for balance in (-1, 21):
            branch = fresh.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
            candidate = fresh.call("apply_change_set", apply_request(
                branch["workspace_id"], branch["revision"], f"construct-{balance}", [
                    {"op": "set_version", "version": "2", "expected_version": "1"},
                    {"op": "put_function", "id": "construct", "signature": "() -> Structure<state_rules.Account>",
                     "canonical_body": f"{{ record::state_rules::Account {{ balance: {balance}i64 }} }}",
                     "provided_contract": ids["plain"]},
                    {"op": "put_interface", "id": "construct_api", "name": "construct", "public_contract": ids["plain"]},
                    {"op": "bind", "interface": local("construct_api"), "implementation": local("construct"),
                     "expected_implementation": None},
                ]))
            verification = fresh.call("verify_workspace", scope(candidate))
            evidence, = verification["report"]["report"]["state_construction_checks"]
            assert evidence["state"] == {"balance": balance}, evidence
            if balance < 0:
                refused = fresh.call("commit_workspace", scope(candidate), succeeds=False)
                assert refused["code"] == "VerificationFailed", refused
                failure, = refused["verification"]["failures"]
                assert failure["kind"] == "state-invariant-on-construction", failure
                assert failure["evidence"]["state"] == {"balance": balance}, failure
            else:
                assert evidence["status"] == "VERIFIED", evidence
                proven = fresh.call("commit_workspace", scope(candidate))
                with server(executable, root) as builder:
                    restored = builder.call("import_package", {"path": proven["package_path"]})
                    assert restored["snapshot_id"] == proven["snapshot_id"], restored
                    for optimize in (False, True):
                        native = builder.call("build_package", {
                            "snapshot_id": proven["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
                        })
                        symbol = native["exports"]["state_rules.construct"]
                        source = root / "invoke-constructor.rs"
                        binary = root / "invoke-constructor"
                        source.write_text(f"fn main() {{ assert_eq!(llmlang_native::{symbol}().balance, 21); }}\n")
                        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", source,
                                        "--extern", f"llmlang_native={native['artifact']}", "-o", binary],
                                       check=True, timeout=30)
                        subprocess.run([binary], check=True, timeout=10)
                later = fresh.call("open_workspace", {"snapshot_id": proven["snapshot_id"]})
                read = fresh.call("apply_change_set", apply_request(
                    later["workspace_id"], later["revision"], "unknown-caller-footprint", [
                        {"op": "set_version", "version": "3", "expected_version": "2"},
                        {"op": "put_function", "id": "reader", "signature": "() -> I64",
                         "canonical_body": "{ state_rules::construct().balance }",
                         "provided_contract": ids["plain"]},
                    ]))
                blocked = fresh.call("commit_workspace", scope(read), succeeds=False)
                assert blocked["code"] == "VerificationFailed", blocked
                failure, = blocked["verification"]["failures"]
                assert failure["evidence"]["callee_impl_hash"] == candidate["identities"]["construct"], failure

        check_local_state_constructors(fresh, imported, ids)


def check_local_state_constructors(client, base, ids):
    for version, setup, expected, balance in (
        ("local-proved", "let seed = 21i64; let balance = seed;", "VERIFIED", 21),
        ("local-rejected", "let seed = -1i64; let balance = seed;", "REJECTED", -1),
        ("local-mutable", "let mut balance = 21i64; balance = -1i64;", "UNSUPPORTED", None),
        ("local-shadow", "let balance = 21i64; let r#balance = -1i64;", "UNSUPPORTED", None),
    ):
        branch = client.call("open_workspace", {"snapshot_id": base["snapshot_id"]})
        edited = client.call("apply_change_set", apply_request(
            branch["workspace_id"], branch["revision"], version, [
                {"op": "set_version", "version": version, "expected_version": "1"},
                {"op": "put_function", "id": "construct", "signature": "() -> Structure<state_rules.Account>",
                 "canonical_body": f"{{ {setup} record::state_rules::Account {{ balance }} }}",
                 "provided_contract": ids["plain"]},
                {"op": "put_interface", "id": "construct_api", "name": "construct",
                 "public_contract": ids["plain"]},
                {"op": "bind", "interface": local("construct_api"), "implementation": local("construct"),
                 "expected_implementation": None},
            ]))
        verification = client.call("verify_workspace", scope(edited))
        report = verification["report"]["report"]
        if expected == "UNSUPPORTED":
            assert report["status"] == expected, verification
            assert not report["state_construction_checks"], verification
        else:
            evidence, = report["state_construction_checks"]
            assert evidence["status"] == expected, evidence
            assert evidence["state"] == {"balance": balance}, evidence
            assert evidence["implementation_hash"] == edited["identities"]["construct"], evidence
            assert evidence["struct_impl_hash"] == ids["account"], evidence
            assert evidence["contract_hash"] == ids["account_contract"], evidence
            assert evidence["check_boundary"] == "operation_exit", evidence
        if expected == "VERIFIED":
            assert client.call("commit_workspace", scope(edited))["snapshot_id"]
        else:
            refused = client.call("commit_workspace", scope(edited), succeeds=False)
            assert refused["code"] == "VerificationFailed", refused
            failure, = refused["verification"]["failures"]
            assert failure["function"]["impl_hash"] == edited["identities"]["construct"], failure
            assert failure["structure"]["struct_impl_hash"] == ids["account"], failure
            assert failure["contract"]["contract_hash"] == ids["account_contract"], failure
            if expected == "REJECTED":
                assert failure["kind"] == "state-invariant-on-construction", failure
                assert failure["evidence"]["state"] == {"balance": -1}, failure
                assert failure["evidence"]["rule_hash"] == failure["contract"]["rules"][0]["rule_hash"], failure
            else:
                assert failure["kind"] == "unsupported-state-contract", failure


def check_parameterized_constructors(client):
    for kind, expected, copy in (
        ("I64", "REJECTED", False), ("U64", "VERIFIED", False),
        ("I64", "REJECTED", True), ("U64", "VERIFIED", True),
    ):
        package = f"account_{kind.lower()}" + ("_copy" if copy else "")
        setup = "let balance = amount; " if copy else ""
        initializer = "balance" if copy else "balance: amount"
        record = f"{package}.Account"
        workspace = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
        candidate = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], "account-constructor", [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "put_state_contract", "id": "nonnegative", "kind": "structure",
                 "state_signature": {"roles": [{"name": "self",
                     "shape": {"fields": [{"path": ["balance"], "type": kind}]}}]},
                 "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                            "predicate": {"op": "binary", "operator": "ge",
                                          "left": {"op": "field", "role": "self",
                                                   "state": "current", "path": ["balance"]},
                                          "right": {"op": "int", "value": 0}}}]},
                {"op": "put_structure", "id": "account", "name": record, "parents": [],
                 "fields": [{"name": "balance", "type": kind}], "copy_policy": "copyable",
                 "contract_hash": local("nonnegative")},
                {"op": "bind_structure", "name": record, "structure": local("account"),
                 "expected_structure": None},
                {"op": "put_function", "id": "make", "signature": f"(amount: {kind}) -> Structure<{record}>",
                 "canonical_body": f"{{ {setup}record::{package}::Account {{ {initializer} }} }}",
                 "provided_contract": local("plain")},
                {"op": "put_interface", "id": "make_api", "name": "make", "public_contract": local("plain")},
                {"op": "bind", "interface": local("make_api"), "implementation": local("make"),
                 "expected_implementation": None},
            ]))
        for _ in range(2):
            verification = client.call("verify_workspace", scope(candidate))
            evidence, = verification["report"]["report"]["state_construction_checks"]
            assert evidence["status"] == expected, evidence
            if expected == "REJECTED":
                amount = evidence["arguments"]["amount"]
                assert amount < 0 and evidence["state"] == {"balance": amount}, evidence
        if expected == "REJECTED":
            refused = client.call("commit_workspace", scope(candidate), succeeds=False)
            assert refused["code"] == "VerificationFailed", refused
            failure, = refused["verification"]["failures"]
            assert failure["kind"] == "state-invariant-on-construction", failure
        else:
            assert client.call("commit_workspace", scope(candidate))["snapshot_id"]


def check_native_records(client, executable, root):
    edition = "2.5.8.1.1"
    owner = "record_values"
    pair = f"Structure<{owner}.Pair>"
    linear = f"Structure<{owner}.Linear>"

    def descriptor(value):
        return json.dumps(value, separators=(",", ":"), sort_keys=True)

    def borrow(spelling, access):
        return descriptor({"borrow": access, "type": spelling})

    def declaration(id, name, policy, members, parents=()):
        return {"op": "put_structure", "id": id, "name": f"{owner}.{name}",
                "fields": [{"name": member, "type": kind} for member, kind in members],
                "parents": [{"name": alias, "struct_impl_hash": local(parent)} for alias, parent in parents],
                "copy_policy": policy}

    def function(id, signature, body, provided=local("plain")):
        return {"op": "put_function", "id": id, "signature": signature,
                "canonical_body": body, "provided_contract": provided}

    def export(name, provided=local("plain")):
        return [
            {"op": "put_interface", "id": f"{name}_api", "name": name, "public_contract": provided},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ]

    def build(session, snapshot, **extra):
        return session.call("build_package", {
            "snapshot_id": snapshot, "target": "linux-x86_64", **extra,
        })

    workspace = client.call("create_package", {"name": owner, "language_version": edition})
    workspace_id = workspace["workspace_id"]
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    applied = client.call("apply_change_set", apply_request(workspace_id, 0, "records", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "bind_structure", "name": f"{owner}.Pair", "structure": local("pair"),
         "expected_structure": None},
        {"op": "bind_structure", "name": f"{owner}.Linear", "structure": local("linear"),
         "expected_structure": None},
        {"op": "bind_structure", "name": f"{owner}.Derived", "structure": local("derived"),
         "expected_structure": None},
        plain,
        function("make", f"() -> {pair}", """{
            let mut probe = 0i64;
            record::record_values::Pair {
                second: { probe += 1; probe },
                first: { probe += 1; probe },
            }
        }"""),
        function("inspect", f"(value: {borrow(pair, 'shared')}) -> I64",
                 "{ value.first * 10 + value.second }"),
        function("write", f"(value: {borrow(pair, 'exclusive')}) -> Unit",
                 "{ value.first = 3; }"),
        function("copy_both", f"(value: {pair}) -> I64",
                 "{ let copied = value; value.first * 10 + copied.second }"),
        function("initialize_parents", f"(trace: {borrow(linear, 'exclusive')}, stop: I64) -> I64", """{
            let mut value = record::record_values::Derived {
                z_parent: record::record_values::Pair {
                    first: { trace.first = trace.first * 10i64 + 1i64; 3i64 },
                    second: 0i64,
                },
                a_parent: record::record_values::Pair {
                    first: {
                        if stop == 2i64 { return -2i64; }
                        trace.first = trace.first * 10i64 + 2i64;
                        5i64
                    },
                    second: 0i64,
                },
                z_own: {
                    if stop == 3i64 { return -3i64; }
                    trace.first = trace.first * 10i64 + 3i64;
                    7i64
                },
                a_own: { trace.first = trace.first * 10i64 + 4i64; 9i64 },
            };
            value.z_parent.first = value.z_parent.first + 1i64;
            value.z_parent.first * 1000i64 + value.a_parent.first * 100i64
                + value.z_own * 10i64 + value.a_own
        }"""),
        *export("make"), *export("inspect"), *export("write"), *export("copy_both"), *export("initialize_parents"),
        declaration("pair", "Pair", "copyable", [("first", "I64"), ("second", "I64")]),
        declaration("linear", "Linear", "forbidden", [("first", "I64")]),
        declaration("derived", "Derived", "copyable", [("z_own", "I64"), ("a_own", "I64")],
                    parents=[("z_parent", "pair"), ("a_parent", "pair")]),
    ]))
    ids = applied["identities"]
    uri = f"llmlang://workspace/{workspace_id}/object"
    factory = read_object(client, f"{uri}/functions/{ids['make']}")
    assert f"Record_{ids['pair']}" in factory["row"]["canonical_body"]
    assert any(edge["uri"] == f"{uri}/structures/{ids['pair']}" for edge in factory["outgoing"])
    for label, body, message in [
        ("duplicate", "{ record::record_values::Pair { first: 1, first: 2, second: 3 } }",
         "duplicate record initializer"),
        ("missing", "{ record::record_values::Pair { first: 1 } }", "missing record initializer second"),
    ]:
        rejected = client.call("apply_change_set", apply_request(workspace_id, applied["revision"], label, [
            function("bad", f"() -> {pair}", body, ids["plain"]),
        ]), succeeds=False)
        assert message in rejected["message"], rejected

    committed = client.call("commit_workspace", scope(applied))
    with server(executable, root) as fresh:
        imported = fresh.call("import_package", {"path": committed["package_path"]})
        assert imported["snapshot_id"] == committed["snapshot_id"]
        source = root / "record-harness.rs"
        harness = root / "record-harness"
        for optimize in (False, True):
            built = build(fresh, imported["snapshot_id"], optimize=optimize)
            symbols = {name.split(".")[-1]: symbol for name, symbol in built["exports"].items()}
            source.write_text(f"""
fn main() {{
    let mut value = llmlang_native::{symbols['make']}();
    assert_eq!(llmlang_native::{symbols['inspect']}(&value), 12);
    assert_eq!(llmlang_native::{symbols['copy_both']}(value), 12);
    llmlang_native::{symbols['write']}(&mut value);
    assert_eq!(llmlang_native::{symbols['inspect']}(&value), 32);
    assert_eq!(std::mem::size_of_val(&value), 16);
    assert_eq!(std::mem::align_of_val(&value), 8);
    for (stop, result, events) in [(0, 4579, 1234), (2, -2, 1), (3, -3, 12)] {{
        let mut trace = llmlang_native::Record_{ids['linear']} {{ first: 0 }};
        assert_eq!(llmlang_native::{symbols['initialize_parents']}(&mut trace, stop), result);
        assert_eq!(trace.first, events);
    }}
}}
""")
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                            f"llmlang_native={built['artifact']}", "-o", harness, source],
                           check=True, timeout=30)
            subprocess.run([harness], check=True, timeout=10)

        consumer = fresh.call("create_package", {"name": "record_client", "language_version": edition})
        edits = fresh.call("apply_change_set", apply_request(consumer["workspace_id"], 0, "client", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "pin_dependency", "name": owner, "version": imported["version"],
             "expected_version": None},
            plain,
            function("main", "() -> ExitStatus", """{
                let value = record_values::make();
                let mut other = record::record_values::Pair { first: 3, second: 2 };
                other.first = value.first;
                if record_values::inspect(&value) == record_values::inspect(&other) { 0 } else { 1 }
            }"""),
            *export("main"),
        ]))
        safe = fresh.call("commit_workspace", scope(edits))
        subprocess.run([build(fresh, safe["snapshot_id"])["artifact"]], check=True, timeout=10)

    for label, signature, body, message in [
        ("move", f"(value: {linear}) -> I64", "{ let moved = value; moved.first + value.first }", "moved value"),
        ("mutate", f"(value: {borrow(pair, 'shared')}) -> Unit", "{ value.first = 3; }", "behind a `&` reference"),
        ("initialization", "() -> I64",
         "{ let value: record::record_values::Pair; value.first }", "isn't initialized"),
        ("lifetime", "() -> I64", """{
            let view = { let value = record::record_values::Pair { first: 1, second: 2 }; &value };
            view.first
        }""", "does not live long enough"),
    ]:
        revised = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
        edits = client.call("apply_change_set", apply_request(revised["workspace_id"], revised["revision"], label, [
            {"op": "set_version", "version": label, "expected_version": "1"},
            plain, function("bad", signature, body), *export("bad"),
        ]))
        invalid = client.call("commit_workspace", scope(edits))
        rejected = client.call("build_package", {"snapshot_id": invalid["snapshot_id"], "target": "linux-x86_64"},
                               succeeds=False)
        assert message in rejected["message"], rejected


def check_c_exports(client, executable, root):
    workspace = client.call("create_package", {
        "name": "c_interface", "language_version": "2.5.8.1.1",
    })
    workspace_id = workspace["workspace_id"]
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    interface = {"op": "put_interface", "id": "api", "name": "twice", "public_contract": local("plain")}
    export = {"op": "put_export", "interface": local("api"),
              "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_twice"}}
    bind = {"op": "bind", "interface": local("api"), "implementation": local("twice"),
            "expected_implementation": None}
    provider = {"op": "put_function", "id": "twice", "signature": "(value: I64) -> I64",
                "canonical_body": "{ return value + value; }", "provided_contract": local("plain")}
    pointer_api = local("pointer_api")
    pointer_export = {"op": "put_export", "interface": pointer_api, "declaration": {
        "abi": "linux-x86_64-sysv", "symbol": "llmlang_c_increment",
        "signature": {"parameters": ["int_ptr"], "result": "int"},
    }}
    sum_api = local("sum_api")
    sum_interface = {**interface, "id": "sum_api", "name": "sum_sizes"}
    sum_binding = {**bind, "interface": sum_api, "implementation": local("sum_sizes")}
    sum_provider = {**provider, "id": "sum_sizes", "signature": "(base: U64, count: U64) -> U64",
                    "canonical_body": "{ return base + count; }"}
    sum_export = {"op": "put_export", "interface": sum_api, "declaration": {
        "abi": "linux-x86_64-sysv", "symbol": "llmlang_c_sum_sizes",
        "signature": {"parameters": [{"name": "base", "alias": "size_t"},
                                     {"name": "size_t", "alias": "size_t"}], "result": "size_t"},
    }}
    shadowing_sum = {**sum_export, "declaration": {**sum_export["declaration"], "signature": {
        "parameters": [{"name": "size_t", "alias": "size_t"}, "size_t"], "result": "size_t",
    }}}
    shadowing_pointer = {**export, "declaration": {**export["declaration"], "signature": {
        "parameters": [{"name": "int32_t", "alias": "int"}, None], "result": "int",
    }}}
    pointer_provider = {**provider, "signature": "(value: I32, p: CConstPtr<I32>) -> I32",
                        "canonical_body": "{ unsafe { value + *p } }"}
    version = {"op": "set_version", "version": "1", "expected_version": None}
    for name, changes, message in [
        ("async", [export, bind, {**provider, "signature": "async " + provider["signature"]}],
         "ordinary synchronous signature"),
        ("unsupported", [export, bind, {**provider, "signature": "() -> F64", "canonical_body": "{ 1.0 }"}],
         "no supported C export representation"),
        ("size-typedef-shadow", [sum_interface, sum_binding, sum_provider, shadowing_sum],
         'C export parameter "size_t" shadows a typedef used by a later parameter'),
        ("pointer-typedef-shadow", [shadowing_pointer, bind, pointer_provider],
         'C export parameter "int32_t" shadows a typedef used by a later parameter'),
        ("abi", [{**export, "declaration": {**export["declaration"], "abi": "win64"}}],
         "unsupported C export ABI"),
        ("removed-inline-field", [{**interface, "c_export": export["declaration"]}],
         "unknown field `c_export`"),
    ]:
        error = client.call("apply_change_set", apply_request(workspace_id, 0, name,
                            [version, plain, interface, *changes]),
                            succeeds=False)
        assert message in error["message"], error
    applied = client.call("apply_change_set", apply_request(workspace_id, 0, "C", [
        version, plain, interface, export, bind, provider,
        sum_interface, sum_binding, sum_provider, sum_export,
        {"op": "put_function", "id": "increment", "signature": "unsafe (value: CMutPtr<I32>) -> I32",
         "canonical_body": "{ unsafe { *value + 1i32 } }", "provided_contract": local("plain")},
        {**interface, "id": "pointer_api", "name": "increment"},
        {**bind, "interface": pointer_api, "implementation": local("increment")},
        pointer_export,
        implementation("other", constant(19), local("plain")),
        {"op": "put_interface", "id": "other_api", "name": "other", "public_contract": local("plain")},
        {**bind, "interface": local("other_api"), "implementation": local("other")},
    ]))
    verification = client.call("verify_workspace", scope(applied))["report"]
    assert verification["ok"], verification
    boundaries = verification["report"]["primitive_boundaries"]
    assert any(row["primitive"] == "unsafe_source" and row["status"] == "ASSUMED"
               for row in boundaries), boundaries
    committed = client.call("commit_workspace", scope(applied))
    package = Path(committed["package_path"])
    before = {path.name: path.read_bytes() for path in package.iterdir() if path.is_file()}
    with server(executable, root) as fresh:
        loaded = fresh.call("import_package", {"path": str(package)})
        assert loaded["snapshot_id"] == committed["snapshot_id"]
        for optimize in (False, True):
            level = "O3" if optimize else "O0"
            artifact = fresh.call("build_package", {
                "snapshot_id": loaded["snapshot_id"], "target": "linux-x86_64",
                "artifact_kind": "c_shared", "optimize": optimize,
            })
            assert artifact["exports"] == {
                "c_interface.twice": "llmlang_c_twice",
                "c_interface.increment": "llmlang_c_increment",
                "c_interface.sum_sizes": "llmlang_c_sum_sizes",
            }, artifact
            library = Path(artifact["artifact"])
            header = Path(artifact["header"])
            symbols = subprocess.check_output(["readelf", "--dyn-syms", "--wide", library], text=True)
            assert {"llmlang_c_twice", "llmlang_c_increment", "llmlang_c_sum_sizes"} == set(
                re.findall(r"\bllmlang_c_\w+", symbols)
            ), symbols
            assert "llmlang_c_sum_sizes(size_t base, size_t size_t);" in header.read_text()
            flags = subprocess.check_output(["readelf", "--dynamic", "--wide", library], text=True)
            assert "(NEEDED)" in flags and "TEXTREL" not in flags
            consumer = root / "c-consumer.c"
            consumer.write_text("""\
#include <assert.h>
#include <limits.h>
#include <string.h>
#include <sys/resource.h>

int main(int argc, char **argv)
{
    int value = 41;
    assert(llmlang_c_twice(INT64_C(21)) == INT64_C(42));
    assert(llmlang_c_increment(&value) == 42);
    size_t (*sum_sizes)(size_t, size_t) = llmlang_c_sum_sizes;
    assert(sum_sizes(21, 22) == 43);
    if (argc == 1)
        return 0;

    struct rlimit no_core = {0, 0};
    assert(setrlimit(RLIMIT_CORE, &no_core) == 0);
    if (strcmp(argv[1], "checked-overflow") == 0)
        return llmlang_c_twice(INT64_MAX) == 0;
    if (strcmp(argv[1], "native-overflow") == 0) {
        value = INT_MAX;
        return llmlang_c_increment(&value) == 0;
    }
    return 3;
}
""")
            program = root / f"c-consumer-{level}"
            with run_timing.step("compiler", f"cc-c-exports-{level}"):
                subprocess.run([
                    "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-{level}",
                    "-include", header, consumer, library, "-o", program,
                ], check=True, timeout=30)
            with run_timing.step("command", f"run-c-exports-{level}"):
                subprocess.run([program], check=True, timeout=10)
                for failure in ("checked-overflow", "native-overflow"):
                    failed = subprocess.run([program, failure], capture_output=True, timeout=10)
                    assert failed.returncode == -signal.SIGABRT and not failed.stdout, failed
                    assert (b"attempt to add with overflow" in failed.stderr) == (failure == "native-overflow"), failed
            loader = root / "c-loader.c"
            loader.write_text("""
#include <assert.h>
#include <dlfcn.h>
#include <stdint.h>
int main(int argc, char **argv) {
    assert(argc == 2);
    void *library = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(library);
    int64_t (*twice)(int64_t) = (int64_t (*)(int64_t))dlsym(library, "llmlang_c_twice");
    assert(twice && twice(INT64_C(-21)) == INT64_C(-42));
    assert(!dlsym(library, "llmlang_c_unknown"));
    assert(dlclose(library) == 0);
}
""")
            program = root / f"c-loader-{level}"
            with run_timing.step("compiler", f"cc-c-exports-loader-{level}"):
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-{level}", loader,
                                "-ldl", "-o", program], check=True, timeout=30)
            with run_timing.step("command", f"run-c-exports-loader-{level}"):
                subprocess.run([program, library], check=True, timeout=10)
    assert before == {path.name: path.read_bytes() for path in package.iterdir() if path.is_file()}


def check_c_aggregate_exports(client, executable, root):
    workspace = client.call("create_package", {"name": "c_records", "language_version": "2.5.8.1.1"})
    workspace_id = workspace["workspace_id"]

    def declaration(id, name, fields, policy="copyable"):
        return [
            {"op": "put_structure", "id": id, "name": f"c_records.{name}", "fields": fields, "parents": [],
             "copy_policy": policy},
            {"op": "bind_structure", "name": f"c_records.{name}", "structure": local(id),
             "expected_structure": None},
        ]

    def field(name, type):
        return {"name": name, "type": type}

    def export(name, signature, body, c_signature=None):
        abi = {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_{name}"}
        if c_signature is not None:
            abi["signature"] = c_signature
        return [
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": local("plain")},
            {"op": "put_interface", "id": f"{name}_api", "name": name, "public_contract": local("plain")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
            {"op": "put_export", "interface": local(f"{name}_api"), "declaration": abi},
        ]

    version = {"op": "set_version", "version": "1", "expected_version": None}
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    mixed = "Structure<c_records.Mixed>"
    packet = "Structure<c_records.Packet>"
    rejected = client.call("apply_change_set", apply_request(workspace_id, 0, "affine", [
        version, plain, *declaration("owned", "Owned", [field("value", "I64")], policy="forbidden"),
        *declaration("box", "Box", [field("inner", {"struct_impl_hash": local("owned")})],
                     policy="forbidden"),
        *export("identity", "(input: Structure<c_records.Box>) -> Structure<c_records.Box>", "{ input }"),
    ]), succeeds=False)
    assert "requires copy policy copyable" in rejected["message"], rejected
    for label, alias, message in [
        ("parameter-type", {"parameters": ["int"], "result": None}, "requires LLMLang I32"),
        ("result-sign", {"parameters": [None], "result": "ssize_t"}, "requires LLMLang I64"),
        ("arity", {"parameters": [], "result": None}, "parameter count does not match"),
    ]:
        rejected = client.call("apply_change_set", apply_request(workspace_id, 0, label, [
            version, plain, *export("wrong", "(input: U64) -> U64", "{ return input; }", alias),
        ]), succeeds=False)
        assert message in rejected["message"], rejected

    aliases = [("fd", "int", "I32"), ("count", "size_t", "U64"), ("result", "ssize_t", "I64")]
    alias_exports = [operation for name, spelling, kind in aliases for operation in
                     export(name, f"(input: {kind}) -> {kind}", "{ return input; }",
                            {"parameters": [spelling], "result": spelling})]
    applied = client.call("apply_change_set", apply_request(workspace_id, 0, "C-aggregates", [
        version, plain,
        *alias_exports,
        *declaration("mixed", "Mixed", [field("weight", "F64"), field("count", "I64")]),
        *declaration("packet", "Packet", [
            field("pair", {"struct_impl_hash": local("mixed")}), field("tag", "U8"),
        ]),
        *export("amend", f"(input: {mixed}, delta: I64) -> {mixed}", """{
            record::c_records::Mixed { weight: input.weight * 2.0, count: input.count + delta }
        }"""),
        *export("retag", f"(input: {packet}, tag: U8) -> {packet}", """{
            record::c_records::Packet { pair: input.pair, tag: tag }
        }"""),
    ]))
    committed = client.call("commit_workspace", scope(applied))
    package = Path(committed["package_path"])
    snapshot_bytes = {path.name: path.read_bytes() for path in package.iterdir() if path.is_file()}
    ids = applied["identities"]
    mix_tag = f"llmlang_record_{ids['mixed']}"
    packet_tag = f"llmlang_record_{ids['packet']}"
    with server(executable, root) as fresh:
        loaded = fresh.call("import_package", {"path": str(package)})
        assert loaded["snapshot_id"] == committed["snapshot_id"]
        for optimized in (False, True):
            artifact = fresh.call("build_package", {
                "snapshot_id": loaded["snapshot_id"], "target": "linux-x86_64",
                "artifact_kind": "c_shared", "optimize": optimized,
            })
            assert artifact["exports"] == {f"c_records.{name}": f"llmlang_c_{name}"
                                           for name in ("amend", "retag", "fd", "count", "result")}
            header = Path(artifact["header"])
            library = Path(artifact["artifact"])
            symbols = subprocess.check_output(["readelf", "--dyn-syms", "--wide", library], text=True)
            assert set(artifact["exports"].values()) == set(re.findall(r"\bllmlang_c_\w+", symbols)), symbols
            packed = subprocess.run(
                ["cc", "-std=c17", "-x", "c", "-fsyntax-only", "-I", header.parent, "-"],
                input=f'#pragma pack(push, 1)\n#include "{header.name}"\n#pragma pack(pop)\n',
                text=True, capture_output=True, timeout=30,
            )
            assert packed.returncode != 0 and "layout mismatch" in packed.stderr, packed
            source = root / "c-record-consumer.c"
            source.write_text(f"""
#include "{header.name}"
#include "{header.name}"
#include <assert.h>
#include <dlfcn.h>
typedef struct {mix_tag} mixed;
typedef struct {packet_tag} packet;
_Static_assert(sizeof(mixed) == 16 && _Alignof(mixed) == 8, "mixed layout");
_Static_assert(offsetof(mixed, llmlang_field_count) == 8, "mixed count");
_Static_assert(sizeof(packet) == 24 && _Alignof(packet) == 8, "packet layout");
_Static_assert(offsetof(packet, llmlang_field_tag) == 16, "packet tag");
_Static_assert(sizeof(packet[2]) == 48, "packet stride");

int main(int argc, char **argv) {{
    assert(argc == 2);
    int (*fd)(int) = llmlang_c_fd;
    size_t (*count)(size_t) = llmlang_c_count;
    ssize_t (*result_value)(ssize_t) = llmlang_c_result;
    assert(fd(-1900000000) == -1900000000);
    assert(count(SIZE_MAX) == SIZE_MAX);
    assert(result_value(-INT64_C(4000000007)) == -INT64_C(4000000007));
    mixed input = {{ .llmlang_field_weight = 2.25, .llmlang_field_count = INT64_C(-47) }};
    mixed result = llmlang_c_amend(input, INT64_C(100));
    assert(result.llmlang_field_weight == 4.5 && result.llmlang_field_count == 53);
    packet original = {{ .llmlang_field_pair = input, .llmlang_field_tag = UINT8_C(7) }};
    packet first = llmlang_c_retag(original, UINT8_C(253));
    assert(first.llmlang_field_tag == 253);
    assert(first.llmlang_field_pair.llmlang_field_weight == 2.25);
    assert(first.llmlang_field_pair.llmlang_field_count == -47);
    void *handle = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(handle);
    packet (*retag)(packet, uint8_t) = (packet (*)(packet, uint8_t))dlsym(handle, "llmlang_c_retag");
    assert(retag);
    packet dynamic = retag(original, UINT8_C(251));
    assert(dynamic.llmlang_field_tag == 251);
    assert(dynamic.llmlang_field_pair.llmlang_field_count == -47);
    assert(dynamic.llmlang_field_pair.llmlang_field_weight == 2.25);
    assert(dlclose(handle) == 0);
}}
""")
            program = root / "c-record-consumer"
            subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror",
                            "-O2" if optimized else "-O0", "-I", header.parent,
                            source, library, "-ldl", "-o", program], check=True, timeout=30)
            subprocess.run([program, library], check=True, timeout=10)
    assert snapshot_bytes == {path.name: path.read_bytes() for path in package.iterdir() if path.is_file()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--suite", choices=["all", *SUITE_GROUPS], default="all")
    args = parser.parse_args()
    group = exercise if args.suite == "all" else SUITE_GROUPS[args.suite]
    label = "mcp-e2e" if args.suite == "all" else f"mcp-e2e-{args.suite}"
    with run_timing.run(label), tempfile.TemporaryDirectory(prefix="llmlang-mcp-e2e-") as directory:
        root = Path(directory) / "suite"
        root.mkdir(mode=0o700)
        try:
            group(args.executable.resolve(), root)
            print(f"MCP checks passed: {args.suite}")
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()
