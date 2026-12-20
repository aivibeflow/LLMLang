"""Replay all four-bit checked add and left-shift observations."""

import argparse
from collections import Counter
from hashlib import file_digest, sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import subprocess

HERE = Path(__file__).resolve().parent
BASELINE = "9681fe4440fd0113485a8b3e98f682af66f91681"
OPERATIONS = ("signed_add", "unsigned_add", "signed_shift", "unsigned_shift")
FIELDS = (
    "a", "b", "add_word", "add_signed_overflow", "add_unsigned_overflow", "shift_word",
    "shift_invalid", "shift_signed_overflow", "shift_unsigned_overflow",
)
PREFIX = """(set-logic QF_BV)
(set-option :produce-models true)
(declare-const a (_ BitVec 4))
(declare-const b (_ BitVec 4))
(define-fun add_word () (_ BitVec 4) (bvadd a b))
(define-fun add_signed_overflow () Bool
    (distinct ((_ sign_extend 1) add_word) (bvadd ((_ sign_extend 1) a) ((_ sign_extend 1) b))))
(define-fun add_unsigned_overflow () Bool
    (distinct ((_ zero_extend 1) add_word) (bvadd ((_ zero_extend 1) a) ((_ zero_extend 1) b))))
(define-fun shift_word () (_ BitVec 4) (bvshl a b))
(define-fun shift_invalid () Bool (bvuge b #x4))
(define-fun shift_signed_overflow () Bool
    (distinct ((_ sign_extend 4) shift_word) (bvshl ((_ sign_extend 4) a) ((_ zero_extend 4) b))))
(define-fun shift_unsigned_overflow () Bool
    (distinct ((_ zero_extend 4) shift_word) (bvshl ((_ zero_extend 4) a) ((_ zero_extend 4) b))))
"""


def encode_trials(prefix, pairs):
    """Produce one complete SMT-LIB request with separately scoped concrete pairs."""
    rows = [prefix.rstrip()]
    for a, b in pairs:
        rows.extend(("(push 1)", f"(assert (= a #x{a:x}))", f"(assert (= b #x{b:x}))",
                     "(check-sat)", f"(get-value ({' '.join(FIELDS)}))", "(pop 1)"))
    return "\n".join([*rows, "(exit)", ""])


def normalized_value(field, value):
    """Read only a value of exactly the expected width or Boolean sort."""
    if field in {"a", "b", "add_word", "shift_word"}:
        if re.fullmatch(r"#b[01]{4}", value):
            return int(value[2:], 2)
        if re.fullmatch(r"#x[0-9a-fA-F]", value):
            return int(value[2:], 16)
    elif value in {"true", "false"}:
        return value == "true"
    raise ValueError(f"invalid value for {field}")


def parse_transcript(output, pairs):
    """Require exact model cardinality, name/order, value sorts and pair binding."""
    pair_list = "".join(rf"\s*\({field}\s+([^\s()]+)\)" for field in FIELDS)
    model = re.compile(rf"\s*sat\s+\({pair_list}\s*\)")
    position = 0
    observations = []
    for a, b in pairs:
        found = model.match(output, position)
        if found is None:
            raise ValueError("missing or malformed model")
        position = found.end()
        values = {name: normalized_value(name, item)
                  for name, item in zip(FIELDS, found.groups(), strict=True)}
        if (values["a"], values["b"]) != (a, b):
            raise ValueError("model operand mismatch")
        observations.append(values)
    if output[position:].strip():
        raise ValueError("extra solver output")
    return observations


def reconstruct(model):
    """Recover four tagged outcomes without using a wrapped word on a failed path."""
    def computed(kind, word):
        return ["overflow"] if model[f"{kind}_overflow"] else ["value", model[word]]

    shifts = [["invalid_count"], ["invalid_count"]] if model["shift_invalid"] else [
        computed("shift_signed", "shift_word"), computed("shift_unsigned", "shift_word")
    ]
    return [computed("add_signed", "add_word"), computed("add_unsigned", "add_word"), *shifts]


def arithmetic_oracle(a, b):
    """Independently classify mathematical arithmetic before encoding successful words."""
    def signed(n):
        return n if n < 8 else n - 16

    def bounded(value, minimum, maximum):
        return ["value", value % 16] if minimum <= value <= maximum else ["overflow"]

    sums = [bounded(signed(a) + signed(b), -8, 7), bounded(a + b, 0, 15)]
    if b >= 4:
        return [*sums, ["invalid_count"], ["invalid_count"]]
    return [*sums, bounded(signed(a) * 2 ** b, -8, 7), bounded(a * 2 ** b, 0, 15)]


def solver_observations(command, wire, pairs):
    """Execute the optional solver once and replay every concrete response."""
    proc = subprocess.run(command, input=wire, text=True, capture_output=True, timeout=15)
    if proc.returncode or proc.stderr:
        raise ValueError(f"solver did not complete cleanly: {proc.stderr}")
    return parse_transcript(proc.stdout, pairs), sha256(proc.stdout.encode()).hexdigest()


def mutation_cases():
    """Select fixed witness pairs that distinguish plausible incorrect encodings."""
    unsigned_as_signed = PREFIX.replace(
        "(distinct ((_ sign_extend 1) add_word) (bvadd ((_ sign_extend 1) a) ((_ sign_extend 1) b)))",
        "(distinct ((_ zero_extend 1) add_word) (bvadd ((_ zero_extend 1) a) ((_ zero_extend 1) b)))",
    )
    no_count_check = PREFIX.replace("(bvuge b #x4)", "false")
    truncated_shift = PREFIX.replace(
        "(distinct ((_ sign_extend 4) shift_word) (bvshl ((_ sign_extend 4) a) ((_ zero_extend 4) b)))",
        "false",
    )
    return {
        "unsigned_test_as_signed_loses_signed_overflow": (unsigned_as_signed, (7, 1), [0]),
        "unsigned_test_as_signed_invents_signed_overflow": (unsigned_as_signed, (15, 1), [0]),
        "shift_without_count_guard": (no_count_check, (0, 4), [2, 3]),
        "post_truncation_shift_test": (truncated_shift, (4, 1), [2]),
    }


def check_malformed_width(command):
    """Ensure the actual solver cannot supply a usable value from a width-mismatched request."""
    wire = PREFIX + "(assert (= a ((_ zero_extend 1) b)))\n(check-sat)\n"
    proc = subprocess.run(command, input=wire, text=True, capture_output=True, timeout=15)
    diagnostic = proc.stdout + proc.stderr
    assert "(error " in diagnostic or "error:" in diagnostic.lower(), diagnostic
    try:
        parse_transcript(proc.stdout, [(0, 0)])
    except ValueError:
        return {"request": wire, "exit": proc.returncode, "stdout": proc.stdout, "stderr": proc.stderr}
    raise AssertionError("accepted the malformed-width request")


def identity(path):
    """Capture exact executable identity and version."""
    with path.open("rb") as handle:
        digest = file_digest(handle, "sha256").hexdigest()
    version = subprocess.check_output([path, "--version"], text=True, timeout=10).splitlines()[0]
    return {"version": version, "sha256": digest}


def main():
    """Cross-check Lean, mathematical Python and two exact bounded solver transcripts."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("lean", "z3", "cvc5"):
        parser.add_argument(tool, type=lambda value: Path(value).resolve(strict=True))
    opts = parser.parse_args()
    module = HERE / "CheckedBoundary.lean"
    proof = subprocess.run([opts.lean, "-DwarningAsError=true", module], text=True,
                           capture_output=True, check=True, timeout=30)
    axioms = proof.stdout.strip().splitlines()
    assert not proof.stderr and len(axioms) == 4
    assert all(re.fullmatch(
        r"'TinyCheckedBV\.(?:signed|unsigned)_(?:add|shift)_exact' depends on axioms: \[propext, Classical.choice, Quot.sound\]",
        line,
    ) for line in axioms)
    pairs = list(product(range(16), repeat=2))
    wire = encode_trials(PREFIX, pairs)
    oracle = [arithmetic_oracle(a, b) for a, b in pairs]
    commands = {"z3": [opts.z3, "-in", "-smt2"],
                "cvc5": [opts.cvc5, "--lang=smt2", "--incremental"]}
    solvers = {}
    for name, command in commands.items():
        rows, stdout_digest = solver_observations(command, wire, pairs)
        assert list(map(reconstruct, rows)) == oracle, name
        assert all(row["add_word"] == (a + b) % 16 and row["shift_word"] == (a * 2 ** b) % 16
                   for (a, b), row in zip(pairs, rows, strict=True)), name
        synthetic_model = "sat (" + " ".join(
            f"({key} " + (f"#x{value:x}" if type(value) is int else str(value).lower()) + ")"
            for key, value in rows[0].items()
        ) + ")"
        assert parse_transcript(synthetic_model, [(0, 0)]) == [rows[0]]
        controls = {
            "stale_operand_pair": (synthetic_model, [(1, 0)], "model operand mismatch"),
            "wrong_model_width": (
                synthetic_model.replace("(a #x0)", "(a #b00000)"), [(0, 0)], "invalid value for a"),
            "trailing_diagnostic": (synthetic_model + '\n(error "stale")', [(0, 0)], "extra solver output"),
        }
        decoder_refusals = {}
        for label, (reply, proposed_pairs, expected_reason) in controls.items():
            try:
                parse_transcript(reply, proposed_pairs)
            except ValueError as reason:
                assert str(reason) == expected_reason
                decoder_refusals[label] = str(reason)
            else:
                raise AssertionError(f"accepted an invalid model: {label}")
        solvers[name] = {"rows": [list(row.values()) for row in rows],
                         "stdout_sha256": stdout_digest,
                         "decoder_refusals": decoder_refusals,
                         "malformed_width_control": check_malformed_width(command)}
        mutants = {}
        for label, (prefix, pair, expected_differences) in mutation_cases().items():
            assert prefix != PREFIX, label
            request = encode_trials(prefix, [pair])
            actual_rows, digest = solver_observations(command, request, [pair])
            actual, expected = reconstruct(actual_rows[0]), arithmetic_oracle(*pair)
            differences = [i for i, pair in enumerate(zip(actual, expected, strict=True)) if pair[0] != pair[1]]
            assert differences == expected_differences, (label, actual, expected)
            mutants[label] = {"operands": pair, "expected": expected, "actual": actual,
                              "different_operations": [OPERATIONS[i] for i in differences],
                              "request": request, "stdout_sha256": digest}
        solvers[name]["mutations"] = mutants
    print(json.dumps({
        "repository_baseline": BASELINE,
        "profile": {"word_bits": 4, "shift_counts": "unsigned values 0 through 3 only",
                    "shift_widened_bits": 8, "addition_widened_bits": 5},
        "matrix_bound": {"ordered_pairs": len(pairs), "tagged_outcomes_per_pair": 4},
        "host": {"machine": platform.machine(), "os": platform.system(), "python": platform.python_version()},
        "tools": {name: identity(getattr(opts, name)) for name in ("lean", "z3", "cvc5")},
        "lean_module_sha256": sha256(module.read_bytes()).hexdigest(),
        "lean_axioms": axioms,
        "base_smtlib_prefix": PREFIX,
        "base_smtlib_program_sha256": sha256(wire.encode()).hexdigest(),
        "concrete_pair_order": pairs,
        "model_field_order": FIELDS,
        "outcome_order": OPERATIONS,
        "outcome_counts": {op: Counter(row[i][0] for row in oracle) for i, op in enumerate(OPERATIONS)},
        "different_signed_unsigned_tags": {
            "add": sum(row[0][0] != row[1][0] for row in oracle),
            "shift": sum(row[2][0] != row[3][0] for row in oracle),
        },
        "independent_math_oracle_rows": oracle,
        "solver_results": solvers,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
