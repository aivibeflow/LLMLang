"""Check wide signed conversion and ranked allocation against exact rational quota vectors."""

import argparse
from collections import Counter
import ctypes as c
from fractions import Fraction
from hashlib import sha256
from itertools import combinations, product
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PACKAGE = "t47_wide"
LIMIT = (1 << 31) * 2 - 1
LOW, HIGH = -(1 << 63), (1 << 63) - 1
MARKER = -27
SIGNATURES = {
    "divide": "(magnitude: U64, factor: U64, divisor: U64, remainder: CMutPtr<U64>) -> U64",
    "round": "(amount: I64, rate_n: U64, rate_d: U64) -> U64",
    "signed": "(magnitude: U64, negative: Bool) -> I64",
    "allocate": "(amount: I64, rate_n: U64, rate_d: U64, ids: CConstPtr<U64>, weights: CConstPtr<U64>, count: U64, out: CMutPtr<I64>) -> I32",
}
DIRECT = {"divide": set(), "round": {"divide"}, "signed": set(), "allocate": {"divide", "round", "signed"}}
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import EDITION, PLAIN, VERSION, binding
from c_pointer_target import function
from mcp_e2e import apply_request, read_object, scope, server, shutdown_suite_daemons


def digest(raw):
    """Pin the exact source, model or observation bytes."""
    return sha256(raw).hexdigest()


def encoded(value):
    """Serialize a row for deterministic stream identity."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def author(client, variant):
    """Confirm the stored arithmetic bodies and their exact helper graph before publication."""
    authored = {label: json.loads((HERE / f"{label}.body.json").read_bytes())["canonicalBody"].strip() for label in SIGNATURES}
    changes = {"ties_descending": ("allocate", "other_id < id", "other_id > id"),
               "midpoint_toward_zero": ("round", " || (remainder * 2u64 == rate_d && q % 2u64 == 1u64)", "")}
    if variant in changes:
        subject, original, modified = changes[variant]
        assert authored[subject].count(original) == 1
        authored[subject] = authored[subject].replace(original, modified)
    operations = [VERSION, PLAIN]
    for label, body in authored.items():
        operations.extend((function(label, SIGNATURES[label], body), *binding(label, exported=label == "allocate")))
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    reviewed = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, variant, operations))
    bases = f"llmlang://workspace/{reviewed['workspace_id']}/object"
    identities = reviewed["identities"]
    verification = client.call("verify_workspace", scope(reviewed))["report"]["report"]
    assert verification["status"] == "ASSUMPTIONS_RECORDED"
    subject = {}
    for label, body in authored.items():
        row = read_object(client, f"{bases}/functions/{identities[label]}")
        assert row["row"]["canonical_body"] == body, row["row"]["canonical_body"]
        sig = row["row"]["function_signature_hash"]
        typed = read_object(client, f"{bases}/function_signatures/{sig}")["row"]
        assert typed["function_signature_content"] == SIGNATURES[label]
        callee = sorted({edge["uri"].rsplit("/", 1)[-1] for edge in row["outgoing"] if edge["relation"] == "Callee"})
        assert callee == sorted(identities[inner] for inner in DIRECT[label])
        subject[label] = {"identity": identities[label], "signature": typed, "source": body,
                          "provided_contract": row["row"]["provided_contract_hash"], "callee": callee,
                          "primitive": [item for item in verification["primitive_boundaries"]
                                        if item["implementation_hash"] == identities[label]]}
    committed = client.call("commit_workspace", scope(reviewed))
    return committed, {"status": verification["status"], "subject": subject,
                       "manifest": json.loads((Path(committed["package_path"]) / "manifest.json").read_bytes())}


def allocation(total, recipients, descending=False):
    """Minimize exact total quota error, preferring the specified ID lexicographic order."""
    magnitude = abs(total)
    weight = sum(w for _, w in recipients)
    quotas = [Fraction(magnitude * w, weight) for _, w in recipients]
    floors = [int(q) for q in quotas]
    candidates = [i for i, q in enumerate(quotas) if q.denominator != 1]
    remainder = magnitude - sum(floors)
    order = sorted(range(len(recipients)), key=lambda i: recipients[i][0], reverse=descending)
    assert 0 <= remainder <= len(candidates)
    if len(recipients) <= 6:
        def select(awarded):
            """Score one complete quota vector using exact rational error and integer preference."""
            vector = [base + int(i in awarded) for i, base in enumerate(floors)]
            error = sum(abs(q - actual) for q, actual in zip(quotas, vector, strict=True))
            return error, tuple(-vector[i] for i in order), vector
        chosen = min(select(awarded) for awarded in combinations(candidates, remainder))[2]
    else:
        # Larger fixtures use exact marginal errors; zero-fraction recipients cannot win.
        ranked = sorted(candidates, key=lambda i: (1 - 2 * (quotas[i] - floors[i]), order.index(i)))
        extras = set(ranked[:remainder])
        chosen = [floor + int(i in extras) for i, floor in enumerate(floors)]
    return [(-share if total < 0 else share) for share in chosen]


def inputs():
    """Cover sign, parity, common denominators, wide products, zero weights and ID order."""
    cases = [(8, 1), (3, 1), (5, 1)]
    patterns = (tuple(cases), ((0, 0), (3, 1), (LIMIT, 1)), ((4, 1),),
                ((3, 7), (8, 3)), ((47, 4), (2, 8), (8, 8), (1, 0)),
                ((LIMIT, LIMIT), (5, LIMIT), (4, 1), (2, 0)),
                ((9, 5), (7, 1), (5, 4), (3, 2), (1, 0), (2, 9)))
    amounts = (LOW, LOW + 1, -(1 << 60), -37, -9, -8, -7, -5, -3, -2, -1, 0,
               1, 2, 3, 5, 7, 8, 9, 37, 1 << 32, 1 << 60, HIGH - 1, HIGH)
    rates = ((1, 2), (2, 4), (1, 1), (2, 1), (3, 2), (7, 13), (13, 7),
             (LIMIT, LIMIT), (LIMIT - 1, LIMIT), (LIMIT, LIMIT - 1), (1, LIMIT))
    yield from ((amount, n, d, recipients) for amount, (n, d), recipients in product(amounts, rates, patterns))
    many = tuple((1000 + 37 * i, LIMIT - i if i % 5 else 0) for i in range(64))
    for amount in (LOW, -37, 0, 37, HIGH):
        for rate in ((LIMIT, LIMIT), (3, 7), (7, 3)):
            yield amount, *rate, many


def observe(call, amount, n, d, recipients):
    """Use separate read-only inputs and guard the exact number of output words."""
    ids, weights = zip(*recipients, strict=True)
    length = len(recipients)
    labels = (c.c_uint64 * length)(*ids)
    values = (c.c_uint64 * length)(*weights)
    output = (c.c_int64 * (length + 3))(*([MARKER] * (length + 3)))
    out = c.cast(c.byref(output, 8), c.POINTER(c.c_int64))
    tag = call(amount, n, d, labels, values, length, out)
    assert tuple(labels) == ids and tuple(values) == weights
    assert tag in (0, 1) and output[0] == output[-1] == MARKER
    if tag == 0:
        assert all(value == MARKER for value in output)
        return None
    return output[1], list(output[2:-1])


def matrix(path, variant):
    """Compare the native pure result to independent exact arithmetic and reorder every input."""
    call = c.CDLL(str(path)).llmlang_c_allocate
    call.argtypes = [c.c_int64, c.c_uint64, c.c_uint64, c.POINTER(c.c_uint64), c.POINTER(c.c_uint64),
                     c.c_uint64, c.POINTER(c.c_int64)]
    call.restype = c.c_int32
    counts, stream, samples = Counter(), sha256(), {}
    for amount, n, d, recipients in inputs():
        quantity = Fraction(amount * n, d)
        nearest = round(quantity)
        target = nearest
        if variant == "midpoint_toward_zero" and quantity.denominator == 2:
            target = int(quantity)
        expected = (target, allocation(target, recipients, variant == "ties_descending")) if LOW <= target <= HIGH else None
        correct = (nearest, allocation(nearest, recipients)) if LOW <= nearest <= HIGH else None
        result = observe(call, amount, n, d, recipients)
        assert result == expected, (variant, amount, n, d, recipients, result, expected)
        reordered = observe(call, amount, n, d, recipients[::-1])
        assert reordered == (None if result is None else (result[0], result[1][::-1]))
        if result is not None:
            assert sum(result[1]) == result[0]
            assert all(not share for share, (_, w) in zip(result[1], recipients, strict=True) if w == 0)
        tie_total = quantity.denominator == 2
        changed = result != correct
        counts.update(cases=1, overflow=int(result is None), disagreement=int(changed),
                      reordered=1, midpoint=int(tie_total), over_u32_weight=int(sum(w for _, w in recipients) > LIMIT),
                      over_u64_product=int(abs(amount * n) > (1 << 64) - 1),
                      quota_enumeration_cases=int(len(recipients) <= 6 and result is not None))
        observed = (amount, n, d, recipients, result)
        if changed:
            samples.setdefault("mutant", observed)
        if amount in (5, -7, -1) and (n, d) == (1, 2) and recipients == ((8, 1), (3, 1), (5, 1)):
            samples[str(amount)] = observed
        if amount == LOW and result is not None and result[0] == LOW:
            samples.setdefault("minimum", observed)
        if result is None:
            samples.setdefault("overflow", observed)
        if len(recipients) == 64:
            samples.setdefault("sixty_four_recipients", observed)
        stream.update(encoded(observed) + b"\n")
    return {"counts": counts, "digest": stream.hexdigest(), "examples": samples}


def main():
    """Check mathematical lemmas, exact call binding and all native quotient and quota controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    proof = HERE / "Wide.lean"
    axioms = subprocess.check_output([str(args.lean), "-DwarningAsError=true", str(proof)],
                                     timeout=45, text=True).splitlines()
    standard = {"propext", "Classical.choice", "Quot.sound"}
    assert len(axioms) == 15 and all(set(line.partition("[")[2].rstrip("]").split(", ")) <= standard
                                     for line in axioms if "[" in line)
    variants = {}
    with TemporaryDirectory(prefix="llmlang-t47-") as folder:
        for variant in ("reference", "ties_descending", "midpoint_toward_zero"):
            try:
                with server(args.server, Path(folder) / variant) as client:
                    package, exact = author(client, variant)
                    builds = {}
                    for level, optimize in (("O0", False), ("O3", True)):
                        compiled = client.call("build_package", {"snapshot_id": package["snapshot_id"],
                                                                  "target": "linux-x86_64",
                                                                  "artifact_kind": "c_shared", "optimize": optimize})
                        builds[level] = matrix(Path(compiled["artifact"]), variant)
                    assert builds["O0"] == builds["O3"]
                    variants[variant] = {"objects": exact, "builds": builds,
                                         "binding": digest(encoded({"subjects": exact, "model": digest(proof.read_bytes())}))}
            finally:
                shutdown_suite_daemons()
    before, after = (variants[name] for name in ("reference", "midpoint_toward_zero"))
    assert before["objects"]["subject"]["allocate"]["source"] == after["objects"]["subject"]["allocate"]["source"]
    assert before["objects"]["subject"]["round"]["identity"] != after["objects"]["subject"]["round"]["identity"]
    assert before["binding"] != after["binding"]
    print(json.dumps({"axioms": axioms, "variants": variants, "python": platform.python_version(),
                      "lean": subprocess.check_output([str(args.lean), "--version"], text=True).strip(),
                      "tools": {name: digest(path.read_bytes()) for name, path in vars(args).items()},
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), proof, *(HERE / (name + ".body.json") for name in SIGNATURES),
                          ROOT / "agent-test-tasks/examples/T47-rounded-allocation.md")}}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
