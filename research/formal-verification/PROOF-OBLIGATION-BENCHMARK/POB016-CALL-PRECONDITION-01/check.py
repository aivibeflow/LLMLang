"""Compare exact gated square calls against the finite POB-016 requirement."""
import ast
import ctypes
from hashlib import file_digest
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_text())
SOURCE = HERE.parent / PLAN["case"]
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
SUITE = "draft/build/server/tests"
sys.path.insert(0, str(ROOT / SUITE))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

SIGNATURE = "(x: I64) -> I64"
CALLS = PLAN["caller_domain"]
CALLEE = PLAN["callee_domain"]


def digest(path):
    with Path(path).open("rb") as f:
        return file_digest(f, "sha256").hexdigest()


def contract(label, requires, ensures):
    return {"op": "put_contract", "id": label, "rules": [
        {"kind": kind, "predicate": expression} for kind, items in (("requires", requires), ("ensures", ensures))
        for expression in items
    ]}


def function(label, body, claim):
    return {"op": "put_function", "id": label, "signature": SIGNATURE,
            "canonical_body": body, "provided_contract": claim}


def export(label, claim):
    return [
        {"op": "put_interface", "id": label + "_api", "name": label, "public_contract": claim},
        {"op": "bind", "interface": local(label + "_api"), "implementation": local(label),
         "expected_implementation": None},
        {"op": "put_export", "interface": local(label + "_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob016_" + label}},
    ]


def bodies(callee, pin):
    """Use direct exact calls and one dynamically reached call under either guard."""
    invoke = lambda arg: f'call("{callee}", "{pin}", {arg})'
    return {
        "negative_first": f"{{ if x < 0 {{ return {invoke('0 - x')}; }} return {invoke('x')}; }}",
        "nonnegative_first": f"{{ if x >= 0 {{ return {invoke('x')}; }} return {invoke('0 - x')}; }}",
        "raw_negative": f"{{ return {invoke('x')}; }}",
    }


def author(client, representation, labels, strong, cohort):
    name = f"pob016_{representation}_{cohort}"
    work = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})["workspace_id"]
    if representation == "multiplication":
        callee = "{ return x * x; }"
        relation = "result == x * x"
    else:
        callee = "{ if x == 0 { return 0; } if x == 1 { return 1; } return 4; }"
        relation = "((x == 0 and result == 0) or ((x == -1 or x == 1) and result == 1) or ((x == -2 or x == 2) and result == 4))"
    requirements = {
        "provider": (("0 <= x", "x <= 2"), (relation,)),
        "required": (("0 <= x <= 2",), (relation,)),
        "caller": (("-2 <= x <= 2",), (relation,)),
    }
    if not strong:
        requirements = {name: ((), ()) for name in requirements}
    declared = client.call("apply_change_set", apply_request(work, 0, "callee", [
        {"op": "set_version", "version": "1", "expected_version": None},
        *(contract(key, *rules) for key, rules in requirements.items()),
        function("square", callee, local("provider")),
    ]))
    known = declared["identities"]
    if not labels:
        return declared, {"square": callee}, known, requirements
    sources = bodies(known["square"], known["required"])
    sources = {name: sources[name] for name in labels}
    if cohort == "positive":
        guarded = sources["negative_first"]
        unary = guarded.replace("0 - x", "-x")
        refused = client.call("apply_change_set", apply_request(work, declared["revision"], "direct-unary", [
            function("unary", unary, known["caller"]),
        ]), succeeds=False)
        assert "unary minus requires an integer literal" in refused["message"]
        known["source_spelling_control"] = refused
    change = client.call("apply_change_set", apply_request(work, declared["revision"], "callers", [
        op for name, body in sources.items()
        for op in (function(name, body, known["caller"]), *export(name, known["caller"]))
    ]))
    return change, {"square": callee} | sources, known | change["identities"], requirements


def inspect(client, address, sources, ids, rules):
    """Resolve stored bodies, all contract predicates and exact call edges."""
    tables = client.call("inspect_spg", address)["tables"]
    for name, (requires, ensures) in rules.items():
        observed = sorted((row["kind"], row["predicate"]["expression"]) for row in tables["contract_rules"].values()
                          if row["contractHash"] == ids[name])
        expected = sorted((kind, exp) for kind, values in (("requires", requires), ("ensures", ensures)) for exp in values)
        assert observed == expected, (name, observed, expected)
    subjects = {}
    for name, source in sources.items():
        function_row = tables["functions"][ids[name]]
        assert function_row["canonicalBody"] == source
        claim = ids["provider" if name == "square" else "caller"]
        assert function_row["providedContractHash"] == claim
        if name != "square":
            interface = tables["interfaces"][ids[name + "_api"]]
            binding, = [r for r in tables["bindings"].values() if r["interfaceHash"] == ids[name + "_api"]]
            assert interface["publicContractHash"] == claim and binding["implHash"] == ids[name]
            kind, address_id = next(iter(address.items()))
            uri = f"llmlang://{'snapshot' if kind == 'snapshot_id' else 'workspace'}/{address_id}/object/functions/{ids[name]}"
            node = read_object(client, uri)
            assert {edge["uri"].split("/")[-1] for edge in node["outgoing"] if edge["relation"] == "Callee"} == {ids["square"]}
        subjects[name] = {"implementation": ids[name], "provided_contract": claim,
                          "signature": function_row["functionSignatureHash"], "body": source}
    return subjects


def route(client, changed):
    """Collect real call pairs and the ordinary backend report."""
    response = client.call("verify_workspace", scope(changed))
    report = response["report"]["report"]
    return {"ok": response["report"]["ok"], "status": report["status"], "checks": report.get("checks", []),
            "calls": report.get("calls", []), "unsupported": report.get("unsupported", []),
            "wire_sha256": report.get("boogie_source_sha256"), "identities": report.get("identities", {})}


def tested_formula(text, **values):
    """Evaluate one emitted arithmetic formula over independently selected integers."""
    tree = ast.parse(text.replace("&&", "and").replace("||", "or").strip(), mode="eval")
    permitted = (ast.Expression, ast.Name, ast.Load, ast.Constant, ast.UnaryOp, ast.USub,
                 ast.BinOp, ast.Add, ast.Sub, ast.Mult, ast.BoolOp, ast.And, ast.Or,
                 ast.Compare, ast.Eq, ast.NotEq, ast.Lt, ast.LtE, ast.Gt, ast.GtE)
    assert all(isinstance(term, permitted) for term in ast.walk(tree)), text
    return eval(compile(tree, "<finite call proof formula>", "eval"), {"__builtins__": {}}, values)


def procedure(wire, name):
    """Extract the complete named legacy procedure, before the next declaration."""
    return wire.split("procedure " + name + "(", 1)[1].split("\nprocedure ", 1)[0]


def formula_lines(block, word):
    return [line.strip()[len(word) + 1:-1] for line in block.splitlines()
            if line.strip().startswith(word + " ")]


def decode_wire(text, report, subjects, required, representation):
    """Compare exact call assertions, argument branches and modular results to the finite oracle."""
    callee = subjects["square"]
    aliases = report["identities"]
    required_name, = [name for name, stamp in aliases.items() if stamp == {
        "implementation_hash": callee["implementation"], "provided_contract_hash": callee["provided_contract"],
        "required_or_public_contract_hash": required}]
    required_proc = procedure(text, "required_body_" + required_name)
    required_bounds = formula_lines(required_proc, "requires")
    required_outcomes = formula_lines(required_proc, "ensures")
    assert len(required_bounds) == len(required_outcomes) == 2
    checked_callee, = [rec for rec in report["checks"] if rec["function"] == required_name]
    assert checked_callee["body"] == checked_callee["refinement"] == "verified"
    refinement = procedure(text, checked_callee["refinement_procedure"])
    provided_bound, = re.findall(r'^  assert \{:msg "provider strengthens public preconditions"\} (.+);$', refinement, re.MULTILINE)
    assert all(bound in formula_lines(refinement, "requires") for bound in required_bounds)
    assert "provider weakens public guarantees" in refinement
    for x in range(-3, 4):
        acts = all(tested_formula(expr, arg_0=x) for expr in required_bounds)
        assert acts == (x in CALLEE) == tested_formula(provided_bound, arg_0=x)
        if acts:
            admitted = [(v, error) for v in range(-1, 6) for error in (0, 1)
                        if all(tested_formula(expr, arg_0=x, result_value=v, result_error=error)
                               for expr in required_outcomes)]
            assert admitted == [(x**2, 0)]
    native_callee = procedure(text, checked_callee["body_procedure"])
    if representation == "multiplication":
        assert "tmp_0 := (arg_0 * arg_0);" in native_callee and "result_value := tmp_0;" in native_callee
    else:
        assert all(f"result_value := {value};" in native_callee for value in (0, 1, 4))

    proof_rows = {}
    expected_calls = []
    for name, subject in subjects.items():
        if name == "square":
            continue
        caller, = [rec for rec in report["checks"] if
                   aliases[rec["function"]]["implementation_hash"] == subject["implementation"]]
        caller_proc = procedure(text, caller["body_procedure"])
        body = caller_proc.split("\n{\n", 1)[1].split("\n}\n", 1)[0]
        clauses = formula_lines(caller_proc.split("\n{\n", 1)[0], "requires")
        assert all(all(tested_formula(expr, arg_0=x) for expr in clauses) == (x in CALLS)
                   for x in range(-3, 4))
        pattern = (r'assert \{:msg "callee public precondition: (function_[a-f0-9]+)"\} (.+);\n'
                   r'\s+call (tmp_\d+), (tmp_\d+) := required_body_\1\((arg_0|tmp_\d+)\);'
                   r'\n\s+if \(\4 != 0\) \{ result_error := \4; return; \}'
                   r'\n\s+result_value := \3;\n\s+return;')
        calls = re.findall(pattern, body)
        assert len(calls) == (1 if name == "raw_negative" else 2) == body.count("call ")
        assert all(callee_name == required_name for callee_name, *_ in calls)
        conditions = re.findall(r'^  if \((.+)\) \{$', body, re.MULTILINE)
        assert len(conditions) == len(calls) - 1
        definitions = dict(re.findall(r'(tmp_\d+) := \((0 - arg_0)\);', body))
        observations = []
        for x in CALLS:
            rank = int(bool(conditions) and not tested_formula(conditions[0], arg_0=x))
            target_name, assertion, _, _, argument = calls[rank]
            assert target_name == required_name
            actual = x if argument == "arg_0" else tested_formula(definitions[argument], arg_0=x)
            expected = x if name == "raw_negative" else abs(x)
            assert actual == expected
            permitted = tested_formula(assertion, **{"arg_0": x, argument: actual})
            assert permitted == (actual in CALLEE)
            observations.append([x, actual, permitted, actual**2])
        proof_rows[name] = observations
        assert caller["refinement"] == "verified"
        if name == "raw_negative":
            witness, = caller["body_counterexamples"]
            x = witness["arguments"]["x"]
            assert x < 0 and witness["invalid_call"] == {"arguments": {"x": x}, "callee": required_name}
            assert witness["kind"] == "callee-precondition" and witness["status"] == "confirmed-source"
            assert witness["observed_outcome"] == {"error": None, "value": x**2}
        else:
            assert caller["body"] == "verified"
        expected_calls.append({"callee_impl_hash": callee["implementation"], "caller_impl_hash": subject["implementation"],
                               "required_contract_hash": required})
    assert sorted(report["calls"], key=lambda row: row["caller_impl_hash"]) == sorted(
        expected_calls, key=lambda row: row["caller_impl_hash"])
    return proof_rows


def collect_wire(report, scratch, output, name):
    if not report["wire_sha256"]:
        return
    actual = scratch / (report["wire_sha256"] + ".bpl")
    assert digest(actual) == report["wire_sha256"]
    exact = actual.read_bytes()
    (output / f"{name}.bpl").write_bytes(exact)
    return exact.decode()


def native(client, snapshot, labels):
    results = []
    for optimize in PLAN["optimize"]:
        built = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": PLAN["target"],
                                              "artifact_kind": "c_shared", "optimize": optimize})
        assert built["verification_status"] == "unchecked"
        artifact = Path(built["artifact"])
        try:
            dll = ctypes.CDLL(str(artifact))
            values = {}
            for label in labels:
                entry = getattr(dll, "llmlang_c_pob016_" + label)
                entry.argtypes, entry.restype = (ctypes.c_int64,), ctypes.c_int64
                values[label] = [[x, entry(x)] for x in CALLS]
                assert values[label] == [[x, abs(x)**2] for x in CALLS]
            results.append({"optimize": optimize, "artifact_sha256": digest(artifact),
                            "artifact_status": built["verification_status"], "values": values})
        finally:
            artifact.unlink()
    return results


def cohort(client, scratch, output):
    valid = ("negative_first", "nonnegative_first")
    attempts = {}
    for representation in ("multiplication", "table"):
        prefix = representation + "_positive"
        changed, sources, ids, rules = author(client, representation, valid, True, "positive")
        subjects = inspect(client, {"workspace_id": changed["workspace_id"]}, sources, ids, rules)
        checked = route(client, changed)
        submitted = collect_wire(checked, scratch, output, prefix)
        accepted = client.call("commit_workspace", scope(changed), succeeds=checked["ok"])
        attempts[representation] = {"subjects": subjects, "route": checked,
                                    "disposition": "published" if checked["ok"] else accepted["code"],
                                    "required_contract": ids["required"],
                                    "source_spelling_control": ids["source_spelling_control"]}
        if checked["ok"]:
            attempts[representation]["independent_query"] = decode_wire(submitted, checked, subjects, ids["required"], representation)
            break
        assert checked["status"] in ("UNSUPPORTED", "UNKNOWN") and accepted["code"] == "VerificationFailed", checked
    else:
        raise AssertionError("both exact representations had no admitted strong route")
    assert checked["status"] == "VERIFIED"
    imported = client.call("import_package", {"path": accepted["package_path"]})
    assert imported["snapshot_id"] == accepted["snapshot_id"]
    assert inspect(client, {"snapshot_id": imported["snapshot_id"]}, sources, ids, rules) == subjects
    result = {"positive": attempts, "admitted_representation": representation, "native": native(client, accepted, valid)}

    mutant = ("raw_negative",)
    changed, sources, ids, rules = author(client, representation, mutant, True, "mutant")
    subjects = inspect(client, {"workspace_id": changed["workspace_id"]}, sources, ids, rules)
    checked = route(client, changed)
    submitted = collect_wire(checked, scratch, output, representation + "_raw_negative")
    refused = client.call("commit_workspace", scope(changed), succeeds=False)
    assert not checked["ok"] and checked["status"] == "REJECTED" and refused["code"] == "VerificationFailed", checked
    result["mutant"] = {"subjects": subjects, "route": checked, "required_contract": ids["required"],
                        "disposition": refused["code"],
                        "independent_query": decode_wire(submitted, checked, subjects, ids["required"], representation)}

    # The control retains the multiplication body under a different no-obligation contract.
    # It observes why successful arithmetic alone cannot establish call legality.
    changed, plain_sources, ids, rules = author(client, "multiplication", mutant, False, "numeric_only")
    checked = route(client, changed)
    assert checked["status"] == "NO_OBLIGATIONS" and checked["ok"]
    plain = client.call("commit_workspace", scope(changed))
    result["numeric_only_control"] = {"subjects": inspect(client, {"snapshot_id": plain["snapshot_id"]}, plain_sources, ids, rules),
                                      "route": checked, "native": native(client, plain, mutant)}
    return result


def main():
    output = Path(sys.argv[1]).resolve()
    output.mkdir(exist_ok=True)
    binary = Path(os.environ["LLMLANG_SERVER_RESEARCH"])
    assert digest(binary) == PLAN["server_sha256"]
    inputs = [SOURCE.relative_to(ROOT).as_posix(), CAPTURE, f"{SUITE}/mcp_e2e.py",
              f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py"]
    for item in inputs:
        assert (ROOT / item).read_bytes() == subprocess.check_output(
            ["git", "-C", ROOT, "show", f"{PLAN['baseline']}:{item}"])
    assert not subprocess.check_output(["git", "-C", ROOT, "diff", "--name-only", PLAN["server_source"], PLAN["baseline"],
                                       "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    tools = {key: digest(Path(os.environ[key])) for key in ("BOOGIE", "Z3")}
    with TemporaryDirectory(prefix="llmlang-pob016-") as scratch:
        root = Path(scratch)
        try:
            with patch.dict(os.environ, {"BOOGIE": str(ROOT / CAPTURE), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": scratch, "TMPDIR": scratch}):
                with server(binary, root / "catalog") as client:
                    result = cohort(client, root, output)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PLAN["baseline"], "server_sha256": digest(binary), "case_sha256": digest(SOURCE),
                      "verifiers": tools, "python": sys.version.split()[0], "result": result}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
