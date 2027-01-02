"""Check exact POB-015 finite rational results through ordinary Toolchain routes."""
import ast
import ctypes
from fractions import Fraction
from hashlib import file_digest, sha256
from itertools import product
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_text())
SOURCE = HERE.parent / PLAN["case"]
RP = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
SUITE = "draft/build/server/tests"
SIGNATURE = "(n: I64, d: I64) -> I64"
RANGE = range(PLAN["domain"][0], PLAN["domain"][1] + 1)
INPUTS = tuple(product(RANGE, repeat=2))
REDUCED = ((-2, 1), (-1, 1), (-1, 2), (0, 1), (1, 2), (1, 1), (2, 1))
ERROR_TAG = PLAN["encoding"]["division_by_zero"]
sys.path.insert(0, str(ROOT / SUITE))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

inspect_report = runpy.run_path(str(HERE.parent / "POB014-OPTION-ROUTING-01/check.py"))["report"]


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def encode(p, q):
    return 16 * (p + 2) + q


def decode(code):
    if code == ERROR_TAG:
        return {"status": "DivisionByZero", "value": None}
    whole, denominator = divmod(code, 16)
    pair = whole - 2, denominator
    assert pair in REDUCED, (code, pair)
    return {"status": "Value", "value": list(pair)}


def oracle(n, d):
    if not d:
        return {"status": "DivisionByZero", "value": None}
    fraction = Fraction(n, d)
    return {"status": "Value", "value": [fraction.numerator, fraction.denominator]}


def expected_codes(n, d):
    """Apply the cross-product contract to the entire encoded range."""
    if not d:
        return {ERROR_TAG}
    return {encode(p, q) for p, q in REDUCED if p * d == n * q}


def contract_rules():
    pairs = " or ".join(f"(result == {encode(p, q)} and ({p}) * d == {q} * n)" for p, q in REDUCED)
    return [{"kind": "requires", "predicate": f"-2 <= {arg} <= 2"} for arg in ("n", "d")] + [
        {"kind": "ensures", "predicate": f"(d == 0 and result == {ERROR_TAG}) or (d != 0 and ({pairs}))"},
    ]


def selected_bodies():
    source = json.loads((HERE / "scalar.body.json").read_text())["canonicalBody"]
    mutant = source.replace("return -1;", "return 33;", 1)
    # Wrap each exact scalar outcome in the corresponding typed source value.
    typed = re.sub(r"return ([^;]+);", lambda match: (
        f"return match {'(None as Option<I64>)' if match[1] == '-1' else 'Some(' + match[1] + ')'} "
        "{ Some(value) => value, None => -1 };"
    ), source)
    return {"scalar": source, "typed": typed, "zero_as_value": mutant}


def author(client, name, bodies, strong):
    work = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    rules = contract_rules() if strong else []
    ops = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "rational_outcome", "rules": rules},
    ]
    for arm, body in bodies.items():
        ops.extend([
            {"op": "put_function", "id": arm, "signature": ("safe " if arm == "typed" else "") + SIGNATURE,
             "canonical_body": body, "provided_contract": local("rational_outcome")},
            {"op": "put_interface", "id": arm + "_api", "name": arm, "public_contract": local("rational_outcome")},
            {"op": "bind", "interface": local(arm + "_api"), "implementation": local(arm),
             "expected_implementation": None},
            {"op": "put_export", "interface": local(arm + "_api"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob015_" + arm}},
        ])
    ref = client.call("apply_change_set", apply_request(work["workspace_id"], 0, "pob015", ops))
    return ref


def inspect(client, address, ids, bodies, rules):
    """Bind the selected source, all predicates, and public contract to exact SPG rows."""
    tables = client.call("inspect_spg", address)["tables"]
    claim = ids["rational_outcome"]
    observed_rules = sorted((row["kind"], row["predicate"]["expression"]) for row in tables["contract_rules"].values()
                            if row["contractHash"] == claim)
    assert observed_rules == sorted((row["kind"], row["predicate"]) for row in rules)
    subjects = {}
    for name, expected_body in bodies.items():
        body = tables["functions"][ids[name]]
        interface = tables["interfaces"][ids[name + "_api"]]
        binding, = [record for record in tables["bindings"].values() if record["interfaceHash"] == ids[name + "_api"]]
        assert body["canonicalBody"] == expected_body and body["providedContractHash"] == claim
        assert interface["publicContractHash"] == claim and binding["implHash"] == ids[name]
        subjects[name] = {"implementation": ids[name], "signature": body["functionSignatureHash"],
                          "contract": claim, "source_sha256": sha256(expected_body.encode()).hexdigest()}
    return subjects


def native(client, snapshot, names):
    """Decode every C ABI output and compare both abstract result fields."""
    outcomes = []
    for optimize in PLAN["optimize"]:
        build = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": PLAN["target"],
                                            "artifact_kind": "c_shared", "optimize": optimize})
        assert build["verification_status"] == "unchecked", build
        path = Path(build["artifact"])
        try:
            handle = ctypes.CDLL(str(path))
            results = {}
            for name in names:
                probe = getattr(handle, "llmlang_c_pob015_" + name)
                probe.argtypes = (ctypes.c_int64, ctypes.c_int64)
                probe.restype = ctypes.c_int64
                rows = []
                for n, d in INPUTS:
                    code = probe(n, d)
                    actual = decode(code)
                    differs = actual != oracle(n, d)
                    assert differs == (name == "zero_as_value" and d == 0), (name, n, d, code, actual)
                    if differs:
                        assert actual == {"status": "Value", "value": [0, 1]}
                    rows.append({"input": [n, d], "code": code, "decoded": actual, "different": differs})
                results[name] = rows
            outcomes.append({"optimize": optimize, "artifact_status": build["verification_status"],
                             "artifact_sha256": digest(path), "observations": results})
        finally:
            path.unlink()
    return outcomes


def formula(text):
    """Read only the arithmetic and Boolean fragment used in the submitted query."""
    text = re.sub(r"!(?!=)", " not ", text.replace("&&", " and ").replace("||", " or "))
    tree = ast.parse(text.strip(), mode="eval")
    allowed = (ast.Expression, ast.Name, ast.Load, ast.Constant, ast.UnaryOp, ast.Not, ast.USub,
               ast.BinOp, ast.Add, ast.Sub, ast.Mult, ast.Compare, ast.Eq, ast.NotEq, ast.Lt,
               ast.LtE, ast.Gt, ast.GtE, ast.BoolOp, ast.And, ast.Or)
    assert all(isinstance(node, allowed) for node in ast.walk(tree)), text
    return compile(tree, "<restricted Boogie formula>", "eval")


def statements(body):
    """Decode each emitted statement without importing the Toolchain lowerer."""
    parsed = []
    for source in body.splitlines():
        line = source.strip()
        if not line:
            continue
        if line == "} else {":
            parsed.append(("else", None))
        elif line == "}":
            parsed.append(("end", None))
        elif line in ("return;", "assert false;"):
            parsed.append((line, None))
        elif re.fullmatch(r"var tmp_\d+: int;", line):
            continue
        elif match := re.fullmatch(r"if \((.+)\) \{ result_error := 1; return; \}", line):
            parsed.append(("overflow-if", formula(match[1])))
        elif match := re.fullmatch(r"if \((.+)\) \{", line):
            parsed.append(("if", formula(match[1])))
        elif match := re.fullmatch(r"(result_value|result_error|tmp_\d+) := (.+);", line):
            parsed.append(("set", (match[1], formula(match[2]))))
        else:
            raise AssertionError(("unknown body statement", line))
    return parsed


def execute_model(program, n, d):
    """Evaluate the captured control flow and retain separate language error and value slots."""
    env = {"arg_0": n, "arg_1": d}
    active = [True]
    for operation, argument in program:
        if operation == "if":
            active.append(active[-1] and eval(argument, {"__builtins__": {}}, env))
        elif operation == "else":
            active[-1] = active[-2] and not active[-1]
        elif operation == "end":
            active.pop()
        elif active[-1]:
            if operation == "set":
                target, expression = argument
                env[target] = eval(expression, {"__builtins__": {}}, env)
            elif operation == "overflow-if":
                if eval(argument, {"__builtins__": {}}, env):
                    return env["result_value"], 1
            elif operation == "return;":
                return env["result_value"], env["result_error"]
            else:
                raise AssertionError(("unreachable end", n, d))
    raise AssertionError(("no return", n, d))


def inspect_wire(wire, route, name):
    """Check all finite body paths and the provider/public equality in the actual query."""
    source = wire.decode()
    check, = route["checks"]
    sections = {}
    for key in ("body_procedure", "refinement_procedure"):
        header, body = source.split("procedure " + check[key] + "(", 1)[1].split("\n{\n", 1)
        sections[key] = header, body.split("\n}", 1)[0]
    header, body = sections["body_procedure"]
    ensures = [line.strip()[8:-1] for line in header.splitlines() if line.strip().startswith("ensures ")]
    assert len(ensures) == 2 and "result_error == 0" in ensures[1]
    domain = [formula(line.strip()[9:-1]) for line in header.splitlines() if line.strip().startswith("requires ")]
    assert len(domain) == 2
    outcome = formula(ensures[1])
    refine_header, refine_body = sections["refinement_procedure"]
    assert ensures[1] in refine_body and refine_body.count(ensures[1]) == 2
    assert re.search(r"\b(?:div|quotient)\b", body) is None
    assert "provider strengthens public preconditions" in refine_body and "provider weakens public guarantees" in refine_body
    assert header.count("requires") == refine_header.count("requires") == 2
    for n, d in product(range(-3, 4), repeat=2):
        args = {"arg_0": n, "arg_1": d}
        in_range = all(eval(rule, {"__builtins__": {}}, args) for rule in domain)
        assert in_range == (n in RANGE and d in RANGE), (n, d)

    mapped = statements(body)
    mismatches = []
    for n, d in INPUTS:
        expect, = expected_codes(n, d)
        args = {"arg_0": n, "arg_1": d}
        # All eight legal representation codes, plus any noncanonical scalar within their numeric envelope.
        admitted = {i for i in range(-1, 67) if eval(outcome, {"__builtins__": {}},
                    dict(args, result_value=i, result_error=0))}
        assert admitted == {expect}, (n, d, admitted)
        value, error = execute_model(mapped, n, d)
        assert error == 0
        if value != expect:
            mismatches.append([n, d, expect, value])
        assert not eval(outcome, {"__builtins__": {}}, dict(args, result_value=expect, result_error=1))
    assert mismatches == ([[n, 0, ERROR_TAG, encode(0, 1)] for n in RANGE] if name == "zero_as_value" else [])
    assert check["refinement"] == "verified"
    if name == "zero_as_value":
        counter, = check["body_counterexamples"]
        assert counter["status"] == "confirmed-source" and counter["arguments"]["d"] == 0
        assert counter["observed_outcome"] == {"error": None, "value": encode(0, 1)}
    return {"interpreted_tuples": len(INPUTS), "mismatches": mismatches, "refinement": check["refinement"]}


def strong_route(client, name, source, capture, output):
    bodies = {name: source}
    ws = author(client, "pob015_strong_" + name, bodies, strong=True)
    subject = inspect(client, {"workspace_id": ws["workspace_id"]}, ws["identities"], bodies, contract_rules())
    route = inspect_report(client, ws)
    if name == "scalar":
        assert route["ok"] and route["status"] == "VERIFIED", route
    elif name == "zero_as_value":
        assert not route["ok"] and route["status"] == "REJECTED", route
    else:
        assert not route["ok"] and route["status"] == "UNSUPPORTED", route
    decision = client.call("commit_workspace", scope(ws), succeeds=route["ok"])
    row = {"subject": subject[name], "route": route}
    if route["wire_sha256"]:
        actual_input = capture / (route["wire_sha256"] + ".bpl")
        assert digest(actual_input) == route["wire_sha256"]
        exact = actual_input.read_bytes()
        (output / (name + ".bpl")).write_bytes(exact)
        row["wire"] = {"bytes": len(exact), "sha256": digest(actual_input), "independent": inspect_wire(exact, route, name)}
    else:
        assert name == "typed", route
    if route["ok"]:
        row["ordinary_disposition"] = "published"
        selected = inspect(client, {"snapshot_id": decision["snapshot_id"]}, ws["identities"], bodies, contract_rules())
        assert selected == subject
        row["native"] = native(client, decision, (name,))
    else:
        assert decision["code"] == "VerificationFailed", decision
        row["ordinary_disposition"] = decision["code"]
    return row


def experiment(client, output, capture):
    bodies = selected_bodies()
    for n, d in INPUTS:
        allowed, = expected_codes(n, d)
        assert decode(allowed) == oracle(n, d)
    strong = {name: strong_route(client, name, source, capture, output) for name, source in bodies.items()}
    scalar_query = (output / "scalar.bpl").read_text()
    mutant_query = (output / "zero_as_value.bpl").read_text()
    normalize = lambda text: re.sub(r"function_[a-f0-9]{64}", "function_SUBJECT", text)
    assert normalize(mutant_query) == normalize(scalar_query).replace("result_value := -1;", "result_value := 33;", 1)
    plain = author(client, "pob015_native_comparison", bodies, strong=False)
    status = inspect_report(client, plain)
    assert status["ok"] and status["status"] == "NO_OBLIGATIONS"
    published = client.call("commit_workspace", scope(plain))
    subjects = inspect(client, {"snapshot_id": published["snapshot_id"]}, plain["identities"], bodies, [])
    assert all(subject["source_sha256"] == strong[name]["subject"]["source_sha256"]
               for name, subject in subjects.items())
    return {"strong": strong,
            "plain_experiment": {"verification": status, "subjects": subjects, "native": native(client, published, bodies)},
            "independent_conditions": contract_rules()}


def main():
    binary = Path(os.environ["LLMLANG_SERVER_RESEARCH"])
    assert digest(binary) == PLAN["server_sha256"]
    output = Path(sys.argv[1]).resolve()
    output.mkdir(exist_ok=True)
    # Identity pins distinguish the actual legacy solver route from an independent proof.
    tools = {key: digest(Path(os.environ[key])) for key in ("BOOGIE", "Z3")}
    inputs = (SOURCE.relative_to(ROOT).as_posix(), RP, f"{SUITE}/mcp_e2e.py",
              f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py")
    for path in inputs:
        assert (ROOT / path).read_bytes() == subprocess.check_output(
            ["git", "-C", ROOT, "show", f"{PLAN['baseline']}:{path}"])
    assert not subprocess.check_output(["git", "-C", ROOT, "diff", "--name-only",
                                       PLAN["server_source"], PLAN["baseline"], "--",
                                       "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    with TemporaryDirectory(prefix="llmlang-pob015-") as scratch:
        root = Path(scratch)
        try:
            with patch.dict(os.environ, {"BOOGIE": str(ROOT / RP), "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
                                         "LLMLANG_BPL_CAPTURE": scratch, "TMPDIR": scratch}):
                with server(binary, root / "catalog") as client:
                    measures = experiment(client, output, root)
        finally:
            shutdown_suite_daemons()
    evidence = {"baseline": PLAN["baseline"], "case_sha256": digest(SOURCE), "server_sha256": digest(binary),
                "verifiers": tools, "python": sys.version.split()[0],
                "rustc": subprocess.check_output([os.environ.get("RUSTC", "rustc"), "--version"], text=True).strip(),
                **measures}
    print(json.dumps(evidence, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
