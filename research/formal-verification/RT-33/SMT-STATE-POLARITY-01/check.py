"""Reproduce ordinary state construction proof and countermodel scope."""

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
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_bytes())
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, published_verification_runs, scope, server
from mcp_e2e import shutdown_suite_daemons, stop_suite_daemon
from package_certificates_target import traced_z3
from state_mutation_target import binary, field

RT = HERE.parent
OBSERVER = RT / "SMT-EXTERNAL-CERTIFICATE-CACHE-01/checker-proxy.py"
new_wires = runpy.run_path(str(RT / "SMT-FIRST-BYTE-COMBINATION-01/check.py"))["new_wires"]
PACKAGE = "polarity_scope"
NAME = PACKAGE + ".State"
SIGNATURE = "(amount: U64, threshold: U64)"
FORMAT = "alethe/carcara-qf-lia-v1"
FIELDS = ("balance", "floor")
MAX = (1 << 64) - 1


def author(client, label):
    """Submit a complete typed constructor through the normal authoring operations."""
    predicate = binary("ge", field("balance"), field("floor"))
    if label == "negated_rule":
        predicate = {"op": "not", "operand": predicate}
    draft = client.call("create_package", {"name": PACKAGE, "language_version": "2.5.8.1.1"})
    return client.call("apply_change_set", apply_request(draft["workspace_id"], draft["revision"], label, [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_state_contract", "id": "invariant", "kind": "structure",
         "state_signature": {"compatibility": "static", "roles": [{"name": "self", "shape": {
             "fields": [{"path": [name], "type": "U64"} for name in FIELDS]}}]},
         "rules": [{"kind": "invariant", "check_boundary": "operation_exit", "predicate": predicate}]},
        {"op": "put_structure", "id": "state", "name": NAME, "parents": [], "copy_policy": "copyable",
         "fields": [{"name": name, "type": "U64"} for name in FIELDS],
         "contract_hash": local("invariant")},
        {"op": "bind_structure", "name": NAME, "structure": local("state"), "expected_structure": None},
        {"op": "put_function", "id": "make", "signature": f"{SIGNATURE} -> Structure<{NAME}>",
         "canonical_body": PLAN["arms"][label]["canonicalBody"], "provided_contract": local("plain")},
        {"op": "put_interface", "id": "api", "name": "make", "public_contract": local("plain")},
        {"op": "bind", "interface": local("api"), "implementation": local("make"), "expected_implementation": None},
    ]))


def inspect(client, work, label):
    """Decode the narrow stored source, typed field roles, and rule before querying."""
    ids = work["identities"]
    snapshot = client.call("inspect_spg", {"workspace_id": work["workspace_id"]})
    tables = snapshot["tables"]
    function = tables["functions"][ids["make"]]
    body = function["canonicalBody"]
    signature = tables["function_signatures"][function["functionSignatureHash"]]["functionSignatureContent"]
    assert signature.startswith(SIGNATURE + " -> ") and ids["state"] in signature
    pattern = (r"\{\s*Record_" + ids["state"]
               + r"\s*\{\s*balance\s*:\s*(amount)\s*,\s*floor\s*:\s*(0u64|threshold)\s*,?\s*\}\s*\}")
    match = re.fullmatch(pattern, body)
    assert match, body
    assert match[2] == ("threshold" if label == "changed_field" else "0u64")
    structure = tables["structures"][ids["state"]]
    assert structure["contractHash"] == ids["invariant"]
    expected = {name: "U64" for name in FIELDS}
    assert {row["name"]: row["kind"]["scalar"] for row in structure["canonicalDeclaration"]["fields"]} == expected
    contract = tables["contracts"][ids["invariant"]]
    role, = contract["stateSignature"]["roles"]
    assert role["name"] == "self"
    assert {row["path"][0]: row["kind"]["scalar"] for row in role["shape"]["view"]["fields"]} == expected
    rule, = [row for row in tables["contract_rules"].values() if row["contractHash"] == ids["invariant"]]
    assert (rule["kind"], rule["checkBoundary"]) == ("invariant", "operation_exit")
    state = rule["predicate"]["state"]
    negated = "negate" in state
    assert negated == (label == "negated_rule"), rule
    if negated:
        state = state["negate"]
    comparison = state["binary"]
    assert comparison["operator"] == "ge"
    for side, name in zip(("left", "right"), FIELDS, strict=True):
        item = comparison[side]["field"]
        assert (item["role"], item["state"], item["path"]) == ("self", "current", [name])
    profile = [snapshot["manifest"][name] for name in ("language_version", "language_component_registry_digest")]
    bindings = dict(zip(FIELDS, match.groups(), strict=True))
    return {"ids": ids, "body": body, "signature": signature, "role": role, "rule": rule,
            "bindings": bindings, "negated": negated, "profile": profile}


def query_for(subject):
    """Independently project the decoded shape and source to canonical SMT-LIB."""
    symbols = {"amount": "arg_0", "threshold": "arg_1", "0u64": "0"}
    left, right = [symbols[subject["bindings"][name]] for name in FIELDS]
    goal = f"(>= {left} {right})"
    if subject["negated"]:
        goal = f"(not {goal})"
    ranges = "".join(f"(declare-const arg_{i} Int)\n(assert (>= arg_{i} 0))\n(assert (<= arg_{i} {MAX}))\n"
                     for i in range(2))
    return f"(set-logic QF_LIA)\n{ranges}(assert (not {goal}))\n(check-sat)\n(exit)\n"


def key_for(subject, query):
    content = json.dumps(["llmlang-certificate-query/v1", FORMAT, subject["profile"], query],
                         separators=(",", ":"))
    return sha256(content.encode()).hexdigest()


def invariant(subject, state):
    assert all(type(value) is int and 0 <= value <= MAX for value in state.values()), state
    return (state["balance"] >= state["floor"]) != subject["negated"]


def project(subject, arguments):
    assert set(arguments) == {"amount", "threshold"}
    assert all(type(value) is int and 0 <= value <= MAX for value in arguments.values()), arguments
    sources = arguments | {"0u64": 0}
    return {field_name: sources[binding] for field_name, binding in subject["bindings"].items()}


def independent_z3(binary_path, subject, query, expected):
    """Replay the exact query and independently interpret the two returned typed values."""
    request = query
    if expected == "sat":
        request = ("(set-option :produce-models true)\n" + query.removesuffix("(exit)\n")
                   + "(get-value (arg_0 arg_1))\n(exit)\n")
    result = subprocess.run([binary_path, "-in", "-smt2"], input=request, capture_output=True,
                            text=True, timeout=10, check=True)
    assert not result.stderr and result.stdout.splitlines()[0] == expected, result
    if expected == "sat":
        match = re.fullmatch(r"sat\s+\(\(arg_0 (\d+)\)\s+\(arg_1 (\d+)\)\)", result.stdout.strip())
        assert match, result
        arguments = dict(zip(("amount", "threshold"), map(int, match.groups()), strict=True))
        model = project(subject, arguments)
        assert not invariant(subject, model), model
    else:
        arguments, model = None, None
        assert subject["bindings"] == {"balance": "amount", "floor": "0u64"} and not subject["negated"]
    return {"stdout": result.stdout, "arguments": arguments, "source_model": model}


def assert_construction(report, subject, key):
    selected, = report["state_construction_checks"]
    ids = subject["ids"]
    assert selected["implementation_hash"] == ids["make"]
    assert selected["struct_impl_hash"] == ids["state"] and selected["contract_hash"] == ids["invariant"]
    assert selected["rule_hash"] == subject["rule"]["ruleHash"]
    assert selected["certificate_query_digest"] == key
    compatible, = report["state_compatibility_checks"]
    assert compatible["status"] == "VERIFIED" and compatible["contract_hash"] == ids["invariant"], compatible
    assert compatible["rule_hashes"] == [subject["rule"]["ruleHash"]]
    assert all(field["role"] == "self" and len(field["path"]) == 1 for field in compatible["witness"])
    witness = {field["path"][0]: int(field["value"]) for field in compatible["witness"]}
    assert set(witness) == set(FIELDS) and invariant(subject, witness)
    return selected, compatible


def local_run(args, directory, label, proxy, proof=None):
    directory.mkdir()
    log = directory / "checker.jsonl"
    with patch.dict(os.environ, {"Z3": str(args.z3)}):
        z3, solver_log = traced_z3(directory)
    env = {"Z3": str(z3), "LLMLANG_CERTIFICATE_CVC5": str(args.cvc5),
           "LLMLANG_CERTIFICATE_CARCARA": str(proxy), "LLMLANG_SMT12_REAL_CHECKER": str(args.carcara),
           "LLMLANG_SMT12_CHECK_LOG": str(log), "LC_ALL": "C"}
    state = directory / "catalog"
    with patch.dict(os.environ, env), server(args.server, state) as client:
        work = author(client, label)
        subject = inspect(client, work, label)
        query = query_for(subject)
        key = key_for(subject, query)
        expected = PLAN["arms"][label]
        example = dict(zip(FIELDS, expected["compatibilityExample"], strict=True))
        assert invariant(subject, example)
        base = label == "base"
        if proof:
            old_key, payload = proof
            assert old_key != key
            old_entry = state / "proof-cache" / "certificates" / old_key
            old_entry.parent.mkdir(parents=True)
            old_entry.write_bytes(payload)
        preview = client.call("verify_workspace", scope(work))["report"]
        selected, compatible = assert_construction(preview["report"], subject, key)
        solver_wires = sorted(new_wires(solver_log, {}))
        core = query.removeprefix("(set-logic QF_LIA)\n").removesuffix("(check-sat)\n(exit)\n")
        assert core in solver_wires, solver_wires
        assert preview["ok"] == base and selected["solver_check"] is True and selected["status"] == (
            "VERIFIED" if base else "REJECTED"), selected
        response = client.call("commit_workspace", scope(work), succeeds=base)
        if base:
            cert = selected["checked_certificate"]
            assert selected["certificate_evidence"]["source"] == "generated", selected
            payload = b64decode(cert["payload"], validate=True)
            cache = state / "proof-cache" / "certificates" / key
            assert cache.read_bytes() == payload
            (run, obligation), = [(run, ob) for run, ob in published_verification_runs(response["package_path"])
                                  if ob["kind"] == "structure_contract_check"]
            assert run["status"] == "VERIFIED" and run["certificate"] == cert
            assert obligation["callerImplHash"] == subject["ids"]["make"]
            assert obligation["structImplHash"] == subject["ids"]["state"]
            assert response["cache_stats"]["verification_runs"]["certificates_rechecked"] == 1
            publication = {"status": "published", "obligation": obligation, "run": run}
            proof = key, payload
        else:
            assert "checked_certificate" not in selected and "verification_run_reuse" not in selected
            assert "certificate_evidence" not in selected
            assert response["code"] == "VerificationFailed", response
            committed, _ = assert_construction(response["verification"]["report"]["report"], subject, key)
            assert committed["status"] == "REJECTED" and "checked_certificate" not in committed
            for item in (selected, committed):
                model = project(subject, item["arguments"])
                assert model == item["state"] and not invariant(subject, model), item
            assert old_entry.read_bytes() == payload and not (old_entry.parent / key).exists()
            publication = {"status": response["code"], "rejection": committed}
    stop_suite_daemon(state)
    calls = [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []
    if label == "base":
        assert calls and all(call == {"wire": query, "payload_sha256": sha256(proof[1]).hexdigest(),
                                      "stdout": "valid", "exit": 0} for call in calls), calls
    else:
        assert not calls, calls
    return {"subject": subject, "query": query, "key": key, "construction": selected,
            "compatibility": compatible, "confirmed_compatibility_model": example,
            "publication": publication, "solver_assertions": solver_wires, "ordinary_checker_calls": calls,
            "independent_z3": independent_z3(args.z3, subject, query, expected["constructionQuery"])}, proof


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "z3", "cvc5", "carcara"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--proof-out", required=True, type=Path)
    args = parser.parse_args()
    for name, expected in PLAN["toolsSha256"].items():
        with getattr(args, name).open("rb") as handle:
            assert file_digest(handle, "sha256").hexdigest() == expected, name
    subprocess.run(["git", "diff", "--exit-code", PLAN["serverSource"], PLAN["baseline"], "--",
                    "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"],
                   cwd=ROOT, check=True, capture_output=True)
    results = {}
    try:
        with TemporaryDirectory(prefix="llmlang-smt-state-polarity-") as work:
            root = Path(work)
            proxy = root / "carcara"
            proxy.write_text("#!/bin/sh\nexec " + shlex.join((sys.executable, str(OBSERVER))) + ' "$@"\n')
            proxy.chmod(0o700)
            proof = None
            for label in PLAN["arms"]:
                results[label], proof = local_run(args, root / label, label, proxy, proof)
            assert len({item["key"] for item in results.values()}) == 3
            base = results["base"]["subject"]
            changed = results["changed_field"]["subject"]
            assert base["ids"]["make"] != changed["ids"]["make"]
            assert {name for name in base["ids"] if base["ids"][name] != changed["ids"][name]} == {"make"}
            reversed_rule = results["negated_rule"]["subject"]
            assert all(base["ids"][name] != reversed_rule["ids"][name] for name in ("make", "state", "invariant"))
            detached_proof = root / "base.alethe"
            detached_proof.write_bytes(proof[1])
            for label, result in results.items():
                wire = root / f"{label}.smt2"
                wire.write_text(result["query"])
                check = subprocess.run([args.carcara, "check", detached_proof, wire], capture_output=True, text=True,
                                       timeout=10)
                verdict = (0, "valid") if label == "base" else (1, "invalid")
                assert (check.returncode, check.stdout.strip()) == verdict, check
                if label != "base":
                    assert "could not match term to any of the original problem premises: (not (>= arg_0 0))" in check.stderr
                result["detached_base_proof"] = {"exit": check.returncode, "stdout": check.stdout,
                                                 "stderr": check.stderr.replace(str(root), "<scratch>")}
            args.proof_out.write_bytes(proof[1])
    finally:
        shutdown_suite_daemons()
    print(json.dumps({"id": PLAN["id"], "baseline": PLAN["baseline"], "serverSource": PLAN["serverSource"],
                      "python": platform.python_version(), "tools_sha256": PLAN["toolsSha256"],
                      "arms": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
