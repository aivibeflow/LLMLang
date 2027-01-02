"""Independently audit every budget label, ordinary proof and descriptor history."""
import argparse
import gzip
import hashlib
from itertools import product
import json
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
NAMES = {"ref": "reference", "mut": "mutation", "alt": "alternative"}
GLOBALS = {"__builtins__": {}}


def pinned(root, file):
    name = f"{BENCH}/{file}"
    original = subprocess.check_output(["git", "show", f"{PLAN['baseline']}:{name}"], cwd=root)
    assert (root / name).read_bytes() == original
    return runpy.run_path(str(root / name))


def labels(name, benchmark):
    rows = {}
    for n, b in product(range(4), repeat=2):
        current = min(n, b)
        live = int(name == "mut" and current > 0)
        admitted = n <= b
        o1, o2 = current <= b, current == n and live == 0
        if not admitted:
            category = "outside_assumption"
        elif not o2:
            category = "admitted_negative"
        else:
            category = "admitted_boundary" if n == 0 or n == b else "admitted_normal"
        rows[n, b] = {"input": [n, b], "admitted": admitted, "label": category,
                      "O1": o1, "O2": o2, "failure": admitted and not (o1 and o2),
                      "peak": current, "acquired": current, "live": live}
    assert [([n, b], row["admitted"], row["O1"], row["O2"]) for (n, b), row in rows.items()] == list(
        benchmark(NAMES[name]))
    assert sum(row["failure"] for row in rows.values()) == (6 if name == "mut" else 0)
    return rows


def check_wire(record, wire, mutant, goal, finite, parse, execute):
    expect_negative = goal == "O2" and mutant
    proof = record["proof"]
    report = proof["report"]
    assert report["status"] == ("REJECTED" if expect_negative else "VERIFIED")
    assert record["gate"] == ("VerificationFailed" if expect_negative else "published")
    statuses = {row["obligation"]["kind"]: row["status"] for row in proof["checks"]}
    assert statuses == {"body_conformance": "REJECTED" if expect_negative else "VERIFIED",
                        "public_refinement": "VERIFIED"}
    program = (wire / (report["boogie_source_sha256"] + ".bpl")).read_text()
    check, = report["checks"]
    identity = report["identities"][check["function"]]
    assert identity["implementation_hash"] == record["subject"]["implementation"]
    assert identity["provided_contract_hash"] == identity["required_or_public_contract_hash"] == record["subject"]["contract"]
    header, body = program.split("procedure " + check["body_procedure"] + "(", 1)[1].split("\n{\n", 1)
    refine_header, refinement = program.split("procedure " + check["refinement_procedure"] + "(", 1)[1].split("\n{\n", 1)
    requires = [line.strip()[9:-1] for line in header.splitlines() if line.strip().startswith("requires ")]
    assert requires == [line.strip()[9:-1] for line in refine_header.splitlines()
                        if line.strip().startswith("requires ")]
    ensures, = [line.strip()[8:-1] for line in header.splitlines()
                if line.strip().startswith("ensures ") and "result_error == 0" in line]
    assert refinement.split("\n}\n", 1)[0].count(ensures) == 2
    preconditions = [parse["formula"](condition) for condition in requires]
    postcondition = parse["formula"](ensures)
    code = parse["statements"](body.split("\n}\n", 1)[0])
    admitted_rows = misses = 0
    for n, b, slot in product(range(-1, 5), range(-1, 5), range(-1, 4)):
        inputs = {"arg_0": n, "arg_1": b, "arg_2": slot}
        admitted = all(eval(test, GLOBALS, inputs) for test in preconditions)
        assert admitted == ((n, b) in finite and (slot == 0 if goal == "O1" else
                                                n <= b and slot in (1, 2)))
        if admitted:
            output, error = execute(code, (n, b, slot))
            role = ("peak", "acquired", "live")[slot]
            assert not error and output == finite[n, b][role], (goal, n, b, slot, output)
            expected = output <= b if slot == 0 else output == (n if slot == 1 else 0)
            actual = eval(postcondition, GLOBALS, dict(inputs, result_value=output, result_error=error))
            assert actual == expected
            admitted_rows += 1
            misses += not actual
    assert admitted_rows == (16 if goal == "O1" else 20)
    assert misses == (6 if expect_negative else 0)
    result = {"gate": record["gate"], "roles": statuses, "wire_inputs": admitted_rows, "wire_failures": misses}
    if expect_negative:
        failure, = proof["failures"]
        evidence = failure["evidence"]
        assert evidence["status"] == "confirmed-source"
        witness = evidence["arguments"]
        assert witness["slot"] == 2 and 0 < witness["n"] <= witness["b"] <= 3
        assert evidence["observed_outcome"] == {"error": None, "value": 1}
        result["counterexample"] = witness
    return result


def compare_native(record, outputs, finite):
    n, b, variant = record["input"]
    name = ("ref", "mut", "alt")[variant]
    model = finite[name][n, b]
    acquired, live = model["acquired"], model["live"]
    assert [record[key] for key in ("peak", "acquired", "terminal", "live")] == [acquired, acquired, acquired, live]
    assert outputs[n, b, variant] == 4 * acquired + live
    assert record["open_slots"] == [int(live and slot == acquired - 1) for slot in range(3)]
    expected = [[0, b, 0]]
    if variant == 2:
        expected.append([2, n, 0])
    for slot in range(acquired):
        if variant != 2:
            expected.append([1, 1, slot])
        expected.append([11, slot, slot + 1])
    if not model["admitted"]:
        if variant != 2:
            expected.append([1, 1, acquired])
        expected.append([11, -1, acquired])
    expected.append([5, 7, acquired])
    if variant == 2:
        expected.append([3, 3, acquired])
    remaining = acquired
    for slot in range(acquired - live - 1, -1, -1):
        if variant != 2:
            expected.append([3, slot, remaining])
        remaining -= 1
        expected.append([13, slot, remaining])
    expected.append([4, acquired, live])
    assert record["events"] == expected, (record["input"], record["events"], expected)


def audit(path, wire, parse, evaluate, benchmark):
    receipt = json.loads(gzip.decompress(path.read_bytes()))
    for member in receipt["wire"]:
        path = wire / member
        serialized = path.read_bytes() if path.is_file() else gzip.decompress((wire / (member + ".gz")).read_bytes())
        assert hashlib.sha256(serialized).hexdigest() == member.split(".")[0]
    finite = {name: labels(name, benchmark) for name in NAMES}
    proofs = {goal: {name: check_wire(case, wire, name == "mut", goal, finite[name], parse, evaluate)
                     for name, case in cases.items()} for goal, cases in receipt["finite_proofs"].items()}
    hosted = receipt["strong_hosted"]
    if "authoring" in hosted:
        strong = hosted["authoring"]
        assert strong["code"] == "ValidationFailed" and "expected a floating-point operand" in strong["message"]
        source, = [change["canonical_body"] for change in hosted["request"]
                   if change.get("op") == "put_function" and change.get("id") == "native"]
        assert source == receipt["native_subjects"]["native"]["canonicalBody"]
    else:
        assert hosted["gate"] == "VerificationFailed" and hosted["proof"]["report"]["status"] == "UNSUPPORTED"
        assert hosted["subject"]["canonicalBody"] == receipt["native_subjects"]["native"]["canonicalBody"]
        strong = {"status": "UNSUPPORTED", "gate": hosted["gate"],
                  "reasons": sorted({row["reason"] for row in hosted["proof"]["report"]["unsupported"]})}
    assert receipt["plain_status"] == "ASSUMPTIONS_RECORDED"
    matrix = {}
    for level, build in receipt["native"].items():
        assert build["status"] == "unchecked"
        assert build["observed"]["foreign_executor_entry"] == -1
        for name, rows in build["observed"]["finite"].items():
            assert rows == [[n, b, row["peak"], row["acquired"], row["live"]]
                            for (n, b), row in finite[name].items()]
        results = {tuple(row[:3]): row[3] for row in build["observed"]["outputs"]}
        provider = build["descriptor_scans"]
        assert len(provider) == len(results) == 48
        assert {tuple(record["input"]) for record in provider} == set(product(range(4), range(4), range(3)))
        for record in provider:
            compare_native(record, results, finite)
        matrix[level] = {"descriptor_cases": len(provider), "abi_scalar_values": 3 * len(provider)}
    return {"labels": {name: list(rows.values()) for name, rows in finite.items()},
            "finite_proofs": proofs, "strong_hosted": strong,
            "plain_status": receipt["plain_status"], "matrix": matrix}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("wire", type=Path)
    parser.add_argument("raw", type=Path, nargs=2)
    args = parser.parse_args()
    parse = pinned(args.checkout, "POB015-DEFINED-DIVISION-01/check.py")
    execute = pinned(args.checkout, "POB-037-COMMIT-MARKER/audit.py")["execute"]
    oracle = pinned(args.checkout, "composed_oracles.py")["budget"]
    results = [audit(path, args.wire, parse, execute, oracle) for path in args.raw]
    assert results[0] == results[1]
    print(json.dumps(results[0], indent=2, sort_keys=True))
