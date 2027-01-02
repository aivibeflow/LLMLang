"""Observe ordinary mixed-state Alethe admission, refusal and cold package replay."""

import argparse
from base64 import b64decode
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import runpy
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN_PATH = HERE / "protocol.json"
PLAN = json.loads(PLAN_PATH.read_bytes())
BODY_PATH = HERE / "bodies.json"
BODIES = {name: row["canonicalBody"] for name, row in json.loads(BODY_PATH.read_bytes()).items()}
PROOF = HERE / "candidate.alethe"
TESTS = "draft/build/server/tests"
PROXY = "research/formal-verification/RT-07/ALETHE-CONSTRUCTION-PREMISES-01/checker-proxy.py"
SEQUENCE_RUNNER = "research/formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01/check.py"
ACTUAL_PINS = "research/formal-verification/RT-33/SMT-EXTERNAL-CERTIFICATE-CACHE-01/evidence.json"
FORMAT = "alethe/carcara-qf-lia-v1"
PACKAGE = "mixed_state"
TYPE = PACKAGE + ".Entry"
RULE_FIELDS = ("amount", "armed", "confirmed")
LEAN_SHA = "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def key(profile, query):
    raw = json.dumps(["llmlang-certificate-query/v1", FORMAT, profile, query], separators=(",", ":"))
    return sha256(raw.encode()).hexdigest()


def field(name):
    return {"op": "field", "role": "self", "state": "current", "path": [name]}


def binary(operator, left, right):
    return {"op": "binary", "operator": operator, "left": left, "right": right}


def numeric(label):
    return "I8" if label == "signed_amount" else "U8"


def author(client, label):
    from associated_operations_target import EDITION, PLAIN, function, publish_as, version
    from mcp_e2e import apply_request, local

    amount = numeric(label)
    fields = [{"name": name, "type": kind} for name, kind in zip(RULE_FIELDS, (amount, "Bool", "Bool"), strict=True)]
    predicate = binary("and", binary("eq", field("armed"), field("confirmed")),
                       binary("ge", field("amount"), {"op": "int", "value": 0}))
    rule = {"op": "put_state_contract", "id": "entry_rules", "kind": "structure",
            "state_signature": {"compatibility": "static", "roles": [{"name": "self", "shape": {"fields": [
                {"path": [row["name"]], "type": row["type"]} for row in fields
            ]}}]}, "rules": [{"kind": "invariant", "check_boundary": "operation_exit", "predicate": predicate}]}
    current = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    return client.call("apply_change_set", apply_request(current["workspace_id"], 0, label, [
        version(label.replace("_", "-")), PLAIN, rule,
        {"op": "put_structure", "id": "entry", "name": TYPE, "copy_policy": "copyable", "parents": [],
         "fields": fields, "contract_hash": local("entry_rules")},
        {"op": "bind_structure", "name": TYPE, "structure": local("entry"), "expected_structure": None},
        function("make", f"(amount: {amount}, flag: Bool, spare: Bool) -> Structure<{TYPE}>", BODIES[label]),
        *publish_as("make"),
    ]))


def query_mapping(types, bindings):
    """Project the fixed stored field roles and named parameters to the entire canonical wire."""
    variables = {name: f"arg_{index}" for index, name in enumerate(sorted(types))}
    amount_type = types["amount"]
    assert amount_type in ("U8", "I8")
    lo, hi = ("0", "255") if amount_type == "U8" else ("(- 128)", "127")
    guard = f"(= {variables[bindings['armed']]} {variables[bindings['confirmed']]})"
    amount = f"(>= {variables[bindings['amount']]} 0)"
    query = ("(set-logic QF_LIA)\n(declare-const arg_0 Int)\n"
             f"(assert (>= arg_0 {lo}))\n(assert (<= arg_0 {hi}))\n"
             "(declare-const arg_1 Bool)\n(declare-const arg_2 Bool)\n"
             f"(assert (not (and {guard} {amount})))\n(check-sat)\n(exit)\n")
    return query


def inspect(client, workspace, label):
    """Read exact record field bindings, typed parameter kinds and the stored invariant."""
    ids = workspace["identities"]
    snapshot = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})
    tables = snapshot["tables"]
    source = tables["functions"][ids["make"]]
    body = source["canonicalBody"]
    sig = tables["function_signatures"][source["functionSignatureHash"]]
    content = sig["functionSignatureContent"]
    expected_head = f"(amount: {numeric(label)}, flag: Bool, spare: Bool) -> "
    assert content.startswith(expected_head) and ids["entry"] in content
    types = dict(re.findall(r"(amount|flag|spare)\s*:\s*(I8|U8|Bool)", content))
    assert types == {"amount": numeric(label), "flag": "Bool", "spare": "Bool"}, types
    record = tables["structures"][ids["entry"]]
    expected_kinds = {"amount": numeric(label), "armed": "Bool", "confirmed": "Bool"}
    assert {row["name"]: row["kind"]["scalar"] for row in record["canonicalDeclaration"]["fields"]} == expected_kinds
    stored = tables["contracts"][ids["entry_rules"]]
    role, = stored["stateSignature"]["roles"]
    assert role["name"] == "self"
    assert {r["path"][0]: r["kind"]["scalar"] for r in role["shape"]["view"]["fields"]} == expected_kinds
    assert record["contractHash"] == ids["entry_rules"]
    rule, = [item for item in tables["contract_rules"].values() if item["contractHash"] == ids["entry_rules"]]
    assert rule["kind"] == "invariant" and rule["checkBoundary"] == "operation_exit"
    predicate = rule["predicate"]["state"]["binary"]
    left, right = predicate["left"]["binary"], predicate["right"]["binary"]
    assert predicate["operator"] == "and" and left["operator"] == "eq" and right["operator"] == "ge"
    paths = (left["left"]["field"], left["right"]["field"], right["left"]["field"])
    assert [(node["role"], node["state"], node["path"]) for node in paths] == [
        ("self", "current", [name]) for name in ("armed", "confirmed", "amount")]
    assert right["right"] == {"integer": "0"}
    match = re.fullmatch(r"\{\s*Record_" + ids["entry"]
                         + r"\s*\{\s*amount\s*:\s*(.*?)\s*,\s*armed\s*:\s*(\w+)\s*,"
                           r"\s*confirmed\s*:\s*(\w+)\s*,?\s*\}\s*\}", body)
    assert match, body
    mapping = dict(zip(RULE_FIELDS, match.groups(), strict=True))
    assert mapping["armed"] == "flag"
    assert mapping["confirmed"] == ("spare" if label == "different_bool" else "flag")
    assert mapping["amount"] == ("amount + 0u8" if label == "computed_amount" else "amount")
    semantic = snapshot["manifest"]
    profile = [semantic["language_version"], semantic["language_component_registry_digest"]]
    return {"source": body, "signature": content, "ids": ids, "parameters": types, "bindings": mapping,
            "typed_view": role, "rule": rule, "profile": profile,
            "query": None if label == "computed_amount" else query_mapping(types, mapping)}


def offsets(directory):
    return {path: path.stat().st_size for path in directory.iterdir()}


def check_case(client, label, logs, new_wires, *, supplied=False):
    from mcp_e2e import scope

    work = author(client, label)
    subject = inspect(client, work, label)
    previous = offsets(logs)
    preview = client.call("verify_workspace", scope(work))
    report = preview["report"]["report"]
    implementation = subject["ids"]["make"]
    rows = [row for row in report.get("state_construction_checks", []) if row["implementation_hash"] == implementation]
    captured = new_wires(logs, previous)
    query = subject["query"]
    if query is None:
        assert report["status"] == "UNSUPPORTED" and not rows, report
        assert not any("(declare-const arg_0 Int)" in wire for wire in captured)
    else:
        row, = rows
        assert row["struct_impl_hash"] == subject["ids"]["entry"]
        assert row["contract_hash"] == subject["ids"]["entry_rules"] and row["rule_hash"] == subject["rule"]["ruleHash"]
        assert row["certificate_query_digest"] == key(subject["profile"], query)
        should_verify = label == "reference"
        assert row["status"] == ("VERIFIED" if should_verify else "REJECTED"), row
        if row["solver_check"]:
            assert query.removeprefix("(set-logic QF_LIA)\n").removesuffix("(check-sat)\n(exit)\n") in captured
        if not should_verify:
            witness = row["arguments"]
            derived = {field: witness[parameter] for field, parameter in subject["bindings"].items()}
            assert derived == row["state"]
            assert type(derived["amount"]) is int and type(derived["armed"]) is type(derived["confirmed"]) is bool
            amount_ok = derived["amount"] >= 0
            boolean_ok = derived["armed"] == derived["confirmed"]
            assert (boolean_ok, amount_ok) == ((False, True) if label == "different_bool" else (True, False))
            assert not row.get("checked_certificate") and row["solver_check"]
        if supplied:
            assert row["certificate_evidence"]["source"] == "replayed" and not row["solver_check"]
            assert b64decode(row["checked_certificate"]["payload"], validate=True) == PROOF.read_bytes()
    allowed = label == "reference"
    assert preview["report"]["ok"] == allowed
    commit = client.call("commit_workspace", scope(work), succeeds=allowed)
    assert allowed or commit["code"] == "VerificationFailed"
    return {"subject": subject, "checks": rows, "solver_assertions": captured, "report": report["status"],
            "gate": "published" if allowed else commit["code"]}, commit


def cold(client, published, earlier, logs, new_wires):
    """Match the ordinary cold replay to its exact persisted construction obligation."""
    from mcp_e2e import published_verification_runs, scope

    assert not (client.state_dir / "proof-cache").exists()
    imported = client.call("import_package", {"path": published["package_path"]})
    assert imported["snapshot_id"] == published["snapshot_id"]
    workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    previous = offsets(logs)
    checked = client.call("verify_workspace", scope(workspace))
    assert checked["report"]["ok"]
    target = earlier["subject"]
    row, = [row for row in checked["report"]["report"]["state_construction_checks"]
            if row["implementation_hash"] == target["ids"]["make"]]
    history = row["verification_run_reuse"]
    assert history["source"] == "package" and history["certificate_rechecked"] and history["solver_check_avoided"]
    assert row["certificate_query_digest"] == key(target["profile"], target["query"])
    assert not row["solver_check"]
    certificate, scope = next((run["certificate"], ob) for run, ob in published_verification_runs(published["package_path"])
                              if run["runId"] == history["run_id"] and ob["obligationHash"] == history["obligation_hash"])
    assert scope["kind"] == "structure_contract_check" and scope["callerImplHash"] == target["ids"]["make"]
    assert scope["structImplHash"] == target["ids"]["entry"]
    assert certificate == row["checked_certificate"] == earlier["checks"][0]["checked_certificate"]
    after = new_wires(logs, previous)
    assert not any("(declare-const arg_0 Int)" in wire for wire in after)
    return {"status": row["status"], "source": history["source"], "certificate": certificate,
            "certificate_rechecked": history["certificate_rechecked"], "solver_check": row["solver_check"],
            "scope": scope, "query_digest": row["certificate_query_digest"], "solver_assertions": after}


def captured(log):
    return [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []


def kernel(lean):
    claims = ("mixed", "lowerNeeded", "booleanCopyNeeded")
    assert digest(lean) == LEAN_SHA
    version = subprocess.check_output([lean, "--version"], text=True).strip()
    assert "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9" in version
    subject = HERE / "Relation.lean"
    output = subprocess.run([lean, "-DwarningAsError=true", subject], check=True, text=True, capture_output=True, timeout=20)
    expected = [f"'{claim}' does not depend on any axioms" for claim in claims]
    assert output.stdout.splitlines() == expected and not output.stderr
    return {"lean_sha256": digest(lean), "source_sha256": digest(subject), "version": version, "axiom_output": expected}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "z3", "cvc5", "carcara", "lean"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    paths = (PROXY, SEQUENCE_RUNNER, ACTUAL_PINS, f"{TESTS}/mcp_e2e.py", f"{TESTS}/associated_operations_target.py",
             f"{TESTS}/package_certificates_target.py", "draft/src/server/state_solver.rs", "draft/src/server/state_verification.rs",
             "draft/src/server/proof_certificates.rs", "draft/src/server/verification_runs.rs")
    sources = {}
    for path in paths:
        exact = subprocess.check_output(["git", "-C", args.checkout, "show", f'{PLAN["baseline"]}:{path}'])
        assert exact == (args.checkout / path).read_bytes()
        sources[path] = sha256(exact).hexdigest()
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", PLAN["server_source"],
                                       PLAN["baseline"], "--", "draft/src/server", "draft/src/library",
                                       "draft/build/server/Cargo.lock"])
    tools = {name: digest(getattr(args, name)) for name in ("server", "z3", "cvc5", "carcara")}
    assert tools == json.loads((args.checkout / ACTUAL_PINS).read_bytes())["tools_sha256"]
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    from package_certificates_target import traced_z3

    new_wires = runpy.run_path(str(args.checkout / SEQUENCE_RUNNER))["new_wires"]
    with TemporaryDirectory(prefix="rt07-mixed-alethe-") as directory:
        root = Path(directory)
        check_proxy = root / "carcara"
        check_proxy.write_text("#!/bin/sh\nexec " + shlex.join((sys.executable, str(args.checkout / PROXY))) + ' "$@"\n')
        check_proxy.chmod(0o700)
        environment = {"Z3": str(args.z3), "LLMLANG_CERTIFICATE_CARCARA": str(check_proxy),
                       "AL_POINTS_CARCARA": str(args.carcara), "LC_ALL": "C"}
        log_auto, log_fixed, log_cold = (root / name for name in ("automatic.jsonl", "supplied.jsonl", "cold.jsonl"))
        missing = root / "no-producer"
        try:
            with patch.dict(os.environ, environment):
                z3_proxy, z3_logs = traced_z3(root)
                with patch.dict(os.environ, Z3=str(z3_proxy), LLMLANG_CERTIFICATE_CVC5=str(args.cvc5),
                                AL_POINTS_OBSERVATIONS=str(log_auto)), server(args.server, root / "auto") as client:
                    automatic, _ = check_case(client, "reference", z3_logs, new_wires)
                fixed = root / "fixed"
                exact = automatic["subject"]
                candidate = fixed / "proof-cache" / "certificates" / key(exact["profile"], exact["query"])
                candidate.parent.mkdir(parents=True)
                candidate.write_bytes(PROOF.read_bytes())
                with patch.dict(os.environ, Z3=str(z3_proxy), LLMLANG_CERTIFICATE_CVC5=str(missing),
                                AL_POINTS_OBSERVATIONS=str(log_fixed)), server(args.server, fixed) as client:
                    positive, published = check_case(client, "reference", z3_logs, new_wires, supplied=True)
                    controls = {label: check_case(client, label, z3_logs, new_wires)[0] for label in BODIES
                                if label != "reference"}
                with patch.dict(os.environ, Z3=str(z3_proxy), LLMLANG_CERTIFICATE_CVC5=str(missing),
                                AL_POINTS_OBSERVATIONS=str(log_cold)), server(args.server, root / "cold") as client:
                    restored = cold(client, published, positive, z3_logs, new_wires)
        finally:
            shutdown_suite_daemons()
        calls = {"automatic": captured(log_auto), "supplied": captured(log_fixed), "cold": captured(log_cold)}
    assert automatic["subject"] == positive["subject"]
    assert calls["automatic"] and all(row["wire"] == exact["query"] for row in calls["automatic"]), (calls, automatic["checks"])
    assert all(row["stdout"] == "valid" and row["wire"] == exact["query"] and
               row["proof_sha256"] == digest(PROOF) for row in calls["supplied"] + calls["cold"])
    assert calls["supplied"] and len(calls["cold"]) == 1
    print(json.dumps({"baseline": PLAN["baseline"], "sources": sources, "tools": tools,
                      "python": platform.python_version(), "host": [platform.machine(), platform.release()],
                      "protocol_sha256": digest(PLAN_PATH), "runner_sha256": digest(Path(__file__)),
                      "bodies_sha256": digest(BODY_PATH), "proof_sha256": digest(PROOF), "kernel": kernel(args.lean),
                      "automatic": automatic, "supplied": positive, "ordinary_controls": controls,
                      "cold": restored, "checker_calls": calls}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
