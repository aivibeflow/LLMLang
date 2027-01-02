"""Replay bounded arithmetic certificates using an independent Lean checker."""

import argparse
from collections import Counter
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
BASELINE = "8e56c4b1868c2d12cc3ea59edb40cf824d22fb34"
BYTE_LIMIT = 2048
ROW_LIMIT = 8
INTEGER_LIMIT = 32
PROFILE = "non-strict-two-real-variables/v1"


def encode(value):
    """Encode wire values deterministically for the fixture and receipt."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def distinct_fields(pairs):
    """Reject duplicate JSON fields, including duplicate subject identities."""
    fields = {}
    for name, value in pairs:
        if name in fields:
            raise ValueError("duplicate field")
        fields[name] = value
    return fields


def bounded_int(token):
    """Reject integers outside the wire numerator or multiplier budget."""
    if len(token) > 3 or abs(value := int(token)) > INTEGER_LIMIT:
        raise ValueError("integer outside profile")
    return value


def refuse_non_integer(token):
    """Reject floating-point numbers, infinities and NaNs in the wire profile."""
    raise ValueError(f"non-integer token: {token}")


def parse(blob):
    """Read exactly one ASCII JSON object with uniform lexical limits."""
    if len(blob.encode("utf-8")) > BYTE_LIMIT or not blob.isascii():
        raise ValueError("input size or encoding")
    try:
        return json.loads(blob, object_pairs_hook=distinct_fields, parse_int=bounded_int,
                          parse_float=refuse_non_integer, parse_constant=refuse_non_integer)
    except RecursionError as error:
        raise ValueError("JSON nesting exceeds decoder capacity") from error


def query(value):
    """Require the exact typed query shape, scope and ordered rows."""
    if type(value) is not dict or set(value) != {"profile", "context", "polarity", "rows"}:
        raise ValueError("query shape")
    if value["profile"] != PROFILE or value["polarity"] not in ("satisfiability", "other"):
        raise ValueError("query profile or polarity")
    context = value["context"]
    if type(context) is not str or not re.fullmatch(r"[a-z0-9-]{1,32}", context):
        raise ValueError("context")
    rows = value["rows"]
    if type(rows) is not list or len(rows) > ROW_LIMIT or any(
        type(row) is not list or len(row) != 3 or any(type(n) is not int for n in row) for row in rows
    ):
        raise ValueError("ordered row shape")
    return value


def certificate(value):
    """Decode the explicit combination rule without interpreting foreign steps."""
    if type(value) is not dict or set(value) != {"rule", "subject", "weights"}:
        raise ValueError("certificate shape")
    if value["rule"] != "nonnegative-combination/v1":
        raise ValueError("unsupported rule")
    weights = value["weights"]
    if type(weights) is not list or len(weights) > ROW_LIMIT or any(type(n) is not int for n in weights):
        raise ValueError("weight shape")
    query(value["subject"])
    return value


def cohort():
    """Define synthetic checked and counterexample obligations with known semantic labels."""
    base = {"profile": PROFILE, "context": "base", "polarity": "satisfiability",
            "rows": [[1, 0, 1], [0, 1, 2], [-1, -1, -4]]}
    weighted = dict(base, context="weighted", rows=[[2, 1, 1], [-1, 2, -1], [0, -5, -1]])
    boundary = dict(base, context="boundary", rows=[[1, 0, 1], [0, 1, 2], [-1, -1, -3]])
    fractional = dict(base, context="fractional", rows=[[2, 0, 1], [-2, 0, -1], [0, 1, 0], [0, -1, 0]])
    negative = dict(base, context="negative", rows=[[1, 0, 0], [1, 0, 1]])
    reversed_rows = dict(base, rows=list(reversed(base["rows"])))
    other = dict(base, polarity="other")

    def cert(subject, weights):
        return {"rule": "nonnegative-combination/v1", "subject": subject, "weights": weights}

    proof = cert(base, [1, 1, 1])
    good_wire = encode(proof)
    cases = [
        ("direct", base, proof, "checked_unsat"),
        ("weighted", weighted, cert(weighted, [1, 2, 1]), "checked_unsat"),
        ("regenerated_order", reversed_rows, cert(reversed_rows, [1, 1, 1]), "checked_unsat"),
        ("stale_scope", dict(base, context="new-context"), proof, "refused_checker"),
        ("changed_order", reversed_rows, proof, "refused_checker"),
        ("changed_coefficient", dict(base, rows=[[1, 0, 1], [0, 1, 2], [-1, -2, -4]]), proof,
         "refused_checker"),
        ("changed_polarity", other, proof, "refused_checker"),
        ("unsupported_polarity", other, cert(other, [1, 1, 1]), "refused_checker"),
        ("short_weights", base, cert(base, [1, 1]), "refused_checker"),
        ("extra_weights", base, cert(base, [1, 1, 1, 0]), "refused_checker"),
        ("missing_cancellation", base, cert(base, [0, 1, 1]), "refused_checker"),
        ("zero_sum", base, cert(base, [0, 0, 0]), "refused_checker"),
        ("nonnegative_bound", boundary, cert(boundary, [1, 1, 1]), "refused_checker"),
        ("fractional_model", fractional, cert(fractional, [1, 1, 0, 0]), "refused_checker"),
        ("negative_weight", negative, cert(negative, [1, -1]), "refused_checker"),
        ("unknown_rule", base, dict(proof, rule="foreign-trust"), "refused_wire"),
        ("duplicate_key", base, good_wire.replace('"weights":', '"weights":[0,0,0],"weights":'), "refused_wire"),
        ("boolean_weight", base, cert(base, [True, 1, 1]), "refused_wire"),
        ("fractional_weight", base, cert(base, [1.0, 1, 1]), "refused_wire"),
        ("oversized_integer", base, cert(base, [33, 1, 1]), "refused_wire"),
        ("too_many_weights", base, cert(base, [1] * 9), "refused_wire"),
        ("too_many_rows", dict(base, rows=base["rows"] * 3), proof, "refused_wire"),
        ("unknown_profile", dict(base, profile="unrecognised"), proof, "refused_wire"),
        ("truncated_query", encode(base)[:-1], proof, "refused_wire"),
        ("oversized_input", base, good_wire + " " * BYTE_LIMIT, "refused_wire"),
        ("trailing_data", base, good_wire + " 0", "refused_wire"),
        ("truncated_input", base, good_wire[:-1], "refused_wire"),
        ("missing_proof", base, None, "no_certificate"),
    ]
    oracles = {
        "direct": (base, None),
        "weighted": (weighted, None),
        "nonnegative_bound": (boundary, [1, 2, 1]),
        "fractional_model": (fractional, [1, 0, 2]),
        "negative_weight": (negative, [0, 0, 1]),
    }
    return cases, oracles


def lean_rows(rows):
    """Represent the admitted typed row triples in Lean source."""
    return "[" + ", ".join(f"⟨{x}, {y}, {upper}⟩" for x, y, upper in rows) + "]"


def lean_query(q):
    """Build the admitted typed query with a fixed two-variable semantics."""
    return f'⟨"{q["context"]}", .{q["polarity"]}, {lean_rows(q["rows"])}⟩'


def fixtures(cases, oracles):
    """Generate proof obligations and run values for the same accepted wire inputs."""
    lines = ["import LinearCertificate", "open LinearCertificate", "set_option maxRecDepth 4000"]
    for name, (q, witness) in oracles.items():
        rows = lean_rows(q["rows"])
        if witness is None:
            lines += [
                f"theorem oracle_{name} (u v d : Int) (positive : 0 < d)",
                f"    (model : ∀ r ∈ ({rows} : List Row), Holds u v d r) : False := by",
                "  simp [Holds] at model",
                "  omega",
            ]
        else:
            u, v, denominator = witness
            lines += [f"theorem oracle_{name} : 0 < ({denominator} : Int) ∧",
                      f"    (∀ r ∈ ({rows} : List Row), Holds {u} {v} {denominator} r) := by",
                      "  simp [Holds]"]
        lines.append(f"#print axioms oracle_{name}")
    records = {}
    definitions = []
    for name, expected, transport, wanted in cases:
        query_wire = expected if type(expected) is str else encode(expected)
        cert_wire = transport if type(transport) is str or transport is None else encode(transport)
        record = {"expected_query": query_wire, "certificate_wire": cert_wire, "expected": wanted}
        records[name] = record
        try:
            q = query(parse(query_wire))
            if cert_wire is None:
                record["disposition"] = "no_certificate"
                continue
            cert = certificate(parse(cert_wire))
        except ValueError as error:
            record.update(disposition="refused_wire", reason=str(error))
            assert wanted == "refused_wire", name
            continue
        definitions.append(name)
        lines += [
            f"def q_{name} : Query := {lean_query(q)}",
            f"def c_{name} : Certificate := ⟨{lean_query(cert['subject'])}, {cert['weights']}⟩",
            f"theorem decision_{name} : check q_{name} c_{name} = {str(wanted == 'checked_unsat').lower()} := by decide",
            f"#print axioms decision_{name}",
        ]
    lines.append("def main : IO Unit := do")
    lines.extend(f'  IO.println s!"{name},{{check q_{name} c_{name}}}"' for name in definitions)
    return "\n".join(lines) + "\n", records


def solver_wire(q):
    """Emit direct SMT-LIB solely for the optional differential comparison."""
    def number(n):
        return str(n) if n >= 0 else f"(- {-n})"

    rows = [f"(assert (<= (+ (* {number(x)} x) (* {number(y)} y)) {number(upper)}))"
            for x, y, upper in q["rows"]]
    return "\n".join(["(set-logic QF_LRA)", "(declare-const x Real)", "(declare-const y Real)",
                      *rows, "(check-sat)"]) + "\n"


def optional_comparison(z3, cvc5, oracles):
    """Compare solver outcomes against independently checked fixture labels."""
    comparison = {}
    for name, (q, witness) in oracles.items():
        wire = solver_wire(q)
        label = "unsat" if witness is None else "sat"
        results = {}
        for solver, command in (("z3", [z3, "-in", "-smt2"]), ("cvc5", [cvc5, "--lang=smt2"])):
            result = subprocess.run(command, input=wire, timeout=10, text=True, capture_output=True)
            assert result.returncode == 0 and not result.stderr and result.stdout == label + "\n", result
            results[solver] = result.stdout.strip()
        comparison[name] = {"smt2": wire, "witness_numerators_and_denominator": witness,
                            "oracle": label, "external_verdicts": results}
    return comparison


def identity(path, flags):
    """Record tool version and full executable fingerprint."""
    version = subprocess.check_output([path, *flags], text=True, timeout=10).splitlines()[0]
    with path.open("rb") as handle:
        return {"version": version, "sha256": file_digest(handle, "sha256").hexdigest()}


def main():
    """Check the exact typed inputs with the kernel and record every comparison."""
    cli = argparse.ArgumentParser(description=__doc__)
    for tool in ("lean", "z3", "cvc5"):
        cli.add_argument(tool, type=lambda p: Path(p).resolve(strict=True))
    tools = cli.parse_args()
    cases, oracles = cohort()
    fixture, records = fixtures(cases, oracles)
    model = (HERE / "LinearCertificate.lean").read_bytes()
    with TemporaryDirectory(prefix="llmlang-linear-cert-") as tmp:
        root = Path(tmp)
        (root / "LinearCertificate.lean").write_bytes(model)
        (root / "Cases.lean").write_text(fixture)
        model_run = subprocess.run([tools.lean, "-DwarningAsError=true", "-o", "LinearCertificate.olean",
                                    "LinearCertificate.lean"], cwd=root,
                                   check=True, timeout=30, text=True, capture_output=True)
        case_run = subprocess.run([tools.lean, "-DwarningAsError=true", "--run", "Cases.lean"],
                                  cwd=root, env=os.environ | {"LEAN_PATH": tmp},
                                  check=True, timeout=30, text=True, capture_output=True)
    assert not model_run.stderr and not case_run.stderr
    axioms = [line for line in (model_run.stdout + case_run.stdout).splitlines() if line.startswith("'")]
    missing = {name for name, record in records.items() if "disposition" not in record}
    assert len(axioms) == 3 + len(oracles) + len(missing)
    for line in axioms:
        mentioned = set(re.findall(r"\[([^\]]+)\]", line)[0].split(", ")) if "[" in line else set()
        assert mentioned <= {"propext", "Classical.choice", "Quot.sound"}, line
    for line in case_run.stdout.splitlines():
        if line.startswith("'"):
            continue
        name, result = line.split(",")
        assert name in missing and result in ("true", "false")
        missing.remove(name)
        records[name]["disposition"] = "checked_unsat" if result == "true" else "refused_checker"
    assert not missing
    assert all(r["expected"] == r["disposition"] for r in records.values())
    comparisons = optional_comparison(tools.z3, tools.cvc5, oracles)
    print(json.dumps({
        "repository_baseline": BASELINE,
        "host": {"machine": platform.machine(), "os": platform.system(), "python": platform.python_version()},
        "tool_fingerprints": {name: identity(getattr(tools, name), flags)
                              for name, flags in (("lean", ["--version"]), ("z3", ["--version"]),
                                                  ("cvc5", ["--version"]))},
        "source_sha256": sha256(model).hexdigest(),
        "fixture_lean_sha256": sha256(fixture.encode()).hexdigest(),
        "generated_fixture_lean": fixture,
        "lean_axiom_reports": axioms,
        "wire_limits": {"bytes_per_document": BYTE_LIMIT, "rows_or_weights": ROW_LIMIT,
                        "maximum_absolute_integer": INTEGER_LIMIT},
        "dispositions": Counter(r["disposition"] for r in records.values()),
        "optional_direct_comparison": comparisons,
        "case_results": records,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
