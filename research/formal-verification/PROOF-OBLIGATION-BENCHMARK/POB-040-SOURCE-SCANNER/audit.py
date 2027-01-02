"""Independently audit the selected scanner proofs, compiler input and loaded observations."""

import argparse
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import runpy
import subprocess


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
GLOBALS = {"__builtins__": {}}
DOMAIN = set(product(range(6), range(4), range(2)))
ADMITTED = set(product(range(6), range(3), (0,)))


def pin(checkout, relative):
    """Read exact archived case or parser bytes at the experiment baseline."""
    path = f"{BENCH}/{relative}"
    exact = subprocess.check_output(["git", "-C", checkout, "show", PLAN["baseline"] + ":" + path], timeout=30)
    assert exact == (checkout / path).read_bytes()
    return exact


def helper(checkout, path):
    """Load exact restricted Boogie parsing and arithmetic semantics."""
    pin(checkout, path)
    return runpy.run_path(str(checkout / BENCH / path))


def oracle(n, cost, variant):
    """Count the finite work relation independently of the authored stages."""
    items = tuple(range(n))
    outer = items[:-1] if variant == "omission" else items
    visits = [(item, entry) for item in outer for entry in (items if variant == "rescan" else (item,))]
    return {"completed": len(outer), "visits": len(visits), "work": sum(cost for _ in visits)}


def value(variant, point):
    """Project the independently computed visits or ordinary packed scan output."""
    n, cost, selector = point
    model = oracle(n, cost, variant)
    return model["visits"] if selector else 128 * model["completed"] + model["work"]


def part(wire, name):
    """Select an exact named lowered procedure."""
    header, body = wire.split("procedure " + name + "(", 1)[1].split("\n{\n", 1)
    return header, body.split("\n}\n", 1)[0]


def exact_scope(proof, subject):
    """Identify the emitted and persisted roles for the same stored source."""
    procedure, = [row for row in proof["checks"] if proof["checks_to_subject"][row["function"]] == {
        "implementation_hash": subject["implementation"], "provided_contract_hash": subject["contract"],
        "required_or_public_contract_hash": subject["contract"],
    }]
    runs = {item["obligation"]["kind"]: item for item in proof["runs"]
            if item["obligation"]["caller_impl_hash"] == subject["implementation"]}
    assert {kind: item["status"] for kind, item in runs.items()} == {
        "body_conformance": "VERIFIED" if procedure["body"] == "verified" else "REJECTED",
        "public_refinement": "VERIFIED",
    }
    assert runs["public_refinement"]["obligation"]["public_contract_hash"] == subject["contract"]
    return procedure


def proof_body(text, proof, variant, subject, label, reader, execute):
    """Independently check generated procedures and full, count-only and upper-only claims."""
    procedure = exact_scope(proof, subject)
    header, body = part(text, procedure["body_procedure"])
    public, refinement = part(text, procedure["refinement_procedure"])
    requirements = [line.strip()[9:-1] for line in header.splitlines() if line.strip().startswith("requires ")]
    assert requirements == [line.strip()[9:-1] for line in public.splitlines() if line.strip().startswith("requires ")]
    guarantee, = [line.strip()[8:-1] for line in header.splitlines()
                  if line.strip().startswith("ensures ") and "result_error == 0" in line]
    assert refinement.count(guarantee) == 2
    target = reader["formula"](guarantee)
    guards = [reader["formula"](condition) for condition in requirements]
    statements = reader["statements"](body)
    count = label != "accepted" or variant != "omission"
    bound = label != "accepted" or variant != "rescan"
    ledger = []
    for point in product(range(-1, 7), range(-1, 5), range(-1, 3)):
        n, cost, selector = point
        env = {f"arg_{index}": scalar for index, scalar in enumerate(point)}
        assert all(eval(guard, GLOBALS, env) for guard in guards) == (point in ADMITTED)
        if point not in ADMITTED:
            continue
        for packet in range(-1, 769):
            count_holds = 128 * n <= packet < 128 * (n + 1)
            bound_holds = packet <= 130 * n
            ok = (not count or count_holds) and (not bound or bound_holds)
            assert bool(eval(target, GLOBALS, dict(env, result_value=packet, result_error=0))) == ok
            assert not eval(target, GLOBALS, dict(env, result_value=packet, result_error=1))
        actual, error = execute(statements, point)
        assert actual == value(variant, point) and error == 0
        model = oracle(n, cost, variant)
        got_o1 = model["completed"] == n
        got_o2 = model["work"] <= 2 * n
        actual_o1 = 128 * n <= actual < 128 * (n + 1)
        assert actual_o1 == got_o1 and (not got_o1 or (actual <= 130 * n) == got_o2)
        ledger.append({"input": point, "actual": actual, **model, "O1": got_o1, "O2": got_o2})
    assert len(ledger) == 18
    count_fail = sum(not item["O1"] for item in ledger)
    budget_fail = sum(not item["O2"] for item in ledger)
    assert (count_fail, budget_fail) == {"rescan": (0, 7), "omission": (15, 0)}.get(variant, (0, 0))
    return {"O1_failures": count_fail, "O2_failures": budget_fail, "ledger": ledger}


def observed(raw, archives):
    """Rebind generated compiler input and loaded native adapters to exact proof subjects."""
    source = raw["proof"]["accepted"]["expected_scope"]
    result = {}
    for mode, row in raw["native"].items():
        name = mode + ".rs"
        path = archives / name
        compiler = path.read_bytes() if path.exists() else decompress((archives / (name + ".gz")).read_bytes())
        receipt = row["compiler"]
        assert receipt["sha256"] == sha256(compiler).hexdigest() and receipt["bytes"] == len(compiler)
        flags = [arg for arg in receipt["args"] if arg.startswith("opt-level=")]
        assert flags == (["opt-level=3"] if mode == "O3" else []) and row["status"] == "unchecked"
        assert set(row["rows"]) == set(source)
        variants = {}
        for variant, samples in row["rows"].items():
            symbol = "llmlang_c_" + variant
            target = re.search(r'# \[export_name = "' + symbol +
                               r'"\].*?\{ match llmlang_source_([0-9a-f]{64})', compiler.decode())
            assert target[1] == row["bindings"][symbol] == source[variant]["implementation"]
            values = {tuple(sample[:-1]): sample[-1] for sample in samples}
            assert len(samples) == len(values) == 48 and values.keys() == DOMAIN
            assert all(observed == value(variant, point) for point, observed in values.items())
            variants[variant] = values
        result[mode] = variants
    assert result["O0"] == result["O3"]
    return result["O0"]


def archived(checkout, observed_values):
    """Compare the new cases to exact earlier independently measured loop events."""
    archive = pin(checkout, "POB-040-LOGICAL-WORK/audit.json")
    original = json.loads(archive)
    matched = {}
    for variant, previous_label in (("reference", "reference"), ("countdown", "fold"), ("rescan", "rescan")):
        rows = original["native"][previous_label]
        assert len(rows) == 24 and {tuple(row["input"]) for row in rows} == set(product(range(6), range(4)))
        for row in rows:
            n, cost = row["input"]
            assert observed_values[variant][(n, cost, 0)] == 128 * row["outer"] + row["work"]
            assert observed_values[variant][(n, cost, 1)] == row["visits"]
        matched[variant] = len(rows)
    return {"matched": matched, "archive_sha256": sha256(archive).hexdigest()}


def audit(args):
    """Check finite source obligations, actual ABI execution and the source-loop disposition."""
    raw = json.loads(args.receipt.read_bytes())
    reader = helper(args.checkout, "POB015-DEFINED-DIVISION-01/check.py")
    execute = helper(args.checkout, "POB-037-COMMIT-MARKER/audit.py")["execute"]
    loop = raw["proof"]["loop_full"]
    assert loop["authoring"]["error"]["code"] == "ValidationFailed"
    assert "expected a plain immutable local name" in loop["authoring"]["error"]["message"]
    assert list(args.wire.glob("loop*.bpl")) == []
    outcomes = {}
    for label in ("accepted", "rescan_full", "omission_full"):
        group = raw["proof"][label]
        expected = label == "accepted"
        assert group["gate"] == ("published" if expected else "VerificationFailed")
        proof = group["evidence"]
        assert proof["status"] == ("VERIFIED" if expected else "REJECTED")
        wire = (args.wire / (label + ".bpl")).read_bytes()
        assert proof["wire_sha256"] == sha256(wire).hexdigest()
        scopes = group["expected_scope"]
        outcomes[label] = {variant: proof_body(wire.decode(), proof, variant, subject, label, reader, execute)
                           for variant, subject in scopes.items()}
        if expected:
            assert not proof["failures"]
        else:
            failure, = proof["failures"]
            variant, = scopes
            report = failure["evidence"]
            point = tuple(report["arguments"][name] for name in ("n", "cost", "selector"))
            assert failure["kind"] == "body-postcondition" and report["status"] == "confirmed-source"
            assert point in ADMITTED and report["observed_outcome"] == {"value": value(variant, point), "error": None}
            model = oracle(*point[:2], variant)
            assert model["completed"] != point[0] or model["work"] > 2 * point[0]
            current = raw["proof"]["accepted"]["expected_scope"][variant]
            assert scopes[variant]["canonicalBody"] == current["canonicalBody"]
            assert scopes[variant]["contract"] != current["contract"]
            outcomes[label]["witness"] = {"point": point, **model}
    outputs = observed(raw, args.wire)
    return {"proofs": outcomes, "loop": loop["authoring"]["error"],
            "native_inputs_per_mode_and_variant": 48, "native_modes": sorted(raw["native"]),
            "historical_archive": archived(args.checkout, outputs)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "receipt", "wire"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    print(json.dumps(audit(args), indent=2, sort_keys=True))
