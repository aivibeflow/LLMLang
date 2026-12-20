"""Compare source-level F64 rounding, actual proof statuses and native LLMLang execution."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import struct
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
NUMERIC = HERE.parent / "BINARY64-CONTRACTION-01/run.py"
numeric = runpy.run_path(str(NUMERIC))
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

VERSION = "2.5.8.1.1"
SIGNATURE = "(x: U64, y: U64, z: U64) -> U64"
VARIANTS = {"split": "(a * b) + c", "reassociated": "a * (b + c)"}
ARGUMENTS = ("x", "y", "z")
SIGNED = numeric["SIGN"]
NAN = numeric["NAN"]
EXPONENT = numeric["INFINITY"]


def bit_text(word):
    """Form a magnitude-independent fixed hexadecimal word for authored predicates."""
    return f"0x{word:016x}"


def rule(kind, goal):
    """Specify one literal parser input under the public contract API."""
    return {"kind": kind, "predicate": goal}


def source(expr):
    """Build the exact native integer-ABI wrapper around the floating expression."""
    return ("{ let a = bitcast::<U64, F64>(x); let b = bitcast::<U64, F64>(y); "
            f"let c = bitcast::<U64, F64>(z); bitcast::<F64, U64>({expr}) }}")


def author(client, name, expr, rules, *, succeeds=True):
    """Author exact typed source and contract through a normal workspace ChangeSet."""
    work = client.call("create_package", {"name": name, "language_version": VERSION})
    contract = local("goal")
    interface = local("api")
    return client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], "rounding", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "goal", "rules": rules},
        {"op": "put_function", "id": "subject", "signature": SIGNATURE, "canonical_body": source(expr),
         "provided_contract": contract},
        {"op": "put_interface", "id": "api", "name": f"{name}.api", "public_contract": contract},
        {"op": "bind", "interface": interface, "implementation": local("subject"), "expected_implementation": None},
        {"op": "put_export", "interface": interface,
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_rounding_probe"}},
    ]), succeeds=succeeds)


def bit_oracle(variant, args):
    """Use exact fractions, classified exceptional operands and separate roundings."""
    a, b, c = args
    if variant == "split":
        return numeric["reference"](a, b, c)[0]
    total = numeric["combine"](b, c)
    sign = (a ^ total) & SIGNED
    kind = numeric["product_kind"](a, total)
    if kind == "nan":
        return NAN
    if kind == "inf":
        return EXPONENT | sign
    return numeric["rounded"](numeric["value"](a) * numeric["value"](total), sign)


def observe(client, work, expr, expected):
    """Bind proof dispositions and the actual stored source to one exact subject."""
    impl = work["identities"]["subject"]
    obj = read_object(client, f"llmlang://workspace/{work['workspace_id']}/object/functions/{impl}")
    assert obj["row"]["canonical_body"] == source(expr)
    report = client.call("verify_workspace", scope(work))["report"]["report"]
    assert report["status"] == expected, (expected, report)
    return {"identities": work["identities"], "subject_sha256": obj["content_hash"], "status": report["status"],
            "floating_checks": report.get("floating_checks", [])}


def refusal(client, work):
    """Check that an unresolved or refuted formal claim cannot publish."""
    result = client.call("commit_workspace", scope(work), succeeds=False)
    assert result["code"] == "VerificationFailed"
    return result["code"]


def proof_checks(client):
    """Compare bounded exact claims with an arithmetic representation limit and an actual timeout."""
    split = VARIANTS["split"]
    wanted = "((f64_from_bits(x) * f64_from_bits(y)) + f64_from_bits(z))"
    received = "f64_from_bits(result)"
    raw_claim = f"is_nan({received}) == is_nan({wanted}) and (is_nan({wanted}) or result == bits({wanted}))"
    error = author(client, "raw_nan_word", split, [rule("ensures", raw_claim)], succeeds=False)
    assert error["code"] == "ValidationFailed" and "bits cannot observe NaN payloads" in error["message"]
    known_value = (f"(is_nan({wanted}) and is_nan({received})) or "
                   f"(is_finite({wanted}) and exact({received}, {wanted})) or "
                   f"(not is_nan({wanted}) and not is_finite({wanted}) and {received} == {wanted})")
    general = author(client, "all_f64_values", split, [rule("ensures", known_value)])
    broad = observe(client, general, split, "UNKNOWN")
    body, = (row for row in broad["floating_checks"] if row["kind"] == "body_conformance")
    assert body["diagnostic"] == "verification time limit"
    broad["publication"] = refusal(client, general)
    examples = {**numeric["WITNESSES"], "nan_category": (EXPONENT, 0, 0x3FF0000000000000)}
    bounded = {}
    for label, inputs in examples.items():
        goal = bit_oracle("split", inputs)
        requirement = " and ".join(f"{arg} == {bit_text(word)}" for arg, word in zip(ARGUMENTS, inputs, strict=True))
        guarantee = "is_nan(f64_from_bits(result))" if goal == NAN else f"result == {bit_text(goal)}"
        outcomes = {}
        for variant, expr in VARIANTS.items():
            wanted_status = "VERIFIED" if bit_oracle(variant, inputs) == goal else "REJECTED"
            work = author(client, f"{variant}_{label.replace('-', '_')}", expr,
                          [rule("requires", requirement), rule("ensures", guarantee)])
            check = observe(client, work, expr, wanted_status)
            if wanted_status == "REJECTED":
                body, = (row for row in check["floating_checks"] if row["kind"] == "body_conformance")
                witness = body["counterexample"]
                assert tuple(int(witness[key]["bits"], 16) for key in ARGUMENTS) == inputs
                assert numeric["canonical"](int(witness["result"]["bits"], 16)) == bit_oracle(variant, inputs)
                check["publication"] = refusal(client, work)
            else:
                client.call("commit_workspace", scope(work))
                check["publication"] = "published"
            outcomes[variant] = check
        bounded[label] = {"inputs": [bit_text(bit) for bit in inputs], "expected": bit_text(goal), "checks": outcomes}
    return {"computed_nan_payload": {"code": error["code"], "predicate": raw_claim,
                                     "diagnostic": error["message"].split(": ", 1)[1]},
            "unrestricted_classification": broad, "bounded": bounded}


def operand_cases():
    """Cross all three roles of the archived operand corpus."""
    return tuple(product(numeric["OPERANDS"], repeat=3))


def native(client, triples):
    """Run broader native controls with no behavioral contract and compare every result."""
    rows = {}
    for variant, expr in VARIANTS.items():
        work = author(client, f"{variant}_native", expr, [])
        exact = observe(client, work, expr, "NO_OBLIGATIONS")
        published = client.call("commit_workspace", scope(work))
        outcomes = {}
        for level in (0, 3):
            built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": level != 0})
            fn = ctypes.CDLL(built["artifact"]).llmlang_c_rounding_probe
            fn.restype, fn.argtypes = ctypes.c_uint64, [ctypes.c_uint64] * 3
            raw, normalized, nans, differs = sha256(), sha256(), 0, 0
            for inputs in triples:
                actual = fn(*inputs)
                result = numeric["canonical"](actual)
                quantized = bit_oracle(variant, inputs)
                assert result == quantized, (variant, inputs, actual, quantized)
                nans += result == NAN
                differs += result != bit_oracle("split", inputs)
                raw.update(struct.pack(">Q", actual))
                normalized.update(struct.pack(">Q", result))
            outcomes[level] = {"cases": len(triples), "nan_results": nans, "disagreements_from_split": differs,
                               "raw_sha256": raw.hexdigest(), "normalized_sha256": normalized.hexdigest()}
        assert outcomes[0]["normalized_sha256"] == outcomes[3]["normalized_sha256"]
        rows[variant] = {"subject": exact, "results": outcomes}
    return rows


def main():
    """Retain actual Toolchain verdicts, native results and exact archive inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    triples = operand_cases()
    with TemporaryDirectory(prefix="llmlang-f64-rounding-") as work:
        try:
            with server(args.server, Path(work) / "server") as client:
                proofs = proof_checks(client)
                native_variants = native(client, triples)
        finally:
            shutdown_suite_daemons()
    sources = (Path(__file__), NUMERIC, TESTS / "mcp_e2e.py", ROOT / "draft/src/server/floating_native.rs")
    print(json.dumps({"python": platform.python_version(), "machine": platform.machine(),
                      "tools_sha256": {label: sha256(path.read_bytes()).hexdigest() for label, path in (
                          ("server", args.server), ("rustc", Path(shutil.which("rustc")).resolve()),
                          ("z3", Path(os.environ["Z3"])),
                      )},
                      "source_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest()
                                        for path in sources},
                      "input_words": [bit_text(word) for word in numeric["OPERANDS"]],
                      "proofs": proofs, "native": native_variants}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
