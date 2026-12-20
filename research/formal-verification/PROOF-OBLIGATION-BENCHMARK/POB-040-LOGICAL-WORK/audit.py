"""Independently derive POB-040 loop-event costs and exact submitted proof cases."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy


ROOT = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
DOMAIN = tuple(product(range(6), range(4)))
GLOBALS = {"__builtins__": {}}


def import_pinned(args, evidence, relative):
    """Use exactly the archived finite oracle or wire decoder."""
    path = args.checkout / relative
    assert sha256(path.read_bytes()).hexdigest() == evidence["sources"][relative]
    return runpy.run_path(str(path))


def oracle(n, cost, variant):
    """Form an independent cartesian scan trace from the benchmark profile."""
    indices = {outer: tuple(range(n)) if variant == "rescan" else (outer,) for outer in range(n)}
    events = [event for visits in indices.values() for event in (0, *(cost + 1 for _ in visits))]
    return events, sum(len(visits) for visits in indices.values()) * cost


def native(source):
    """Recompute per-visit logical work and check the exact native trace."""
    assert source["ordinary_verification"] == "ASSUMPTIONS_RECORDED"
    assert source["foreign_observer"]["status"] == "ASSUMED"
    assert source["artifact_verification"] == "unchecked"
    results = {}
    for variant, rows in source["rows"].items():
        audited = []
        assert tuple(tuple(row["input"]) for row in rows) == DOMAIN
        for row in rows:
            n, cost = row["input"]
            model, work = oracle(n, cost, variant)
            events = row["events"]
            assert events == model
            assert divmod(row["packed"], 128) == (events.count(0), sum(event - 1 for event in events if event))
            assert events.count(0) == n and row["packed"] % 128 == work
            visits = len(events) - n
            audited.append({"input": [n, cost], "outer": n, "visits": visits, "work": work,
                            "admitted": cost <= 2, "O1": True, "O2": work <= 2 * n})
        results[variant] = audited
    assert len(results) == 3 and all(len(rows) == 24 for rows in results.values())
    return results


def saved_roles(receipt, implementation):
    """Independently hash exact wire-independent stored obligation rows."""
    outcomes = {}
    for row in receipt["runs"]:
        obligation = row["obligation"]
        if obligation["caller_impl_hash"] != implementation:
            continue
        contents = {key: value for key, value in obligation.items() if key != "obligation_hash"}
        encoded = json.dumps(["llmlang-verification-obligation/v1", contents],
                             sort_keys=True, separators=(",", ":")).encode()
        assert sha256(encoded).hexdigest() == obligation["obligation_hash"]
        outcomes[obligation["kind"]] = row["status"]
    return outcomes


def wire(receipt, path, parser, executor, *, complete):
    """Recompute every submitted scalar body and verify its distinct admission/refinement proof scope."""
    text = path.read_text()
    assert sha256(text.encode()).hexdigest() == receipt["wire_sha256"]
    audited = {}
    for name, subject in receipt["graph"].items():
        variant = name.removeprefix("summary_")
        ordinary, = [row for row in receipt["checks"]
                      if receipt["checks_to_subject"][row["function"]]["implementation_hash"]
                      == subject["implementation"]]
        roles = saved_roles(receipt, subject["implementation"])
        assert roles == {"body_conformance": "REJECTED" if complete else "VERIFIED",
                         "public_refinement": "VERIFIED"}
        assert ordinary["body"] == ("error" if complete else "verified") and ordinary["refinement"] == "verified"
        header, body = text.split("procedure " + ordinary["body_procedure"] + "(", 1)[1].split("\n{\n", 1)
        public, refinement = text.split(
            "procedure " + ordinary["refinement_procedure"] + "(", 1)[1].split("\n{\n", 1)
        requirements = [line.strip()[9:-1] for line in header.splitlines() if line.strip().startswith("requires ")]
        assert requirements == [line.strip()[9:-1] for line in public.splitlines()
                                if line.strip().startswith("requires ")]
        guarantee, = [line.strip()[8:-1] for line in header.splitlines()
                      if line.strip().startswith("ensures ") and "result_error == 0" in line]
        assert refinement.split("\n}\n", 1)[0].count(guarantee) == 2
        assert ("130 * arg_0" in guarantee) == (complete or variant != "rescan")
        conditions = [parser["formula"](predicate) for predicate in requirements]
        target = parser["formula"](guarantee)
        statements = parser["statements"](body.split("\n}\n", 1)[0])
        samples = []
        for n, cost in DOMAIN:
            operands = {"arg_0": n, "arg_1": cost}
            admits = all(eval(term, GLOBALS, operands) for term in conditions)
            assert admits == (cost <= 2)
            packed, error = executor(statements, (n, cost))
            _, work = oracle(n, cost, variant)
            assert error == 0 and divmod(packed, 128) == (n, work)
            ok = eval(target, GLOBALS, dict(operands, result_value=packed, result_error=error))
            if admits:
                assert ok == (not complete or work <= 2 * n)
            samples.append({"input": [n, cost], "packed": packed, "admitted": admits,
                            "ordinary_goal_holds": ok if admits else None})
        audited[variant] = {"roles": roles, "samples": samples}
    return audited


def main(args):
    """Check all evidence against the public exact finite arithmetic model."""
    evidence = json.loads(args.receipt.read_text())
    oracle_code = import_pinned(args, evidence, ROOT + "/composed_oracles.py")["resource_growth"]
    parser = import_pinned(args, evidence, ROOT + "/POB015-DEFINED-DIVISION-01/check.py")
    execute = import_pinned(args, evidence, ROOT + "/POB-037-COMMIT-MARKER/audit.py")["execute"]
    observed = evidence["ordinary"]
    native_rows = native(observed["native"])
    scalar_paths = {
        label: wire(proof, args.archive / (label + ".bpl"), parser, execute, complete=label == "refused")
        for label, proof in observed["scalar"].items()
    }
    established = []
    for corpus_variant, name in (("reference", "reference"), ("alternative", "fold"), ("mutation", "rescan")):
        for inputs, admitted, first, second in oracle_code(corpus_variant):
            n, cost = inputs
            _, work = oracle(n, cost, name)
            assert (admitted, first, second) == (cost <= 2, True, work <= 2 * n)
            established.append({"variant": name, "input": [n, cost], "admitted": admitted, "O1": first, "O2": second})
    assert len(established) == 72
    accepted, rejected = (observed["scalar"][key] for key in ("accepted", "refused"))
    assert accepted["admission"] == "published" and rejected["admission"] == "VerificationFailed"
    assert accepted["graph"]["summary_rescan"]["body"] == rejected["graph"]["summary_rescan"]["body"]
    assert accepted["graph"]["summary_rescan"]["contract"] != rejected["graph"]["summary_rescan"]["contract"]
    failure, = rejected["failures"]
    witness = failure["evidence"]
    n, cost = (witness["arguments"][key] for key in ("n", "cost"))
    packed = witness["observed_outcome"]["value"]
    assert witness["status"] == "confirmed-source" and witness["observed_outcome"]["error"] is None
    assert cost <= 2 and packed == 128 * n + n * n * cost and packed % 128 > 2 * n
    return {"native": native_rows, "scalar": scalar_paths, "original_finite_corpus": established}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("checkout", "receipt", "archive"):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    print(json.dumps(main(args), indent=2, sort_keys=True))
