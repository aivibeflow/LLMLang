"""Trace an actual Alethe construction certificate through essential source premises."""

import argparse
import base64
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "criteria.json").read_text())
FORMAT = "alethe/carcara-qf-lia-v1"
PACKAGE = "constructor_delta"
SERVER_PIN = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
RANGES = {"U8": (0, 255), "I8": (-128, 127)}
SOURCES = ("criteria.json", "run.py", "checker-proxy.py", "Relation.lean", "affine.alethe")
PRODUCTION = ("state_solver.rs", "state_verification.rs", "proof_certificates.rs")

sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, published_verification_runs, scope, server, shutdown_suite_daemons, stop_suite_daemon
from state_mutation_target import binary, field


def identity(path):
    """Identify exact immutable inputs and tool bytes."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def query(credit, debit, reverse=False):
    """Reconstruct the narrow source predicate without consulting solver output."""
    lines = ["(set-logic QF_LIA)"]
    for index, kind in enumerate((credit, debit)):
        arg = f"arg_{index}"
        lo, hi = RANGES[kind]
        low = str(lo) if lo >= 0 else f"(- {-lo})"
        lines.extend([f"(declare-const {arg} Int)", f"(assert (>= {arg} {low}))", f"(assert (<= {arg} {hi}))"])
    left, right = ("arg_1", "arg_0") if reverse else ("arg_0", "arg_1")
    lines.extend([f"(assert (not (>= (- {left} {right}) (- 127))))", "(check-sat)", "(exit)"])
    return "\n".join(lines) + "\n"


def stored_to_wire(predicate):
    """Independently project the admitted stored SPG predicate to its SMT term."""
    match predicate:
        case {"state": inner} if len(predicate) == 1:
            return stored_to_wire(inner)
        case {"field": {"role": "self", "state": "current", "path": [field_name]}} if len(predicate) == 1:
            return {"credit": "arg_0", "debit": "arg_1"}[field_name]
        case {"integer": numeral} if len(predicate) == 1:
            assert re.fullmatch(r"-?(0|[1-9][0-9]*)", numeral)
            return f"(- {numeral[1:]})" if numeral.startswith("-") else numeral
        case {"binary": {"left": left, "operator": operator, "right": right}} if len(predicate) == 1:
            symbol = {"sub": "-", "ge": ">="}[operator]
            return f"({symbol} {stored_to_wire(left)} {stored_to_wire(right)})"
        case _:
            raise AssertionError(predicate)


def sexp(text):
    """Decode the tiny fixture's exact integer/Boolean wire vocabulary."""
    tokens = re.findall(r"\(|\)|[^\s()]+", text)
    stack = []
    output = []
    for token in tokens:
        if token == "(":
            stack.append([])
        elif token == ")":
            tree = stack.pop()
            (stack[-1] if stack else output).append(tree)
        else:
            assert stack, token
            stack[-1].append(token)
    assert not stack
    return output


def term(tree, values):
    """Evaluate only the admitted arithmetic and assertion nodes."""
    if isinstance(tree, str):
        return int(tree) if tree.isdecimal() else values[tree]
    op, *args = tree
    args = [term(node, values) for node in args]
    match op, args:
        case "-", [x]:
            return -x
        case "-", [x, y]:
            return x - y
        case ">=", [x, y]:
            return x >= y
        case "<=", [x, y]:
            return x <= y
        case "not", [value]:
            return not value
        case _:
            raise AssertionError((op, args))


def assertions(wire, credit, debit):
    """Check the exact wire grammar and validate names, bound roles and argument sorts."""
    logic, *items = sexp(wire)
    assert logic == ["set-logic", "QF_LIA"]
    assert items[-2:] == [["check-sat"], ["exit"]]
    assert [tree for tree in items if tree[0] == "declare-const"] == [
        ["declare-const", "arg_0", "Int"], ["declare-const", "arg_1", "Int"]]
    assert all(tree[0] in ("declare-const", "assert") for tree in items[:-2])
    rows = [tree[1] for tree in items if tree[0] == "assert"]
    if len(rows) == 5:
        for row, (kind, arg) in enumerate(((credit, "arg_0"), (debit, "arg_1"))):
            lo, hi = RANGES[kind]
            op, variable, value = rows[row * 2]
            assert (op, variable, term(value, {})) == (">=", arg, lo)
            op, variable, value = rows[row * 2 + 1]
            assert (op, variable, term(value, {})) == ("<=", arg, hi)
    return rows


def check_model(wire, credit, debit, assignment, *, reverse=False, source=True):
    """Replay a wire model and its source observation without relying on solver semantics."""
    values = dict(zip(("arg_0", "arg_1"), assignment, strict=True))
    assert all(term(assertion, values) for assertion in assertions(wire, credit, debit)), (wire, values)
    c, d = assignment
    source_value = d - c if reverse else c - d
    if source:
        assert RANGES[credit][0] <= c <= RANGES[credit][1]
        assert RANGES[debit][0] <= d <= RANGES[debit][1] and source_value < -127
    return {"arguments": {"credit": c, "debit": d},
            "state": {"credit": c, "debit": d}, "difference": source_value}


def author(client, credit, debit, *, reverse=False, unsupported=False):
    """Submit an actual typed two-field constructor and its state predicate."""
    record = f"{PACKAGE}.Account"
    body = f"{{ record::{PACKAGE}::Account {{ credit: credit, debit: debit }} }}"
    left, right = ("debit", "credit") if reverse else ("credit", "debit")
    predicate = binary("ge", binary("mul" if unsupported else "sub", field(left), field(right)),
                       {"op": "int", "value": -127})
    draft = client.call("create_package", {"name": PACKAGE, "language_version": "2.5.8.1.1"})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_state_contract", "id": "limit", "kind": "structure",
         "state_signature": {"roles": [{"name": "self", "shape": {"fields": [
             {"path": ["credit"], "type": credit}, {"path": ["debit"], "type": debit}]}}]},
         "rules": [{"kind": "invariant", "check_boundary": "operation_exit", "predicate": predicate}]},
        {"op": "put_structure", "id": "account", "name": record, "parents": [],
         "fields": [{"name": "credit", "type": credit}, {"name": "debit", "type": debit}],
         "copy_policy": "copyable", "contract_hash": local("limit")},
        {"op": "bind_structure", "name": record, "structure": local("account"), "expected_structure": None},
        {"op": "put_function", "id": "make", "signature": f"(credit: {credit}, debit: {debit}) -> Structure<{record}>",
         "canonical_body": body, "provided_contract": local("plain")},
        {"op": "put_interface", "id": "make_api", "name": "make", "public_contract": local("plain")},
        {"op": "bind", "interface": local("make_api"), "implementation": local("make"),
         "expected_implementation": None},
    ]
    result = client.call("apply_change_set", apply_request(draft["workspace_id"], draft["revision"],
                         "delta-source", operations), succeeds=not unsupported)
    return result, {"body": body, "predicate": predicate, "types": [credit, debit]}


def observe(client, work):
    """Read the actual production state-construction obligation result."""
    checked = client.call("verify_workspace", scope(work))["report"]
    item, = checked["report"]["state_construction_checks"]
    assert item["implementation_hash"] == work["identities"]["make"]
    return checked["ok"], item


def certificate_key(semantics, wire):
    """Derive the ordinary exact proof-cache key for the current encoded assertions."""
    key_input = json.dumps(["llmlang-certificate-query/v1", FORMAT, semantics, wire],
                           ensure_ascii=False, separators=(",", ":")).encode()
    return sha256(key_input).hexdigest()


def run_checker(args, work, payload, wire):
    """Use the standalone pinned Carcara parser and checker on exact independent controls."""
    (work / "query.smt2").write_text(wire)
    (work / "proof.alethe").write_bytes(payload)
    done = subprocess.run([args.carcara, "check", "proof.alethe", "query.smt2"], cwd=work,
                          capture_output=True, text=True, timeout=8, env={**os.environ, "LC_ALL": "C"})
    return {"exit": done.returncode, "stdout": done.stdout.strip(), "stderr": done.stderr.strip(),
            "proof_sha256": sha256(payload).hexdigest(), "wire": wire}


def direct_controls(args, work, original, wire):
    """Remove premises individually, check source-level models and replay the exact proof."""
    replacements = {
        "omit-credit-lower": ("(assert (>= arg_0 0))\n", "", (-1, 127)),
        "omit-debit-upper": ("(assert (<= arg_1 127))\n", "", (0, 128)),
        "omit-unused-credit-upper": ("(assert (<= arg_0 255))\n", "", None),
        "omit-unused-debit-lower": ("(assert (>= arg_1 (- 128)))\n", "", None),
        "reverse-polarity": ("(assert (not (>= (- arg_0 arg_1) (- 127))))\n",
                             "(assert (>= (- arg_0 arg_1) (- 127)))\n", (0, 0)),
    }
    exact = run_checker(args, work, original, wire)
    assert (exact["exit"], exact["stdout"]) == (0, "valid"), exact
    result = {"exact": exact}
    for name, (old, new, model) in replacements.items():
        assert wire.count(old) == 1
        altered = wire.replace(old, new)
        observed = run_checker(args, work, original, altered)
        if model is not None:
            assert (observed["exit"], observed["stdout"]) != (0, "valid"), observed
            observed["independent_model"] = check_model(altered, "U8", "I8", model, source=False)
        result[name] = observed
    stripped = original.rstrip()
    assert stripped.endswith(b")")
    malformed = run_checker(args, work, stripped[:-1], wire)
    assert (malformed["exit"], malformed["stdout"]) != (0, "valid"), malformed
    result["malformed-delimiter"] = malformed
    lines = stripped.splitlines()
    assert lines[-1].startswith(b"(step "), lines[-1]
    truncated = run_checker(args, work, b"\n".join(lines[:-1]) + b"\n", wire)
    assert (truncated["exit"], truncated["stdout"]) != (0, "valid"), truncated
    result["missing-final-step"] = truncated
    return result


def main():
    """Obtain one real certificate and replay each current source/range/control scope."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "z3", "cvc5", "carcara", "lean"):
        parser.add_argument(f"--{name}", required=True, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    assert identity(args.server)["sha256"] == SERVER_PIN
    lean_check = subprocess.run([args.lean, "-DwarningAsError=true", HERE / "Relation.lean"],
                                capture_output=True, text=True, check=True, timeout=12)
    assert not lean_check.stderr and lean_check.stdout == (HERE / "axioms.txt").read_text()
    positive_wire = query("U8", "I8")
    assert assertions(positive_wire, "U8", "I8")[-1] == ["not", [">=", ["-", "arg_0", "arg_1"], ["-", "127"]]]
    prior = assertions(positive_wire, "U8", "I8")
    marked = [row[2] for row in sexp((HERE / "affine.alethe").read_text()) if row[0] == "assume"]
    assert marked == [prior[0], prior[3], prior[4]], marked
    with TemporaryDirectory(prefix="llmlang-construction-proof-") as scratch:
        root = Path(scratch)
        proxy = root / "carcara"
        proxy.write_text(f"#!{sys.executable}\n" + (HERE / "checker-proxy.py").read_text())
        proxy.chmod(0o700)
        common = {"Z3": str(args.z3), "LLMLANG_CERTIFICATE_CARCARA": str(proxy),
                  "AL_POINTS_CARCARA": str(args.carcara), "LC_ALL": "C"}
        production_log = root / "automatic.jsonl"
        payload = (HERE / "affine.alethe").read_bytes()
        try:
            with patch.dict(os.environ, common | {"LLMLANG_CERTIFICATE_CVC5": str(args.cvc5),
                                                  "AL_POINTS_OBSERVATIONS": str(production_log)}):
                with server(args.server, root / "automatic") as client:
                    draft, orig = author(client, "U8", "I8")
                    ok, issue = observe(client, draft)
                    assert ok and issue["status"] == "VERIFIED" and issue["solver_check"] is True
                    assert "checked_certificate" not in issue, issue
                    automatic, = [json.loads(line) for line in production_log.read_text().splitlines()]
                    produced = base64.b64decode(automatic.pop("proof_base64"), validate=True).decode()
                    assert automatic["wire"] == positive_wire and automatic["stdout"] == "holey"
                    assert sha256(produced.encode()).hexdigest() == automatic["proof_sha256"]
                    automated_key = issue["certificate_query_digest"]
                    production = automatic | {"certificate": "absent", "solver_check": True,
                                              "hole_steps": produced.count(":rule hole"),
                                              "proof_alethe": produced}
                stop_suite_daemon(root / "automatic")
            positive_log = root / "positive.jsonl"
            state = root / "positive"
            with patch.dict(os.environ, common | {"LLMLANG_CERTIFICATE_CVC5": str(root / "no-producer"),
                                                  "AL_POINTS_OBSERVATIONS": str(positive_log)}):
                with server(args.server, state) as client:
                    work, positive_source = author(client, "U8", "I8")
                    assert positive_source == orig and work["identities"] == draft["identities"]
                    cache = state / "proof-cache" / "certificates" / automated_key
                    cache.parent.mkdir(parents=True, exist_ok=True)
                    cache.write_bytes(payload)
                    good, proof = observe(client, work)
                    assert good and proof["status"] == "VERIFIED" and proof["solver_check"] is False, proof
                    certificate = proof["checked_certificate"]
                    assert certificate["format"] == FORMAT and proof["certificate_evidence"]["source"] == "replayed"
                    assert base64.b64decode(certificate["payload"], validate=True) == payload
                    observed, = [json.loads(line) for line in positive_log.read_text().splitlines()]
                    assert base64.b64decode(observed.pop("proof_base64"), validate=True) == payload
                    assert observed == {"wire": positive_wire, "proof_sha256": sha256(payload).hexdigest(),
                                        "stdout": "valid", "exit": 0}, observed
                    published = client.call("commit_workspace", scope(work))
                    root_package = Path(published["package_path"])
                    functions = json.loads((root_package / "functions.json").read_text())
                    constructor, = [f for f in functions if f["implHash"] == work["identities"]["make"]]
                    body = constructor["canonicalBody"]
                    stored_body = body["source"] if isinstance(body, dict) else body
                    stored_fields = re.fullmatch(r"\{\s*Record_([0-9a-f]{64})\s*\{\s*credit\s*:\s*credit\s*,"
                                                 r"\s*debit\s*:\s*debit\s*\}\s*\}", stored_body)
                    assert stored_fields and stored_fields[1] == work["identities"]["account"], (body, work["identities"])
                    manifest = json.loads((root_package / "manifest.json").read_text())
                    semantics = [manifest["language_version"], manifest["language_component_registry_digest"]]
                    assert proof["certificate_evidence"]["query_digest"] == automated_key == certificate_key(semantics, positive_wire)
                    run, = [r for r, obligation in published_verification_runs(root_package)
                            if obligation["kind"] == "structure_contract_check"]
                    assert run["certificate"] == certificate and run["status"] == "VERIFIED"
                    found = ("functions.json", "function_signatures.json", "structures.json",
                             "contracts.json", "contract_rules.json", "verification_obligations.json",
                             "verification_runs.json")
                    record, = [row for row in json.loads((root_package / "structures.json").read_text())
                               if row["structImplHash"] == stored_fields[1]]
                    invariant, = [row for row in json.loads((root_package / "contract_rules.json").read_text())
                                  if row["contractHash"] == record["contractHash"] and row["kind"] == "invariant"]
                    contract, = [row for row in json.loads((root_package / "contracts.json").read_text())
                                 if row["contractHash"] == record["contractHash"]]
                    decoded_predicate = stored_to_wire(invariant["predicate"])
                    assert f"(assert (not {decoded_predicate}))\n" in observed["wire"], invariant
                    assert invariant["ruleHash"] == proof["rule_hash"] and invariant["checkBoundary"] == "operation_exit"
                    assert record["contractHash"] == work["identities"]["limit"]
                    assert {field["name"]: field["kind"]["scalar"] for field in record["canonicalDeclaration"]["fields"]} == {
                        "credit": "U8", "debit": "I8"}, record
                    role, = contract["stateSignature"]["roles"]
                    assert role["name"] == "self" and role["shape"]["view"]["fields"] == [
                        {"path": ["credit"], "kind": {"scalar": "U8"}},
                        {"path": ["debit"], "kind": {"scalar": "I8"}}], contract
                    graph = {"snapshot": published["snapshot_id"], "implementation": constructor["implHash"],
                             "stored_body": stored_body, "resolved_record": stored_fields[1],
                             "stored_rule": invariant, "stored_predicate_smt": decoded_predicate,
                             "stored_contract": contract, "stored_record": record,
                             "source": positive_source, "package_tables": {
                                 name: identity(root_package / name) for name in found}}
                stop_suite_daemon(state)
            with patch.dict(os.environ, common | {"LLMLANG_CERTIFICATE_CVC5": str(root / "no-producer"),
                                                  "AL_POINTS_OBSERVATIONS": str(root / "unsupported.jsonl")}):
                with server(args.server, root / "unsupported") as client:
                    unsupported, _ = author(client, "U8", "I8", unsupported=True)
                    assert unsupported["code"] in ("InvalidArguments", "ValidationFailed"), unsupported
                stop_suite_daemon(root / "unsupported")
            changed = {}
            for label, c, d, reverse in (("signed-credit", "I8", "I8", False),
                                          ("unsigned-debit", "U8", "U8", False),
                                          ("reversed-source-operands", "U8", "I8", True)):
                log = root / f"{label}.jsonl"
                altered = query(c, d, reverse)
                state = root / label
                with patch.dict(os.environ, common | {"LLMLANG_CERTIFICATE_CVC5": str(root / "no-producer"),
                                                     "AL_POINTS_OBSERVATIONS": str(log)}):
                    with server(args.server, state) as client:
                        work, changed_source = author(client, c, d, reverse=reverse)
                        key = certificate_key(semantics, altered)
                        cache = state / "proof-cache" / "certificates" / key
                        cache.parent.mkdir(parents=True, exist_ok=True)
                        cache.write_bytes(payload)
                        failure = client.call("commit_workspace", scope(work), succeeds=False)
                        assert failure["code"] == "VerificationFailed", failure
                        rejected, = failure["verification"]["report"]["report"]["state_construction_checks"]
                        assert rejected["status"] == "REJECTED" and rejected["solver_check"] is True
                        assert rejected["certificate_query_digest"] == key
                        assignment = tuple(int(rejected["arguments"][name]) for name in ("credit", "debit"))
                        model = check_model(altered, c, d, assignment, reverse=reverse)
                        assert model["state"] == {k: int(v) for k, v in rejected["state"].items()}
                        invoked, = [json.loads(line) for line in log.read_text().splitlines()]
                        assert base64.b64decode(invoked.pop("proof_base64"), validate=True) == payload
                        assert invoked["wire"] == altered and invoked["exit"] != 0 and invoked["proof_sha256"] == sha256(payload).hexdigest()
                        assert "checked_certificate" not in rejected and rejected["implementation_hash"] == work["identities"]["make"]
                        changed[label] = {"source": changed_source, "implementation": work["identities"]["make"],
                                          "checker": invoked, "admission": failure["code"], "model": model}
                    stop_suite_daemon(state)
        finally:
            shutdown_suite_daemons()
        proof_dir = root / "direct"
        proof_dir.mkdir()
        controls = direct_controls(args, proof_dir, payload, positive_wire)
    print(json.dumps({
        "id": PLAN["id"], "baseline": PLAN["baseline"], "format": FORMAT, "semantics": semantics,
        "host": {"arch": platform.machine(), "python": platform.python_version(), "kernel": platform.release()},
        "inputs": {name: identity(HERE / name) for name in SOURCES},
        "server": identity(args.server) | {"source": SERVER_SOURCE}, "server_source_files": {
            name: identity(ROOT / "draft/src/server" / name) for name in PRODUCTION},
        "tools": {name: identity(getattr(args, name)) | {
            "version": subprocess.check_output([getattr(args, name), "--version"], text=True).splitlines()[0]}
            for name in ("z3", "cvc5", "carcara", "lean")}, "lean_axioms": identity(HERE / "axioms.txt"),
        "source": graph, "automatic_proof": production, "ordinary_checked_replay": observed, "certificate_sha256": sha256(payload).hexdigest(), "certificate_alethe": payload.decode(),
        "proof_assumptions": [line for line in payload.decode().splitlines() if line.startswith("(assume ")],
        "certificate_query_digest": certificate_key(semantics, positive_wire),
        "controls": controls, "source_mutations": changed, "unsupported": unsupported,
    }, indent=2))


if __name__ == "__main__":
    main()
