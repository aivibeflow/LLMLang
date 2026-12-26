"""Audit exact submitted bodies and ABI observations against independent finite semantics."""

import argparse
from collections import Counter
from gzip import decompress
from hashlib import sha256
from itertools import permutations, product
import json
from pathlib import Path
import runpy


BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
ALPHABET = (-1, 0, 1)
DOMAIN = set(product(range(4), ALPHABET, ALPHABET, ALPHABET))
GLOBALS = {"__builtins__": {}}
ROLES = ("reference", "deduplicate", "reverse")


def logical(carrier):
    """Drop exact carrier padding."""
    return tuple(carrier[1:carrier[0] + 1])


def decode(code):
    """Decode the four radix-4 fields independently of the source arithmetic."""
    assert type(code) is int and 0 <= code < 256
    size, tail = divmod(code, 64)
    first, tail = divmod(tail, 16)
    second, third = divmod(tail, 4)
    digits = (first, second, third)
    assert all(digits[index] for index in range(size)) and not any(digits[size:])
    return tuple(digit - 2 for digit in digits[:size])


def shape(word, result):
    """Compare the two original O1 consequences independently."""
    return (all(left <= right for left, right in zip(result, result[1:])),
            Counter(result) == Counter(word))


def oracle(word, variant):
    """Select the unique independently admitted ordering from all mathematical permutations."""
    cells = tuple(set(word)) if variant == "deduplicate" else word
    accepted = {candidate for candidate in permutations(cells)
                if (all(left <= right for left, right in zip(candidate, candidate[1:]))
                    if variant != "reverse" else all(left >= right for left, right in zip(candidate, candidate[1:])))}
    selected, = accepted
    return selected


def summarize(raw_rows, variant):
    """Require full finite coverage, exact shape, and stable outputs under carrier padding."""
    rows = {}
    words, order_errors, permutation_errors = set(), set(), set()
    order_by_length, permutation_by_length = Counter(), Counter()
    for *inputs, code in raw_rows:
        values = tuple(inputs)
        word = logical(values)
        actual = decode(code)
        assert actual == oracle(word, variant), (variant, values, actual)
        assert values not in rows
        rows[values] = actual
        words.add(word)
        ordered, permutation = shape(word, actual)
        if not ordered:
            order_errors.add(word)
            order_by_length[len(word)] += 1
        if not permutation:
            permutation_errors.add(word)
            permutation_by_length[len(word)] += 1
    assert rows.keys() == DOMAIN and len(words) == 40

    def witness(errors):
        if not errors:
            return None
        word = min(errors, key=lambda values: (len(values), values))
        return {"input": word, "output": oracle(word, variant)}

    return {"cases": len(rows), "words": len(words),
            "order": {"carriers": sum(order_by_length.values()), "words": len(order_errors),
                      "by_length": order_by_length, "first_witness": witness(order_errors)},
            "permutation": {"carriers": sum(permutation_by_length.values()), "words": len(permutation_errors),
                            "by_length": permutation_by_length, "first_witness": witness(permutation_errors)}}


def wire_material(archive, name):
    """Read precise backend bytes, including raw mixed line endings from forwarding wrappers."""
    path = archive / name
    data = path.read_bytes() if path.exists() else decompress(path.with_name(name + ".gz").read_bytes())
    assert sha256(data).hexdigest() == path.stem
    return data


def procedure(text, name):
    """Extract only the matched emitted procedure."""
    header, code = text.split(f"procedure {name}(", 1)[1].split("\n{\n", 1)
    return header, code.split("\n}\n", 1)[0]


def check_wire(row, archive, parse, execute, variant):
    """Compare every admitted emitted body and query with the mathematical roster."""
    subject = row["subject"]
    proof = row["report"]["result"]["report"]
    wanted = "VERIFIED" if variant == "reference" else "REJECTED"
    assert proof["status"] == wanted
    assert row["gate"] == ("published" if wanted == "VERIFIED" else "VerificationFailed")
    assert (row["snapshot"] is not None) == (variant == "reference")
    roles = {item["obligation"]["kind"]: item for item in row["report"]["runs"]}
    assert {key: item["status"] for key, item in roles.items()} == {
        "body_conformance": wanted, "public_refinement": "VERIFIED",
    }
    check, = proof["checks"]
    identifiers = proof["identities"][check["function"]]
    assert identifiers["implementation_hash"] == subject["implementation"]
    assert identifiers["provided_contract_hash"] == identifiers["required_or_public_contract_hash"] == subject["contract"]
    text = wire_material(archive, proof["boogie_source_sha256"] + ".bpl").decode()
    body_header, body = procedure(text, check["body_procedure"])
    refinement_header, refinement = procedure(text, check["refinement_procedure"])

    def clauses(header, kind):
        prefix = kind + " "
        return [line[len(prefix):-1] for source in header.splitlines() if (line := source.strip()).startswith(prefix)]

    requires = clauses(body_header, "requires")
    assert requires == clauses(refinement_header, "requires")
    guarantees = [line for line in clauses(body_header, "ensures") if "result_error == 0" in line]
    guarantee, = guarantees
    assert refinement.count(guarantee) == 2
    compiled = parse["formula"](guarantee)
    guards = [parse["formula"](text) for text in requires]
    statements = parse["statements"](body)
    result_rows = []
    for values in product(range(-1, 5), range(-2, 3), range(-2, 3), range(-2, 3)):
        arguments = {f"arg_{index}": value for index, value in enumerate(values)}
        admits = all(eval(guard, GLOBALS, arguments) for guard in guards)
        assert admits == (values in DOMAIN)
        if admits:
            output, error = execute(statements, values)
            assert error == 0
            expected = oracle(logical(values), "reference")
            candidate, = [number for number in range(256) if eval(compiled, GLOBALS,
                            dict(arguments, result_value=number, result_error=0))]
            assert decode(candidate) == expected
            assert eval(compiled, GLOBALS, dict(arguments, result_value=output, result_error=error)) == (
                shape(logical(values), decode(output)) == (True, True))
            result_rows.append([*values, output])
    observed = summarize(result_rows, variant)
    if variant != "reference":
        failure, = row["report"]["failures"]
        witnessed = failure["evidence"]
        assert witnessed["status"] == "confirmed-source"
        values = tuple(witnessed["arguments"][name] for name in ("n", "a", "b", "c"))
        actual = decode(witnessed["observed_outcome"]["value"])
        assert values in DOMAIN and actual == oracle(logical(values), variant)
        assert witnessed["observed_outcome"]["error"] is None and shape(logical(values), actual) != (True, True)
        observed["proof_witness"] = {"carrier": values, "output": actual}
    return observed


def audit(args):
    """Join ordinary classifications, exact backend inputs and native finite results."""
    def read_receipt(path):
        content = path.read_bytes()
        return json.loads(decompress(content) if path.suffix == ".gz" else content)

    raw = read_receipt(args.receipt)
    short = read_receipt(args.short_circuit)
    initial = read_receipt(args.initial)
    for receipt in (raw, short, initial):
        for name in receipt["wire"]:
            wire_material(args.archive, name)
    helpers = {}
    for relative in ("POB015-DEFINED-DIVISION-01/check.py", "POB-037-COMMIT-MARKER/audit.py"):
        path = f"{BENCH}/{relative}"
        helper = args.checkout / path
        assert sha256(helper.read_bytes()).hexdigest() == raw["sources"][path]
        helpers[relative] = runpy.run_path(str(helper))
    parse = helpers["POB015-DEFINED-DIVISION-01/check.py"]
    execute = helpers["POB-037-COMMIT-MARKER/audit.py"]["execute"]
    scalar, typed = {}, {}
    for role in ROLES:
        scalar[role] = check_wire(raw["claims"]["scalar_" + role], args.archive, parse, execute, role)
        rejected = raw["claims"]["slice_" + role]
        assert rejected["authoring_error"]["code"] == "ValidationFailed"
        assert "unsupported scalar expression" in rejected["authoring_error"]["message"]
        assert "report" not in rejected and "gate" not in rejected
        row = short["claims"]["slice_" + role]
        proof = row["report"]["result"]["report"]
        assert proof["status"] == "UNSUPPORTED" and row["gate"] == "VerificationFailed" and row["snapshot"] is None
        checks = {check["kind"]: check for check in proof["floating_checks"]}
        assert {kind: check["status"] for kind, check in checks.items()} == {
            "body_conformance": "UNSUPPORTED", "public_refinement": "VERIFIED",
        }
        assert checks["body_conformance"]["implementation_hash"] == row["subject"]["implementation"]
        assert checks["body_conformance"]["contract_hash"] == row["subject"]["contract"]
        typed[role] = {"short_circuit_proof": checks["body_conformance"]["diagnostic"],
                       "nested_authoring": rejected["authoring_error"]["message"]}
    assert raw["native"]["report"]["report"]["status"] == "NO_OBLIGATIONS"
    assert short["native"]["report"]["report"]["status"] == "NO_OBLIGATIONS"
    native = {}
    for level, observations in raw["native"]["modes"].items():
        slice_observations = short["native"]["modes"][level]
        assert observations["verification_status"] == slice_observations["verification_status"] == "unchecked"
        rows_by_name = observations["rows"] | {
            name: rows for name, rows in slice_observations["rows"].items() if name.startswith("slice_")
        }
        native[level] = {name: summarize(rows, name.removeprefix("scalar_").removeprefix("slice_"))
                         for name, rows in rows_by_name.items()}
    historical = {}
    for label, run in (("initial", initial), ("short_circuit", short)):
        historical[label] = {key: row.get("authoring_error", {}).get("message") or row["report"]["result"]["report"]["status"]
                             for key, row in run["claims"].items()}
    return {"native": native, "historical_strong": historical, "scalar": scalar, "typed": typed}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "receipt", "archive"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--short-circuit", required=True, type=Path)
    parser.add_argument("--initial", required=True, type=Path)
    print(json.dumps(audit(parser.parse_args()), sort_keys=True, indent=2))
