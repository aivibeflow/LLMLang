"""Reconcile exact copy proof inputs and guard-only controls against a finite byte oracle."""
import argparse
from copy import deepcopy
from itertools import product
import json
from pathlib import Path
import re
import subprocess

ALPHABET = (0, 128, 255)


def ordinary(raw):
    variants = raw["variants"]
    reference = variants["copy_reference"]
    repeated = variants["copy_repeated_first"]
    for variant, status in ((reference, "VERIFIED"), (repeated, "UNKNOWN")):
        rows = variant["matching_checks"]["sequence_checks"]
        assert len(rows) == 2 and {row["kind"] for row in rows} == {"body_conformance", "public_refinement"}
        assert all(row["status"] == status and row["predicate"] == "copies_sequence(value)" for row in rows)
        assert all(row["implementation_hash"] == variant["identities"]["to_vec"] for row in rows)
        premise, = variant["assumptions"]
        assert premise["status"] == "ASSUMED" and premise["primitive"] == "builtin__trap"
        assert premise["primitive_contract"]["outcomes"] == [{"kind": "aborts_process"}]
        assert all(row["primitive_assumptions"] == [premise["primitive_contract_hash"]] for row in rows)
    assert reference["public_status"] == "PARTIALLY_VERIFIED" and reference["commit"]["published"]
    assert sum(row[2] == "PROVED_UNDER_ASSUMPTION" for row in reference["commit"]["obligations"]) == 2
    assert repeated["public_status"] == "UNKNOWN" and not repeated["commit"]["published"]

    for name in ("copy_guarded_spelling", "direct_reference", "direct_shifted"):
        candidate = variants[name]
        assert candidate["public_status"] == "UNSUPPORTED" and not candidate["transport"]
        assert {row["kind"] for row in candidate["matching_checks"]["unsupported"]} == {
            "body_conformance", "public_refinement"}
        assert candidate["commit"] == {"published": False, "error": "VerificationFailed"}
    control = variants["record_dispatch_control"]
    assert control["public_status"] == "VERIFIED" and control["commit"]["published"]
    assert len(control["matching_checks"]["record_result_checks"]) == 2 and control["transport"]

    left, = reference["transport"]
    right, = repeated["transport"]
    assert "(model processed processed)" in left and "(ite (= i processed) processed (trace i))" in left
    assert right == left.replace("(model processed processed)", "(model processed 0)").replace(
        "(ite (= i processed) processed (trace i))", "(ite (= i processed) 0 (trace i))")
    assert "(declare-fun input (Int) Element)" in left
    return left, right


def solve(z3, script):
    reply = subprocess.run([z3, "-in", "-smt2"], input=script, capture_output=True,
                           check=True, text=True, timeout=40)
    assert not reply.stderr and "(error " not in reply.stdout
    return reply.stdout.splitlines()


def domain():
    return [(values, request) for length in range(4) for values in product(ALPHABET, repeat=length)
            for request in range(-1, 4)]


def bind_input(values, position):
    return (f"(assert (= count {len(values)}))\n(assert (= processed {position}))\n(assert (= probe {position}))\n"
            + "".join(f"(assert (= (input {index}) byte{byte}))\n" for index, byte in enumerate(values)))


def compare(z3, wire, inputs, name):
    header = "(set-option :produce-models true)\n"
    constants = "".join(f"(declare-const byte{byte} Element)\n" for byte in ALPHABET)
    distinct = "(assert (distinct byte0 byte128 byte255))\n"
    head = wire.split("(assert (or\n", 1)[0]
    assert len(head) < len(wire)
    comparisons = []
    for values, index in inputs:
        bindings = bind_input(values, index)
        comparisons.append({
            "all": bindings,
            "bounds": bindings + "(assert (or (< (after_trace probe) 0) (>= (after_trace probe) count)))\n",
            "address": bindings + "(assert (distinct (after_trace probe) probe))\n",
            "byte": bindings + "(assert (distinct (after probe) (model probe probe)))\n",
        })
    details = {}
    for test in ("all", "bounds", "address", "byte"):
        theory = wire if test == "all" else head
        batches = "".join(f"(push 1)\n{case[test]}(check-sat)\n(pop 1)\n" for case in comparisons)
        details[test] = solve(z3, header + theory + "\n" + constants + distinct + batches)
        assert len(details[test]) == len(inputs)

    rows = []
    for offset, (values, index) in enumerate(inputs):
        selected = index if name == "reference" else 0
        bound = not 0 <= selected < len(values)
        changed_address = selected != index
        changed_byte = values[selected] != values[index]
        verdicts = [details[key][offset] for key in ("all", "bounds", "address", "byte")]
        expected = ["sat" if test else "unsat"
                    for test in (changed_address or changed_byte or bound, bound, changed_address, changed_byte)]
        assert verdicts == expected, (name, values, index, verdicts, expected)
        rows.append({"bytes": values, "requested": index, "selected": selected,
                     "requested_byte": values[index], "selected_byte": values[selected], "answers": verdicts})

    totals = {name: replies.count("sat") for name, replies in details.items()}
    if name == "repeated_first":
        witness_query = (header + wire + "\n" + constants + distinct + bind_input((128, 128), 1)
                         + "(check-sat)\n(get-value ((after_trace probe) (after probe) (model probe probe)))\n")
        result = solve(z3, witness_query)
        assert result[0] == "sat", result
        values = re.findall(r"\(\((?:after_trace|after|model) probe(?: probe)?\) ([^\s)]+)\)", " ".join(result[1:]))
        assert len(values) == 3 and values[0] == "0" and values[1] == values[2], result
        witness = {"query": witness_query, "reply": result, "case": {"bytes": [128, 128], "requested": 1}}
    else:
        witness = None
    return {"totals": totals, "rows": rows, "equal_byte_wrong_address": sum(
        row["selected"] != row["requested"] and row["selected_byte"] == row["requested_byte"] for row in rows),
        "witness": witness}


def detached_guard(z3, inputs):
    exact = ("(declare-const n Int)\n(declare-const i Int)\n(define-fun candidate () Int (+ i 1))\n"
             "(assert (and (<= 0 i) (< i n) (<= n 3)))\n")
    counts = {}
    for label, assertion in (
        ("unchecked_candidate_misses_bound", "(assert (>= candidate n))\n"),
        ("pre_access_branch_admits_invalid_index", "(assert (and (< candidate n) (>= candidate n)))\n"),
    ):
        script = exact + assertion
        for values, position in inputs:
            script += f"(push 1)\n(assert (= n {len(values)}))\n(assert (= i {position}))\n(check-sat)\n(pop 1)\n"
        output = solve(z3, script)
        expected = ["sat" if label == "unchecked_candidate_misses_bound" and position + 1 == len(values)
                    else "unsat" for values, position in inputs]
        assert output == expected
        counts[label] = {"sat": output.count("sat"), "unsat": output.count("unsat")}
    return counts


def stable(receipt):
    compared = deepcopy(receipt)
    for variant in compared["variants"].values():
        for check in variant["matching_checks"]["sequence_checks"]:
            fingerprint = check["solver"]["fingerprint"]
            assert fingerprint["executable"].startswith("/tmp/pob025-copy-address-")
            assert fingerprint["executable"].endswith("/z3")
            del fingerprint["executable"], fingerprint["executable_digest"]
    return compared


def main():
    parser = argparse.ArgumentParser()
    for name in ("first", "second", "z3", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    a, b = [json.loads(path.read_text()) for path in (args.first, args.second)]
    assert stable(a) == stable(b)
    assert ordinary(a) == ordinary(b)
    reference, repeated = ordinary(a)
    candidates = domain()
    admitted = [(values, request) for values, request in candidates if 0 <= request < len(values)]
    ledger = {
        "denominators": {"all": len(candidates), "admitted": len(admitted), "outside": len(candidates) - len(admitted)},
        "reference": compare(args.z3, reference, admitted, "reference"),
        "repeated_first": compare(args.z3, repeated, admitted, "repeated_first"),
        "detached_guard": detached_guard(args.z3, admitted),
    }
    args.output.write_text(json.dumps(ledger, indent=2, sort_keys=True) + "\n")
    print({name: result.get("totals", result) for name, result in ledger.items()
           if name == "denominators" or name == "detached_guard" or "totals" in result})


if __name__ == "__main__":
    main()
