"""Compare typed scalar obligations through the established Z3 and cvc5 CLI adapters."""

import argparse
from dataclasses import asdict, dataclass, replace
from hashlib import sha256
from itertools import combinations, product
import json
from pathlib import Path
import platform
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = HERE.parent / "NATIVE-VIR-SPG-01/evidence.json"
PINS = ROOT / "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
sys.path.insert(0, str(PINS))
from src.formal_core import UnsupportedConstruct
from src.qf_lia_ir import Term, _validate_term, render_term

PIN = "5cabd3226aef1a8c273e21ca330b3d9feb98c0fc"
LOW, HIGH = -(1 << 63), (1 << 63) - 1
X = Term("symbol", "Int", atom="n")
DECLARATIONS = {"n": "Int"}
PREFIX = "(set-logic QF_LIA)\n(declare-const n Int)\n"


def number(value):
    """Keep integer and Boolean atoms distinct before serializing a formula."""
    return Term("int", "Int", atom=value)


def boolean(value):
    """Introduce a canonical Boolean constant."""
    return Term("bool", "Bool", atom=value)


def predicate(op, *args):
    """Construct a Boolean node in the reused typed query representation."""
    return Term(op, "Bool", args)


def chain(op, args, identity):
    """Build a well-sorted finite conjunction or disjunction, including empty and unary cases."""
    args = tuple(args)
    if not args:
        return boolean(identity)
    if len(args) == 1:
        return args[0]
    return predicate(op, *args)


def between(term, low, high):
    """Express the inclusive signed boundary in mathematical integers."""
    return predicate("and", predicate("le", number(low), term), predicate("le", term, number(high)))


@dataclass(frozen=True)
class PathCondition:
    guard: Term
    value: Term | None


@dataclass(frozen=True)
class Query:
    label: str
    subject: str
    lower: int
    upper: int
    question: str
    formula: Term
    expected_search_result: str
    unique_witness: int | None = None


def paths(node, guards=()):
    """Lower the exact candidate JSON subset to guarded successful and overflow observations."""
    kind = node["kind"]
    if kind == "branch":
        test = node["predicate"]
        comparison = predicate({"==": "eq", "<": "lt"}[test["comparison"]], X, number(test["limit_i64"]))
        return (*paths(node["yes"], (*guards, comparison)),
                *paths(node["no"], (*guards, predicate("not", comparison))))
    assert node["slot"] == "input" and node["type"] == "I64"
    if kind == "return":
        return (PathCondition(chain("and", guards, True), X),)
    assert kind == "checked-add-return" and node["overflow"] == "ArithmeticOverflow"
    total = Term("add", "Int", (X, number(node["rhs_i64"])))
    in_range = between(total, LOW, HIGH)
    return (PathCondition(chain("and", (*guards, in_range), True), total),
            PathCondition(chain("and", (*guards, predicate("not", in_range)), True), None))


def expected_outcome(name):
    """State the independent mathematical reference as overflow predicate and success value."""
    at_max = predicate("eq", X, number(HIGH))
    incremented = Term("add", "Int", (X, number(1)))
    if name == "increment":
        return at_max, incremented
    if name == "guarded":
        return at_max, Term("ite", "Int", (predicate("lt", X, number(0)), X, incremented))
    assert name == "saturating"
    return boolean(False), Term("ite", "Int", (at_max, X, incremented))


def counterexample(name, conditions):
    """Ask for any generated observation that disagrees with the independent source relation."""
    oracle_overflow, oracle_value = expected_outcome(name)
    bad = []
    for path in conditions:
        if path.value is None:
            mismatch = predicate("not", oracle_overflow)
        else:
            mismatch = predicate("or", oracle_overflow, predicate("not", predicate("eq", path.value, oracle_value)))
        bad.append(predicate("and", path.guard, mismatch))
    return chain("or", bad, False)


def coverage(conditions):
    """Find an admitted input omitted by every generated path."""
    return predicate("not", chain("or", (path.guard for path in conditions), False))


def case_matrix(subjects):
    """Build the fixed verification and deliberate control cases without using solver output."""
    cases = []
    for name, subject in subjects.items():
        if name == "division":
            assert subject["candidate_status"] == "UNSUPPORTED" and "identity" not in subject
            continue
        node = subject["binding"]["program"]
        identity = subject["identity"]
        ordinary = paths(node)
        overlap = chain("or", (predicate("and", p.guard, q.guard) for p, q in combinations(ordinary, 2)), False)
        cases.extend((Query(f"{name}.coverage", identity, LOW, HIGH, "negated coverage", coverage(ordinary), "unsat"),
                      Query(f"{name}.disjoint", identity, LOW, HIGH, "path overlap", overlap, "unsat"),
                      Query(f"{name}.agrees", identity, LOW, HIGH, "source outcome disagreement",
                            counterexample(name, ordinary), "unsat")))
        for i, path in enumerate(ordinary):
            unreachable = name == "saturating" and path.value is None
            cases.append(Query(f"{name}.path-{i}", identity, LOW, HIGH, "path feasibility", path.guard,
                               "unsat" if unreachable else "sat"))
        if name in ("increment", "guarded"):
            admitted = subject["binding"]["binding"]["public_domain"]
            overflow, = [path for path in ordinary if path.value is None]
            cases.append(Query(f"{name}.admitted-overflow", identity, *admitted, "public overflow witness",
                               overflow.guard, "unsat"))
    increment = subjects["increment"]
    node = increment["binding"]["program"]
    normal, overflow = paths(node)
    inc_id = increment["identity"]
    cases.extend((
        Query("missing-overflow", inc_id, LOW, HIGH, "negated coverage", coverage((normal,)), "sat", HIGH),
        Query("pretend-success", inc_id, LOW, HIGH, "source outcome disagreement",
              counterexample("increment", (normal, replace(overflow, value=normal.value))), "sat", HIGH),
        Query("duplicate-normal", inc_id, LOW, HIGH, "path overlap", normal.guard, "sat"),
    ))
    guarded = subjects["guarded"]
    changed = guarded["binding"]["program"] | {
        "predicate": guarded["binding"]["program"]["predicate"] | {"comparison": "<="},
    }
    # The defect is represented by OR of the admitted less-than and equal predicates.
    changed_test = predicate("le", X, number(changed["predicate"]["limit_i64"]))
    crossed = (*paths(changed["yes"], (changed_test,)), *paths(changed["no"], (predicate("not", changed_test),)))
    cases.append(Query("changed-guard-cut", guarded["identity"], LOW, HIGH, "source outcome disagreement",
                       counterexample("guarded", crossed), "sat", 0))
    return cases


def evaluate(node, value):
    """Independently evaluate the serialized query on a proposed integer witness."""
    if node.op in ("bool", "int"):
        return node.atom
    if node.op == "symbol":
        assert node.atom == "n"
        return value
    children = tuple(evaluate(argument, value) for argument in node.args)
    if node.op == "not":
        return not children[0]
    if node.op == "and":
        return all(children)
    if node.op == "or":
        return any(children)
    if node.op == "ite":
        return children[1] if children[0] else children[2]
    left, right = children
    if node.op == "add":
        return left + right
    if node.op == "eq":
        return left == right
    if node.op == "lt":
        return left < right
    assert node.op == "le"
    return left <= right



def affine_forms(node):
    """List the possible affine leaves of an integer term in this one-symbol cohort."""
    if node.op == "int":
        return ((0, node.atom),)
    if node.op == "symbol":
        assert node.atom == "n"
        return ((1, 0),)
    if node.op == "ite":
        return affine_forms(node.args[1]) + affine_forms(node.args[2])
    assert node.op == "add", node
    return tuple((a + b, p + q) for (a, p), (b, q) in
                 product(affine_forms(node.args[0]), affine_forms(node.args[1])))


def cuts(node):
    """Find integer segment starts around every possible comparison zero."""
    discovered = {boundary for child in node.args for boundary in cuts(child)}
    if node.op in ("eq", "lt", "le"):
        left, right = node.args
        assert left.sort == right.sort == "Int"
        for (a, b), (c, d) in product(affine_forms(left), affine_forms(right)):
            if a != c:
                boundary = (d - b) // (a - c)
                discovered.update((boundary, boundary + 1))
    return discovered


def exact_sign_partition(query):
    """Independently cover the integer domain using constant-comparison segments."""
    boundaries = sorted({query.lower, query.upper + 1} | {
        point for point in cuts(query.formula) if query.lower < point <= query.upper
    })
    segments = []
    for start, following in zip(boundaries, boundaries[1:]):
        end = following - 1
        truth = evaluate(query.formula, start)
        assert type(truth) is bool and evaluate(query.formula, end) == truth
        segments.append({"inclusive": [start, end], "formula": truth})
    assert sum(part["inclusive"][1] - part["inclusive"][0] + 1 for part in segments) == query.upper - query.lower + 1
    assert any(part["formula"] for part in segments) == (query.expected_search_result == "sat")
    return segments


def command(executable, backend):
    """Select the established non-interactive SMT-LIB front end."""
    return [str(executable), *({"z3": ["-in", "-smt2"], "cvc5": ["--lang=smt2"]}[backend])]


def compile_query(query):
    """Validate the typed nodes and preserve both domain and polarity on the wire."""
    domain = between(X, query.lower, query.upper)
    assert _validate_term(domain, DECLARATIONS) == _validate_term(query.formula, DECLARATIONS) == "Bool"
    return PREFIX + f"(assert {render_term(domain)})\n(assert {render_term(query.formula)})\n(check-sat)\n"


def backend_query(args, backend, query, wire):
    """Keep raw solver dispositions separate from independently replayed SAT values."""
    request = command(getattr(args, backend), backend)
    proof_search = subprocess.run(request, input=wire + "(exit)\n", text=True,
                                  check=True, capture_output=True, timeout=10)
    result = proof_search.stdout.strip()
    assert not proof_search.stderr and result == query.expected_search_result
    evidence = {"search": result}
    if result == "sat":
        witness_wire = "(set-option :produce-models true)\n" + wire + "(get-value (n))\n(exit)\n"
        output = subprocess.run(request, input=witness_wire, text=True,
                                check=True, capture_output=True, timeout=10)
        witness = re.fullmatch(r"sat\s+\(\(n (\d+|\(- \d+\))\)\)", output.stdout.strip())
        assert not output.stderr and witness, output.stdout
        numeral = int(witness[1]) if witness[1].isdigit() else -int(witness[1][3:-1])
        assert query.lower <= numeral <= query.upper and evaluate(query.formula, numeral) is True
        assert query.unique_witness is None or query.unique_witness == numeral
        # General SAT queries may return different admissible models after tool changes.
        evidence["model_replayed"] = True
        evidence["n"] = numeral
    return evidence


def controls(args, wire):
    """Observe actual resource exhaustion and malformed-query failure on both front ends."""
    result = {}
    for backend, option in (("z3", ":rlimit"), ("cvc5", ":rlimit-per")):
        args_ = command(getattr(args, backend), backend)
        limited = subprocess.run(args_, input=f"(set-option {option} 1)\n" + wire + "(exit)\n",
                                 text=True, capture_output=True, timeout=10, check=True)
        assert limited.stdout.strip() == "unknown" and not limited.stderr
        malformed = subprocess.run(args_, input=PREFIX + "(assert @invalid)\n(check-sat)\n(exit)\n",
                                   text=True, capture_output=True, timeout=10)
        assert malformed.returncode or "(error" in malformed.stdout
        result[backend] = {"limited_check": "unknown", "malformed_exit": malformed.returncode,
                           "malformed_check": "protocol-error"}
    try:
        _validate_term(predicate("eq", X, boolean(True)), DECLARATIONS)
    except UnsupportedConstruct:
        result["mixed_sort_rejected_before_serialization"] = True
    else:
        raise AssertionError("an ill-sorted query reached the solver adapter")
    return result


def sha(raw):
    """Identify canonical data and transport bytes independently."""
    return sha256(raw).hexdigest()


def main():
    """Check exact typed query scopes against optional solvers and replay each SAT witness."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("z3", "cvc5"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = cli.parse_args()
    raw = BASE.read_bytes()
    archived = subprocess.check_output(["git", "show", f"{PIN}:{BASE.relative_to(ROOT)}"], cwd=ROOT)
    assert raw == archived
    subjects = json.loads(raw)["subjects"]
    cases = {}
    for query in case_matrix(subjects):
        wire = compile_query(query)
        cases[query.label] = {
            "typed_query": asdict(query), "wire_sha256": sha(wire.encode()),
            "wire_smt2": wire, "integer_sign_partition": exact_sign_partition(query),
            "searches": {name: backend_query(args, name, query, wire) for name in ("z3", "cvc5")},
        }
    receipt = {
        "source_revision": PIN, "typed_vir_receipt_sha256": sha(raw), "scope": "checked I64 scalar comparison queries in QF_LIA",
        "python": platform.python_version(), "cases": cases,
        "controls": controls(args, cases["missing-overflow"]["wire_smt2"]),
        "tools": {name: {"sha256": sha(getattr(args, name).read_bytes()), "version": subprocess.check_output(
            [str(getattr(args, name)), "--version"], text=True).splitlines()[0]} for name in ("z3", "cvc5")},
        "typed_term_implementation": sha((PINS / "src/qf_lia_ir.py").read_bytes()),
    }
    print(json.dumps(receipt, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
