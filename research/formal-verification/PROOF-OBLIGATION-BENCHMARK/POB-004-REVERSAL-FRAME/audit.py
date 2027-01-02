"""Recompute reversal and frame observations from bytes and finite independently enumerated cases."""
import argparse
from collections import Counter
import gzip
import hashlib
import itertools
import json
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
PARSER = "POB015-DEFINED-DIVISION-01/check.py"
EXECUTOR = "POB-037-COMMIT-MARKER/audit.py"
GLOBALS = {"__builtins__": {}}
CARRIER = {
    (n, left, right, *cells) for n in range(4)
    for left in range(n + 1) for right in range(left, n + 1)
    for cells in itertools.product((-1, 0, 1), repeat=3)
}
SLICES = ("slice_ref", "slice_whole", "slice_frame")
FIELDS = ("n", "start", "end", "a", "b", "c")


def pinned(root, name):
    path = f"{BENCH}/{name}"
    original = subprocess.check_output(["git", "show", f"{PLAN['baseline']}:{path}"], cwd=root)
    assert original == (root / path).read_bytes()
    return runpy.run_path(str(root / path))


def unpack(number):
    assert 0 <= number <= 26
    return (number // 9 - 1, number % 9 // 3 - 1, number % 3 - 1)


def oracle(values, kind):
    n, low, high, *cells = values
    if kind == "whole":
        return tuple(cells[n - index - 1] if index < n else cells[index] for index in range(3))
    permutation = tuple(cells[low + high - index - 1] if low <= index < high else cells[index]
                        for index in range(3))
    if kind == "frame":
        outside = next((index for index in range(n) if not low <= index < high), None)
        return tuple(0 if index == outside else cell for index, cell in enumerate(permutation))
    return permutation


def compare_rows(rows, kind):
    assert set(rows) == CARRIER and len(rows) == 540
    cases = {}
    carriers = Counter()
    logical_counts = Counter()
    for values, bits in rows.items():
        n, low, high, *physical = values
        expected = oracle(values, "ref")
        actual = unpack(bits)
        assert actual == oracle(values, kind), (kind, values, actual)
        assert actual[n:] == tuple(physical[n:])
        inside = any(actual[index] != expected[index] for index in range(low, high))
        outside = any(actual[index] != expected[index] for index in range(n) if not low <= index < high)
        flags = {"inside": inside, "outside": outside, "any": inside or outside, "both": inside and outside}
        logical = (n, low, high, *physical[:n])
        prior = cases.setdefault(logical, (actual[:n], flags))
        assert prior == (actual[:n], flags)
        carriers.update({key: int(value) for key, value in flags.items()})
    assert len(cases) == 334
    assert len({(n, *cells) for n, _, _, *cells in cases}) == 40
    for _, flags in cases.values():
        logical_counts.update({key: int(value) for key, value in flags.items()})
    for scope, actual in (("carrier", carriers), ("logical", logical_counts)):
        if kind != "ref":
            key = f"{'whole_mutant' if kind == 'whole' else 'outside_only'}_{scope}"
            assert actual == PLAN["expected_counts"][key], (scope, kind, actual)
        else:
            assert sum(actual.values()) == 0
    return {"carrier": carriers, "logical": logical_counts}


def packed_proof(raw, archive, parser, evaluate, mutant):
    proof = raw["proof"]
    assert raw["gate"] == ("VerificationFailed" if mutant else "published")
    assert proof["report"]["status"] == ("REJECTED" if mutant else "VERIFIED")
    assert {row["obligation"]["kind"]: row["status"] for row in proof["runs"]} == {
        "body_conformance": "REJECTED" if mutant else "VERIFIED", "public_refinement": "VERIFIED"}
    wire = (archive / (proof["report"]["boogie_source_sha256"] + ".bpl")).read_text()
    check, = proof["report"]["checks"]
    identity = proof["report"]["identities"][check["function"]]
    assert identity["implementation_hash"] == raw["graph"]["implementation"]
    assert identity["provided_contract_hash"] == identity["required_or_public_contract_hash"] == raw["graph"]["contract"]
    header, body = wire.split("procedure " + check["body_procedure"] + "(", 1)[1].split("\n{\n", 1)
    refinement_header, refinement = wire.split(
        "procedure " + check["refinement_procedure"] + "(", 1)[1].split("\n{\n", 1)
    conditions = [line.strip()[9:-1] for line in header.splitlines() if line.strip().startswith("requires ")]
    assert conditions == [line.strip()[9:-1] for line in refinement_header.splitlines()
                           if line.strip().startswith("requires ")]
    guarantee, = [line.strip()[8:-1] for line in header.splitlines()
                  if line.strip().startswith("ensures ") and "result_error == 0" in line]
    assert refinement.split("\n}\n", 1)[0].count(guarantee) == 2
    guards = [parser["formula"](condition) for condition in conditions]
    goal = parser["formula"](guarantee)
    code = parser["statements"](body.split("\n}\n", 1)[0])
    result = {}
    diagnostic = itertools.product(range(-1, 5), range(-1, 5), range(-1, 5), *([range(-2, 3)] * 3))
    for values in diagnostic:
        operands = {f"arg_{index}": value for index, value in enumerate(values)}
        admitted = all(eval(guard, GLOBALS, operands) for guard in guards)
        assert admitted == (values in CARRIER)
        if admitted:
            observed, error = evaluate(code, values)
            assert error == 0
            passed = eval(goal, GLOBALS, dict(operands, result_value=observed, result_error=error))
            assert passed == (unpack(observed) == oracle(values, "ref"))
            result[values] = observed
    summary = compare_rows(result, "whole" if mutant else "ref")
    if mutant:
        failure, = proof["failures"]
        evidence = failure["evidence"]
        values = tuple(evidence["arguments"][field] for field in FIELDS)
        assert evidence["status"] == "confirmed-source" and evidence["observed_outcome"]["error"] is None
        assert evidence["observed_outcome"]["value"] == result[values]
        summary["counterexample"] = {"input": values, "expected": oracle(values, "ref"),
                                     "observed": unpack(result[values])}
    return summary


def check_frame(raw, wire):
    reference, mutant = (raw["frames"][name] for name in ("record_ref", "record_frame"))
    assert reference["rules"] == mutant["rules"]
    assert reference["gate"] == "published" and mutant["gate"] == "VerificationFailed"
    good = {row["rule_hash"]: row for row in reference["proof"]["report"]["state_mutation_checks"]}
    bad = {row["rule_hash"]: row for row in mutant["proof"]["report"]["state_mutation_checks"]}
    assert len(good) == 2 and set(good) == set(bad)
    failed, = [row for row in bad.values() if row["status"] == "REJECTED"]
    passed, = [row for row in bad.values() if row["status"] == "VERIFIED"]
    assert all(row["status"] == "VERIFIED" and row["writes"] == [["a"], ["b"]] for row in good.values())
    assert all(row["writes"] == [["a"], ["b"], ["c"]] and row["reads"] == [["a"], ["b"]] for row in bad.values())
    before, after = failed["before"], failed["after"]
    assert (after["a"], after["b"]) == (before["b"], before["a"])
    assert after["c"] == 0 and before["c"] != 0
    counterexample, = mutant["proof"]["failures"]
    rejected_rule, = [row for row in counterexample["contract"]["rules"]
                      if row["rule_hash"] == failed["rule_hash"]]
    predicate = rejected_rule["predicate"]
    assert [predicate[side]["path"] for side in ("left", "right")] == [["c"], ["c"]]
    assert [predicate[side]["state"] for side in ("left", "right")] == ["after", "before"]
    assert any("(assert (not (= before_2 before_2)))" in terms and
               "(assert (not (= 0 before_2)))" in terms and
               "(assert (not (and (= before_1 before_1) (= before_0 before_0))))" in terms
               for terms in wire)
    return {"outside": failed["rule_hash"], "inside": passed["rule_hash"], "before": before, "after": after}


def receipt(path, archive, parser, evaluate):
    data = json.loads(gzip.decompress(path.read_bytes()))
    queries = []
    for name, count in data["captures"].items():
        assert count > 0
        file = archive / name
        wire = file.read_bytes() if file.is_file() else gzip.decompress((archive / (name + ".gz")).read_bytes())
        assert hashlib.sha256(wire).hexdigest() == name.split(".")[0]
        if name.endswith(".smt2"):
            queries.append(wire.decode())
    scalar = {name: packed_proof(data["packed"][name], archive, parser, evaluate, name == "scalar_whole")
              for name in ("scalar_ref", "scalar_whole")}
    frame = check_frame(data, queries)
    for name in SLICES:
        refused = data["packed"][name]
        assert refused["authoring"]["code"] == "ValidationFailed"
        assert "expected a floating-point operand" in refused["authoring"]["message"]
        assert "proof" not in refused and "gate" not in refused
        source, = [op["canonical_body"] for op in refused["request"] if op["op"] == "put_function"]
        assert data["native_subjects"][name]["canonicalBody"] == source
    native = {}
    for level, cell in data["native"].items():
        assert cell["verification"] == "unchecked"
        assert cell["columns"] == [*FIELDS, *SLICES] and len(cell["rows"]) == 540
        native[level] = {kind: compare_rows({tuple(row[:6]): row[index] for row in cell["rows"]}, kind)
                         for index, kind in enumerate(("ref", "whole", "frame"), start=6)}
    assert native["O0"] == native["O3"]
    return {"scalar": scalar, "record": frame, "native": native}


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("checkout", type=Path)
    args.add_argument("wire", type=Path)
    args.add_argument("ledgers", type=Path, nargs=2)
    options = args.parse_args()
    parse = pinned(options.checkout, PARSER)
    execute = pinned(options.checkout, EXECUTOR)["execute"]
    first, second = [receipt(path, options.wire, parse, execute) for path in options.ledgers]
    assert first == second
    print(json.dumps(first, indent=2, sort_keys=True))
