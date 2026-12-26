"""Check exact Boolean source witnesses across same-wire concurrent solver requests."""

from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from hashlib import file_digest, sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import subprocess
from threading import Barrier

HERE = Path(__file__).resolve().parent
FIXTURE_DIGEST = "84382ad9e4a26d896d247dbc6e7a869cc7d2d71dc11cf3f6c6fac2e1d98c5e1f"
TOOLS = {
    "z3": ("3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
           ["-in", "-smt2"]),
    "cvc5": ("6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102",
             ["--lang=smt2"]),
}
SORTS = {"auditWritten": "Bool", "requestGranted": "Bool"}
WIRES = ("p", "q")
MODEL = re.compile(r"sat\s+\(\s*\(p\s+(true|false)\)\s*\(q\s+(true|false)\)\s*\)\s*")
ENV = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def byte_digest(data):
    return sha256(data).hexdigest()


def object_digest(value):
    return byte_digest(json.dumps(value, sort_keys=True, separators=(",", ":")).encode())


def unique_counterexample(source):
    """Enumerate the four source valuations using implication semantics."""
    names = sorted(source["input_sorts"])
    valuations = [dict(zip(names, values, strict=True))
                  for values in product((False, True), repeat=len(names))]
    failures = [valuation for valuation in valuations
                if valuation[source["antecedent"]] and not valuation[source["consequent"]]]
    require(len(failures) == 1, "expected exactly one source counterexample")
    return failures[0]


def compile_request(profile, job, source, producer, producer_digest):
    """Lower the fixed typed implication to the negated Boolean solver query."""
    projection = job["projection"]
    require(source["input_sorts"] == SORTS
            and {source["antecedent"], source["consequent"]} == set(SORTS),
            "unsupported source")
    require(set(projection) == set(WIRES) and set(projection.values()) == set(SORTS),
            "invalid typed projection")
    reverse = {source_name: wire for wire, source_name in projection.items()}
    wire = "\n".join([
        "(set-option :produce-models true)",
        "(set-logic QF_UF)",
        "(declare-const p Bool)",
        "(declare-const q Bool)",
        f"(assert {reverse[source['antecedent']]})",
        f"(assert (not {reverse[source['consequent']]}))",
        "(check-sat)",
        "(get-value (p q))",
        "(exit)",
        "",
    ])
    binding = {
        "profile": profile,
        "job": job["id"],
        "claim": job["source"],
        "polarity": "counterexample",
        "source_sha256": object_digest(source),
        "projection_sha256": object_digest(projection),
        "wire_sha256": byte_digest(wire.encode()),
        "producer": producer,
        "producer_sha256": producer_digest,
    }
    return {"wire": wire, "binding": binding, "projection": projection, "source": source}


def decode(request, stdout):
    values = MODEL.fullmatch(stdout)
    require(values is not None, "unsupported model shape")
    return {request["projection"][wire]: value == "true"
            for wire, value in zip(WIRES, values.groups(), strict=True)}


def accept(request, receipt):
    """Check provenance, the complete decoded witness and the source semantics."""
    if receipt["binding"] != request["binding"]:
        return "receipt_binding_mismatch"
    if byte_digest(receipt["stdout"].encode()) != receipt["payload_sha256"]:
        return "payload_digest_mismatch"
    try:
        decoded = decode(request, receipt["stdout"])
    except ValueError:
        return "unsupported_model"
    if decoded != receipt["source_witness"]:
        return "projection_mismatch"
    if decoded != unique_counterexample(request["source"]):
        return "false_source_counterexample"
    return "checked"


def run_worker(binary, flags, request, start):
    start.wait(timeout=15)
    result = subprocess.run([binary, *flags], input=request["wire"].encode("ascii"), timeout=10,
                            env=ENV, capture_output=True, check=False)
    require(result.returncode == 0 and not result.stderr, f"{binary.name} solver failed")
    stdout = result.stdout.decode("ascii")
    return {"binding": request["binding"], "stdout": stdout,
            "payload_sha256": byte_digest(result.stdout),
            "source_witness": decode(request, stdout)}


def run_engine(binary, engine, fixtures):
    binary_digest, flags = TOOLS[engine]
    with binary.open("rb") as program:
        require(file_digest(program, "sha256").hexdigest() == binary_digest,
                f"unexpected {engine} executable")
    version = subprocess.run([binary, "--version"], timeout=10, env=ENV, capture_output=True,
                             text=True, check=True).stdout.splitlines()[0]
    requests = {
        job["id"]: compile_request(fixtures["profile"], job, fixtures["sources"][job["source"]],
                                   engine, binary_digest)
        for job in fixtures["jobs"]
    }
    require(len(requests) == 3, "expected three distinct jobs")
    start = Barrier(len(requests))
    with ThreadPoolExecutor(max_workers=len(requests)) as pool:
        pending = {name: pool.submit(run_worker, binary, flags, request, start)
                   for name, request in requests.items()}
        receipts = {name: result.result() for name, result in reversed(list(pending.items()))}
    require(len({request["binding"]["wire_sha256"] for request in requests.values()}) == 1,
            "transport wires differ")
    require(len({receipt["payload_sha256"] for receipt in receipts.values()}) == 1,
            "solver payload bytes differ within the engine")
    direct = {name: accept(request, receipts[name]) for name, request in requests.items()}
    require(all(status == "checked" for status in direct.values()), "matched witness refused")

    mislabeled = deepcopy(receipts["audit"])
    mislabeled["source_witness"] = receipts["grant"]["source_witness"]
    false_payload = "sat\n((p true) (q true))\n"
    corrupt = {**receipts["grant"], "stdout": false_payload}
    false_model = {**corrupt, "payload_sha256": byte_digest(false_payload.encode()),
                   "source_witness": decode(requests["grant"], false_payload)}
    truncated = "sat\n((p true))\n"
    incomplete_model = {**corrupt, "stdout": truncated,
                        "payload_sha256": byte_digest(truncated.encode())}
    controls = {
        "foreign_projection_receipt": accept(requests["audit"], receipts["grant"]),
        "duplicate_source_foreign_job": accept(requests["grant-recheck"], receipts["grant"]),
        "foreign_decoded_witness_with_current_binding": accept(requests["audit"], mislabeled),
        "modified_payload_keeps_old_digest": accept(requests["grant"], corrupt),
        "complete_model_falsifies_no_contract": accept(requests["grant"], false_model),
        "incomplete_model": accept(requests["grant"], incomplete_model),
    }
    require(controls == {
        "foreign_projection_receipt": "receipt_binding_mismatch",
        "duplicate_source_foreign_job": "receipt_binding_mismatch",
        "foreign_decoded_witness_with_current_binding": "projection_mismatch",
        "modified_payload_keeps_old_digest": "payload_digest_mismatch",
        "complete_model_falsifies_no_contract": "false_source_counterexample",
        "incomplete_model": "unsupported_model",
    }, f"unexpected {engine} refusal")
    job = deepcopy(fixtures["jobs"][0])
    job["projection"]["q"] = job["projection"]["p"]
    try:
        compile_request(fixtures["profile"], job, fixtures["sources"][job["source"]],
                        engine, binary_digest)
    except ValueError as error:
        require(str(error) == "invalid typed projection", "unexpected projection refusal")
        controls["non_bijective_projection"] = "invalid_typed_projection"
    else:
        raise ValueError("non-bijective projection accepted")

    copied_witness_matches = (
        receipts["grant"]["source_witness"] == unique_counterexample(requests["audit"]["source"])
    )
    require(not copied_witness_matches, "the wire-only control must copy an invalid witness")
    return {"version": version, "args": flags, "requests": requests, "receipts": receipts,
            "matched_admission": direct, "controls": controls,
            "wire_only_copied_witness_satisfies_audit_counterexample": copied_witness_matches}


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("z3", type=Path)
    parser.add_argument("cvc5", type=Path)
    args = parser.parse_args()
    source = (HERE / "requests.json").read_bytes()
    require(byte_digest(source) == FIXTURE_DIGEST, "unexpected fixture bytes")
    fixtures = json.loads(source)
    evidence = {engine: run_engine(getattr(args, engine).resolve(), engine, fixtures)
                for engine in TOOLS}
    print(json.dumps({"python": platform.python_version(), "fixture_sha256": byte_digest(source),
                      "logic": "QF_UF", "valuations_per_source": 4, "engines": evidence},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
