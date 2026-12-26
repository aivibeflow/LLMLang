"""Independently audit the POB-001 domain, ABI observations and submitted Boogie."""

import argparse
from collections import Counter
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy
import subprocess


HERE = Path(__file__).resolve().parent
BASELINE = json.loads((HERE / "protocol.json").read_bytes())["baseline"]
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
DOMAIN = set(product(range(4), *([range(-1, 2)] * 3)))
GLOBALS = {"__builtins__": {}}


def pinned(checkout, path):
    """Accept helper bytes only if they match the preregistered source tree."""
    full = checkout / BENCH / path
    original = subprocess.check_output(["git", "-C", checkout, "show", f"{BASELINE}:{BENCH}/{path}"], timeout=30)
    assert original == full.read_bytes()
    return runpy.run_path(str(full))


def expected(values, dropped=False):
    """Reduce the mathematical word or its proper prefix independently of padding."""
    length, *cells = values
    word = cells[:length]
    return sum(word[:-1] if dropped else word)


def summarize(rows, dropped):
    """Recompute multiplicity and failure counts using all logical and physical carrier cases."""
    observations = {tuple(row[:-1]): row[-1] for row in rows}
    assert len(rows) == len(observations) == len(DOMAIN) and observations.keys() == DOMAIN
    assert all(result == expected(inputs, dropped) for inputs, result in observations.items())
    words, differences, failures_by_length = set(), set(), Counter()
    for values, actual in observations.items():
        length, *cells = values
        logical = tuple(cells[:length])
        words.add(logical)
        if actual != sum(logical):
            differences.add(logical)
            failures_by_length[length] += 1
    assert len(words) == 40
    assert len(differences) == (26 if dropped else 0)
    assert sum(failures_by_length.values()) == (54 if dropped else 0)
    return {"carrier_inputs": len(rows), "logical_inputs": len(words), "logical_differences": len(differences),
            "carrier_differences_by_length": failures_by_length, "carrier_differences": sum(failures_by_length.values())}


def proof_audit(raw, archive, parser, evaluate, dropped):
    """Match exact selected roles and run the submitted procedure on the oracle's domain."""
    proof = raw["report"]["result"]["report"]
    assert proof["status"] == ("REJECTED" if dropped else "VERIFIED")
    assert raw["gate"] == ("VerificationFailed" if dropped else "published")
    roles = {item["obligation"]["kind"]: item for item in raw["report"]["runs"]}
    assert {name: item["status"] for name, item in roles.items()} == {
        "body_conformance": "REJECTED" if dropped else "VERIFIED", "public_refinement": "VERIFIED"
    }
    raw_wire = (archive / (proof["boogie_source_sha256"] + ".bpl")).read_bytes()
    assert sha256(raw_wire).hexdigest() == proof["boogie_source_sha256"]
    text = raw_wire.decode()
    check, = proof["checks"]
    identities = proof["identities"][check["function"]]
    assert identities["implementation_hash"] == raw["subject"]["implementation"]
    assert identities["provided_contract_hash"] == identities["required_or_public_contract_hash"] == raw["subject"]["contract"]
    header, body = text.split("procedure " + check["body_procedure"] + "(", 1)[1].split("\n{\n", 1)
    refinement_header, refinement = text.split("procedure " + check["refinement_procedure"] + "(", 1)[1].split("\n{\n", 1)
    requirements = [line.strip()[9:-1] for line in header.splitlines() if line.strip().startswith("requires ")]
    assert requirements == [line.strip()[9:-1] for line in refinement_header.splitlines()
                            if line.strip().startswith("requires ")]
    guarantee, = [line.strip()[8:-1] for line in header.splitlines()
                  if line.strip().startswith("ensures ") and "result_error == 0" in line]
    assert refinement.split("\n}\n", 1)[0].count(guarantee) == 2
    guards = [parser["formula"](condition) for condition in requirements]
    goal = parser["formula"](guarantee)
    code = parser["statements"](body.split("\n}\n", 1)[0])
    rows = []
    for values in sorted(product(range(-1, 5), *([range(-2, 3)] * 3))):
        operands = {f"arg_{index}": value for index, value in enumerate(values)}
        admitted = all(eval(guard, GLOBALS, operands) for guard in guards)
        assert admitted == (values in DOMAIN)
        if admitted:
            actual, error = evaluate(code, values)
            assert error == 0
            assert eval(goal, GLOBALS, dict(operands, result_value=actual, result_error=error)) == (actual == expected(values))
            rows.append([*values, actual])
    return summarize(rows, dropped)


def audit(args):
    """Compare archived observations to independent finite semantics."""
    raw = json.loads(args.receipt.read_bytes())
    for name in raw["wire"]:
        member = args.archive / name
        material = member.read_bytes() if member.exists() else decompress(member.with_suffix(member.suffix + ".gz").read_bytes())
        assert sha256(material).hexdigest() == member.stem
    claims = raw["claims"]
    for key in ("typed_reference", "typed_drop_last"):
        record = claims[key]
        assert record["authoring_error"]["code"] == "ValidationFailed"
        assert "expected a floating-point operand" in record["authoring_error"]["message"]
        assert "report" not in record and "gate" not in record
    parser = pinned(args.checkout, "POB015-DEFINED-DIVISION-01/check.py")
    evaluate = pinned(args.checkout, "POB-037-COMMIT-MARKER/audit.py")["execute"]
    results = {name: proof_audit(claims[name], args.archive, parser, evaluate, name.endswith("drop_last"))
               for name in ("scalar_reference", "scalar_drop_last")}
    failure, = claims["scalar_drop_last"]["report"]["failures"]
    witness = failure["evidence"]
    values = [witness["arguments"][name] for name in ("n", "a", "b", "c")]
    actual = witness["observed_outcome"]["value"]
    assert witness["status"] == "confirmed-source" and witness["observed_outcome"]["error"] is None
    assert tuple(values) in DOMAIN and actual == expected(values, dropped=True) and actual != expected(values)
    variants = raw["native"]
    assert variants["report"]["report"]["status"] == "NO_OBLIGATIONS"
    modes = {}
    for mode, rows in variants["modes"].items():
        assert rows["verification_status"] == "unchecked"
        modes[mode] = {name: summarize(observations, name.endswith("drop_last"))
                       for name, observations in rows["rows"].items()}
    return {"scalar": results, "native": modes,
            "confirmed_witness": {"input": values, "observed": actual, "mathematical_sum": expected(values)}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "receipt", "archive"):
        parser.add_argument(name, type=Path)
    print(json.dumps(audit(parser.parse_args()), sort_keys=True, indent=2))
