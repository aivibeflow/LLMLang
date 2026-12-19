"""Independently parse exact scalar SMT input and replay its statements in the Lean kernel."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RECEIPT = HERE.parent / "NATIVE-VCG-DIRECT-SMT-01/evidence.json"
PIN = "d9d760fdedca3eae745b0fc0c950a2a18bcf9698"
OPS = {
    "not": ("not", "Bool", ("Bool",)),
    "+": ("add", "Int", ("Int", "Int")),
    "=": ("eq", "Bool", ("Int", "Int")),
    "<": ("lt", "Bool", ("Int", "Int")),
    "<=": ("le", "Bool", ("Int", "Int")),
    "and": ("and", "Bool", None),
    "or": ("or", "Bool", None),
    "ite": ("ite", "Int", ("Bool", "Int", "Int")),
}


def sha(data):
    """Identify exact query, proof and dependency artifacts."""
    return sha256(data).hexdigest()


def sexps(wire):
    """Read only unquoted syntax in the restricted legacy-independent input profile."""
    tokens = re.findall(r"\(|\)|[^\s()]+", wire)
    stack, result = [], []
    for token in tokens:
        if token == "(":
            stack.append([])
        elif token == ")":
            if not stack:
                raise ValueError("unmatched close")
            completed = tuple(stack.pop())
            (stack[-1] if stack else result).append(completed)
        else:
            if not stack:
                raise ValueError("top-level token")
            stack[-1].append(token)
    if stack:
        raise ValueError("unterminated expression")
    return result


def typed(operator, sort, atom=None, arguments=()):
    """Provide the same strictly typed tree shape without depending on the emitter module."""
    return {"op": operator, "sort": sort, "atom": atom, "args": list(arguments)}


def decode(term):
    """Decode one exact integer or Boolean term and independently check all operand sorts."""
    if isinstance(term, str):
        if term == "n":
            return typed("symbol", "Int", "n")
        if re.fullmatch(r"0|[1-9][0-9]*", term):
            return typed("int", "Int", int(term))
        if term in ("true", "false"):
            return typed("bool", "Bool", term == "true")
        raise ValueError("unknown atom")
    if not term:
        raise ValueError("empty term")
    operation, *args = term
    if operation == "-" and len(args) == 1 and isinstance(args[0], str) and re.fullmatch(r"[1-9][0-9]*", args[0]):
        return typed("int", "Int", -int(args[0]))
    if operation not in OPS:
        raise ValueError("unsupported operator")
    name, sort, expected = OPS[operation]
    children = [decode(argument) for argument in args]
    sorts = tuple(node["sort"] for node in children)
    if expected is None:
        if len(sorts) < 2 or any(sort != "Bool" for sort in sorts):
            raise ValueError("invalid Boolean connective")
    elif sorts != expected:
        raise ValueError("wrong operand sort or arity")
    return typed(name, sort, arguments=children)


def decode_wire(wire):
    """Check the declaration and exactly two Boolean assertions before the single query."""
    parts = sexps(wire)
    if len(parts) != 5 or parts[:2] != [("set-logic", "QF_LIA"), ("declare-const", "n", "Int")]:
        raise ValueError("unexpected scope or declarations")
    first, second, tail = parts[2:]
    if len(first) != 2 or len(second) != 2 or first[0] != "assert" or second[0] != "assert" or tail != ("check-sat",):
        raise ValueError("unexpected assertion or query shape")
    assertions = decode(first[1]), decode(second[1])
    if any(node["sort"] != "Bool" for node in assertions):
        raise ValueError("non-Boolean assertion")
    return assertions


def expected_domain(lower, upper):
    """Rebuild the archived independent inclusive domain from the subject envelope."""
    variable = typed("symbol", "Int", "n")
    return typed("and", "Bool", arguments=(
        typed("le", "Bool", arguments=(typed("int", "Int", lower), variable)),
        typed("le", "Bool", arguments=(variable, typed("int", "Int", upper))),
    ))


def validate_binding(wire, formula, lower, upper):
    """Reject a valid-looking SMT query if its exact scope or polarity differs."""
    domain, predicate = decode_wire(wire)
    if domain != expected_domain(lower, upper) or predicate != formula:
        raise ValueError("wire changes the bound domain or formula")
    return domain, predicate


def lean_term(node):
    """Render the independently parsed model into Lean with explicit Int arithmetic."""
    op, atom = node["op"], node["atom"]
    if op == "int":
        return f"({atom} : Int)"
    if op == "bool":
        return "True" if atom else "False"
    if op == "symbol":
        return "n"
    args = [lean_term(child) for child in node["args"]]
    if op == "ite":
        condition, yes, no = args
        return f"(if {condition} then {yes} else {no})"
    if op == "not":
        return f"(¬ {args[0]})"
    operator = {"add": "+", "eq": "=", "lt": "<", "le": "≤", "and": "∧", "or": "∨"}[op]
    return "(" + f" {operator} ".join(args) + ")"


def emit_proofs(cases):
    """Re-derive UNSAT and prove actual SAT witnesses without importing either solver's proof."""
    proof = ["import Std", "set_option maxHeartbeats 4000000"]
    names = []
    for label, case in cases.items():
        query = case["typed_query"]
        key = label.replace("-", "_").replace(".", "_")
        assert re.fullmatch(r"[a-z0-9_]+", key)
        wire = case["wire_smt2"]
        assert sha(wire.encode()) == case["wire_sha256"]
        domain, predicate = validate_binding(wire, query["formula"], query["lower"], query["upper"])
        proof.append(f"def q_{key} (n : Int) : Prop := {lean_term(domain)} ∧ {lean_term(predicate)}")
        searches = case["searches"]
        assert set(searches) == {"z3", "cvc5"}
        results = {record["search"] for record in searches.values()}
        assert results == {query["expected_search_result"]}
        if results == {"unsat"}:
            name = f"checked_{key}_unsat"
            proof += [f"theorem {name} (n : Int) : ¬ q_{key} n := by",
                      f"  unfold q_{key}", "  intro h", "  repeat' first | split at h | (simp_all <;> omega)"]
            names.append(name)
        else:
            assert results == {"sat"}
            for backend, answer in sorted(searches.items()):
                assert answer["model_replayed"] and type(answer["n"]) is int
                name = f"checked_{key}_{backend}"
                proof += [f"theorem {name} : q_{key} ({answer['n']} : Int) := by",
                          f"  unfold q_{key}", "  decide"]
                names.append(name)
    assert len(names) == len(set(names)) == 34
    proof.extend("#print axioms " + name for name in names)
    return "\n".join(proof) + "\n", names


def rejected_wires(cases):
    """Verify polarity, domain, shape, and sort controls with recomputed wire digests."""
    base = cases["missing-overflow"]
    query = base["typed_query"]
    wire = base["wire_smt2"]
    controls = {
        "narrowed_domain": wire.replace("(<= n 9223372036854775807)", "(<= n 9223372036854775806)", 1),
        "inserted_assumption": wire.replace("(check-sat)", "(assert true)\n(check-sat)"),
        "ill_sorted": "(set-logic QF_LIA)\n(declare-const n Int)\n(assert true)\n(assert (= n true))\n(check-sat)\n",
    }
    # Flip the Boolean formula with parsed boundaries so this control stays well formed.
    rows = wire.splitlines()
    assert rows[3].startswith("(assert ")
    controls["replaced_polarity"] = "\n".join([*rows[:3], "(assert (not " + rows[3][8:-1] + "))", rows[4]]) + "\n"
    outcome = {}
    for name, changed in controls.items():
        assert changed != wire
        try:
            validate_binding(changed, query["formula"], query["lower"], query["upper"])
        except ValueError as error:
            outcome[name] = {"sha256": sha(changed.encode()), "refused": str(error), "wire": changed}
        else:
            raise AssertionError("a changed source scope reached the checker")
    return outcome


def main():
    """Check exact archived statements, positive derivations and two kernel refusals."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("lean", type=lambda value: Path(value).resolve(strict=True))
    args = cli.parse_args()
    prior = RECEIPT.read_bytes()
    pinned = subprocess.check_output(["git", "show", f"{PIN}:{RECEIPT.relative_to(ROOT)}"], cwd=ROOT)
    assert prior == pinned
    cases = json.loads(prior)["cases"]
    proof, names = emit_proofs(cases)
    controls = rejected_wires(cases)
    with TemporaryDirectory(prefix="llmlang-vcg-kernel-") as temporary:
        directory = Path(temporary)
        source = directory / "Scalar.lean"
        source.write_text(proof)
        command = [str(args.lean), "-DwarningAsError=true"]
        ok = subprocess.run([*command, source.name], cwd=directory, capture_output=True, text=True, timeout=90)
        assert ok.returncode == 0 and not ok.stderr, ok.stdout + ok.stderr
        lines = ok.stdout.splitlines()
        assert len(lines) == len(names)
        ax = {}
        for name, line in zip(names, lines, strict=True):
            has_axioms = " depends on axioms: [" in line
            prefix = f"'{name}' depends on axioms: [" if has_axioms else f"'{name}' does not depend on any axioms"
            assert line.startswith(prefix)
            dependencies = line[len(prefix):-1].split(", ") if has_axioms else []
            assert set(dependencies) <= {"propext", "Classical.choice", "Quot.sound"}
            ax[name] = dependencies
        false_attempts = {
            "reject_stale_sat_as_unsat": "theorem invalid (n : Int) : ¬ q_missing_overflow n := by\n"
                                       "  unfold q_missing_overflow\n  intro h\n  omega\n",
            "reject_wrong_boundary_witness": "theorem invalid : q_missing_overflow (0 : Int) := by\n"
                                            "  unfold q_missing_overflow\n  decide\n",
        }
        for name, false_claim in false_attempts.items():
            fail_path = directory / "Negative.lean"
            fail_path.write_text(proof + false_claim)
            failed = subprocess.run([*command, fail_path.name], cwd=directory, capture_output=True, text=True, timeout=90)
            assert failed.returncode and "error:" in failed.stdout, failed.stdout + failed.stderr
            controls[name] = {"refused": True, "counterexample_proof_text": false_claim,
                              "proof_source_sha256": sha(fail_path.read_bytes())}
    print(json.dumps({
        "source_revision": PIN, "direct_query_receipt_sha256": sha(prior), "bound_queries": len(cases),
        "lean_sha256": sha(args.lean.read_bytes()), "lean_version": subprocess.check_output(
            [str(args.lean), "--version"], text=True).strip(),
        "python": platform.python_version(), "scope": "checked exact statements, no imported solver certificate",
        "kernel_axioms": ax, "generated_lean": proof, "generated_lean_sha256": sha(proof.encode()),
        "refusal_controls": controls,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
