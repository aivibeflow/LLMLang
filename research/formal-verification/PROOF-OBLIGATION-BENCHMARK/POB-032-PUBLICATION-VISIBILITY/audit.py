"""Audit the exact benchmark labels and replay selected finite verifier input."""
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
PAIRS = ((0, 0), (0, 1), (1, 0), (1, 1))
RETURNS = {"reference": (1, 0, 1, 1), "alternative": (1, 0, 1, 1), "mutation": (1, 0, 1, 0)}
GLOBALS = {"__builtins__": {}}


def pinned(root, file):
    name = f"{BENCH}/{file}"
    expected = subprocess.check_output(["git", "show", f"{PLAN['baseline']}:{name}"], cwd=root)
    assert (root / name).read_bytes() == expected
    return runpy.run_path(str(root / name))


def labels(name, benchmark):
    rows = []
    for (edge, stale), output in zip(PAIRS, RETURNS[name], strict=True):
        o1 = edge == 0 or output == 1
        o2 = output == 1
        classification = ("outside_assumption" if not edge else
                          "admitted_normal" if not stale else
                          "admitted_negative" if name == "mutation" else "admitted_boundary")
        rows.append({"edge": bool(edge), "stale": bool(stale), "result": output,
                     "admitted": bool(edge), "label": classification, "O1": o1, "O2": o2,
                     "contract_failure": bool(edge) and not (o1 and o2)})
    assert [([row["edge"], row["stale"]], row["admitted"], row["O1"], row["O2"]) for row in rows] == list(
        benchmark(name))
    return rows


def check_wire(record, wire, gate, aim, finite, parse, execute):
    report = record["proof"]["report"]
    assert report["status"] == ("REJECTED" if gate else "VERIFIED")
    assert record["gate"] == ("VerificationFailed" if gate else "published")
    checks = {item["obligation"]["kind"]: item["status"] for item in record["proof"]["checks"]}
    assert checks == {"body_conformance": "REJECTED" if gate else "VERIFIED", "public_refinement": "VERIFIED"}
    program = (wire / (report["boogie_source_sha256"] + ".bpl")).read_text()
    check, = report["checks"]
    mapping = report["identities"][check["function"]]
    assert mapping["implementation_hash"] == record["subject"]["implementation"]
    assert mapping["provided_contract_hash"] == mapping["required_or_public_contract_hash"] == record["subject"]["contract"]
    header, body = program.split("procedure " + check["body_procedure"] + "(", 1)[1].split("\n{\n", 1)
    refine_header, refinement = program.split("procedure " + check["refinement_procedure"] + "(", 1)[1].split("\n{\n", 1)
    require = [line.strip()[9:-1] for line in header.splitlines() if line.strip().startswith("requires ")]
    assert require == [line.strip()[9:-1] for line in refine_header.splitlines()
                        if line.strip().startswith("requires ")]
    ensures, = [line.strip()[8:-1] for line in header.splitlines()
                if line.strip().startswith("ensures ") and "result_error == 0" in line]
    assert refinement.split("\n}\n", 1)[0].count(ensures) == 2
    preconditions = [parse["formula"](rule) for rule in require]
    postcondition = parse["formula"](ensures)
    code = parse["statements"](body.split("\n}\n", 1)[0])
    rows = {}
    for edge, stale in product(range(-1, 3), repeat=2):
        arguments = {"arg_0": edge, "arg_1": stale}
        admitted = all(eval(test, GLOBALS, arguments) for test in preconditions)
        assert admitted == ((edge, stale) in PAIRS and (aim == "O1" or edge == 1))
        if admitted:
            actual, error = execute(code, (edge, stale))
            expected = finite[PAIRS.index((edge, stale))]
            assert error == 0 and actual == expected["result"], ((edge, stale), actual)
            assert eval(postcondition, GLOBALS, dict(arguments, result_value=actual, result_error=error)) == expected[aim]
            rows[(edge, stale)] = actual
    if gate:
        failure, = record["proof"]["failures"]
        evidence = failure["evidence"]
        assert evidence["arguments"] == {"edge": 1, "stale": 1}
        assert evidence["status"] == "confirmed-source"
        assert evidence["observed_outcome"] == {"error": None, "value": rows[(1, 1)]}
    return {"body": checks["body_conformance"], "refinement": checks["public_refinement"],
            "gate": record["gate"], "wire_inputs": len(rows)}


def audit(path, wire, parse, evaluate, benchmark):
    receipt = json.loads(gzip.decompress(path.read_bytes()))
    for capture, repetitions in receipt["wire"].items():
        assert repetitions > 0
        source = wire / capture
        material = source.read_bytes() if source.is_file() else gzip.decompress((wire / (capture + ".gz")).read_bytes())
        assert hashlib.sha256(material).hexdigest() == capture.split(".")[0]
    finite = {name: labels(name, benchmark) for name in RETURNS}
    proofs = {key: {name: check_wire(subject, wire, name == "mutation", key, finite[name], parse, evaluate)
                    for name, subject in rows.items()} for key, rows in receipt["finite_proofs"].items()}
    hosted = receipt["strong_hosted"]
    assert hosted["gate"] == "VerificationFailed" and hosted["proof"]["report"]["status"] == "UNSUPPORTED"
    kinds = {"body_conformance", "public_refinement"}
    assert {row["obligation"]["kind"]: row["status"] for row in hosted["proof"]["checks"]} == {
        kind: "UNSUPPORTED" for kind in kinds}
    unsupported = hosted["proof"]["report"]["unsupported"]
    assert {row["kind"] for row in unsupported} == kinds
    assert all(row["reason"] == "the verifier has no applicable model for the reachable native primitives"
               and row["implementation_hash"] == hosted["subject"]["implementation"]
               for row in unsupported)
    assert hosted["subject"]["canonicalBody"] == receipt["native_subjects"]["ordered"]["canonicalBody"]
    assert hosted["subject"]["rules"] == [["ensures", "result == -1 or result == 3"]]
    assert receipt["plain_status"] == "ASSUMPTIONS_RECORDED"
    replay = {}
    for level, build in receipt["native"].items():
        assert build["status"] == "unchecked"
        for name, rows in build["observed"]["finite"].items():
            assert rows == [[int(row["edge"]), int(row["stale"]), row["result"]] for row in finite[name]]
        actual = build["observed"]["histories"]
        assert set(actual) == {"ordered", "edge_absent", "initialization_after_release"}
        result = {}
        for name, value in zip(("ordered", "edge_absent", "initialization_after_release"), (3, 0, 2), strict=True):
            assert actual[name] == [value] * PLAN["native"]["matrix"]["repetitions_per_history_per_optimization_per_seed"]
            flag, payload = divmod(value, 2)
            result[name] = {"executions_per_replay": len(actual[name]), "flag": flag, "payload": payload,
                            "stipulated_premise": name == "ordered"}
        replay[level] = result
    return {"finite_rows": finite, "scalar_proofs": proofs, "hosted_gate": hosted["gate"],
            "hosted_proof": hosted["proof"]["report"]["status"], "native": replay}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("wire", type=Path)
    parser.add_argument("raw", type=Path, nargs=2)
    args = parser.parse_args()
    parser_code = pinned(args.checkout, "POB015-DEFINED-DIVISION-01/check.py")
    executor = pinned(args.checkout, "POB-037-COMMIT-MARKER/audit.py")["execute"]
    oracle = pinned(args.checkout, "composed_oracles.py")["publication"]
    first, second = [audit(path, args.wire, parser_code, executor, oracle) for path in args.raw]
    assert first == second
    print(json.dumps(first, indent=2, sort_keys=True))
