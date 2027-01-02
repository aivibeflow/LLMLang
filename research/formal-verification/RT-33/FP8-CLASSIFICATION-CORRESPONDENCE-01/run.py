"""Replay actual FP8 classification subjects, SMT wire predicates, and integer ABI artifacts."""

import argparse
from collections import Counter
import ctypes
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import shlex
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons, stop_suite_daemon

EDITION = "2.5.8.1.1"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
PROVIDER_PUBLIC = (
    "(is_finite(value) and result == 0) or "
    "(not is_finite(value) and not is_nan(value) and result == 1) or "
    "(is_nan(value) and result == 2)"
)
FORMATS = {
    "e4m3fn": ("F8E4M3FN", "if (raw & 0x7fu8) == 0x7fu8 { 2u8 } else { 0u8 }"),
    "e5m2": ("F8E5M2", "if (raw & 0x7cu8) != 0x7cu8 { 0u8 } else "
                         "if (raw & 0x03u8) == 0u8 { 1u8 } else { 2u8 }"),
}


def fingerprint(path):
    """Hash an actual file in bounded chunks."""
    checksum = sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            checksum.update(chunk)
    return checksum.hexdigest()


def reference(format_id, word):
    """Decode the independent exponent/fraction rule using integer division."""
    magnitude = word % 128
    if format_id == "e4m3fn":
        exponent, fraction = divmod(magnitude, 8)
        return 2 if (exponent, fraction) == (15, 7) else 0
    exponent, fraction = divmod(magnitude, 4)
    return 0 if exponent < 31 else (1 if fraction == 0 else 2)


def verified_source(client, work, identity, body):
    """Tie the exact API body and hash to the workspace read model."""
    resource = read_object(client, f"llmlang://workspace/{work['workspace_id']}/object/functions/{identity}")
    assert resource["row"]["canonical_body"] == body, resource
    return {"body": body, "impl_hash": identity, "resource_content_hash": resource["content_hash"]}


def author(client, case, format_id, logic_id):
    """Author a floating provider with normal package, contract, function and binding APIs."""
    primitive = FORMATS[format_id][0]
    logic = FORMATS[logic_id][1]
    body = f"{{ let raw = bitcast::<{primitive}, U8>(value); {logic} }}"
    package = client.call("create_package", {"name": case, "language_version": EDITION})
    work = client.call("apply_change_set", apply_request(package["workspace_id"], package["revision"],
        "fp8-classifier", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "provided",
             "rules": [{"kind": "ensures", "predicate": PROVIDER_PUBLIC}]},
            {"op": "put_function", "id": "provider", "signature": f"(value: {primitive}) -> U8",
             "canonical_body": body, "provided_contract": local("provided"), "arch": "x86_64"},
            {"op": "put_interface", "id": "api", "name": f"{case}.api",
             "public_contract": local("provided")},
            {"op": "bind", "interface": local("api"), "implementation": local("provider"),
             "arch": "x86_64", "expected_implementation": None},
        ]))
    source = verified_source(client, work, work["identities"]["provider"], body)
    return work, source | {"format": primitive, "classifier": logic_id}


def solver_transcript(path):
    """Extract exact check segments with only execution-time budgets normalized."""
    raw = path.read_text()
    assert raw.startswith("(get-info :version)\n")
    queries = re.findall(r"^\(reset\)\n.*?^\(check-sat\)\n", raw, re.M | re.S)
    assert len(queries) == len(re.findall(r"^\(check-sat(?:-using)?\b", raw, re.M))
    return [re.sub(r"^\(set-option :timeout [0-9]+\)$", "(set-option :timeout 10000)", query, flags=re.M)
            for query in queries]


def run_solver(command, text, expected):
    """Require an exact verdict stream and a clean subprocess."""
    process = subprocess.run(command, input=text, encoding="utf-8", capture_output=True, timeout=40)
    verdicts = process.stdout.splitlines()
    assert process.returncode == 0 and not process.stderr and verdicts == expected, (
        command, process.returncode, process.stderr, verdicts[:12])
    return sha256(process.stdout.encode()).hexdigest()


def wire_replay(z3, cvc5, queries, witnesses):
    """Replay all five live checks and all 256 pins of the actual body query."""
    assert len(queries) == 5, len(queries)
    expected = ["sat", "sat" if witnesses else "unsat", "sat", "unsat", "unsat"]
    for index, query in enumerate(queries):
        run_solver([z3, "-in", "-smt2"], query, [expected[index]])
    body = queries[1]
    assert "(declare-const v0 (_ BitVec 8))" in body
    controls = []
    for word in range(256):
        controls.append(f"(push 1)\n(assert (= v0 #x{word:02x}))\n(check-sat)\n(pop 1)\n")
    stream = body + "".join(controls)
    all_expected = [expected[1], *("sat" if word in witnesses else "unsat" for word in range(256))]
    cvc5_wire = re.sub(r"^\(set-option :timeout [0-9]+\)\n", "", stream, flags=re.M)
    cvc5_wire = cvc5_wire.replace("(reset)\n", "(reset)\n(set-logic ALL)\n", 1)
    cvc5_command = [cvc5, "--lang=smt2", "--incremental", "--tlimit-per=10000"]
    cvc5_mode = "default"
    outputs = {"z3": run_solver([z3, "-in", "-smt2"], stream, all_expected)}
    default_refusal = None
    if "(_ to_fp 5 3)" in body:
        refused = subprocess.run(cvc5_command, input=cvc5_wire, text=True, capture_output=True, timeout=10)
        assert refused.returncode == 1 and not refused.stderr, refused
        default_refusal = refused.stdout.strip()
        assert "type whose size is 5/3 is not supported" in default_refusal and "--fp-exp" in default_refusal
        cvc5_mode = "experimental_fp"
        cvc5_command += ["--fp-exp"]
    outputs["cvc5"] = run_solver(cvc5_command, cvc5_wire, all_expected)
    return {
        "live_checks": dict(zip(("body_domain", "body_violation", "provider_domain",
                                 "precondition_violation", "refinement_projection"), expected, strict=True)),
        "body_ground_checks_per_solver": 256,
        "cvc5_mode": cvc5_mode,
        "cvc5_default_refusal": default_refusal,
        "ground_output_sha256": outputs,
    }


def native(client, work, case, format_id, expect):
    """Build the published provider behind a U8 bridge and execute both optimizers."""
    primitive = FORMATS[format_id][0]
    contract = local("abi_contract")
    body = f"{{ {case}::api(bitcast::<U8, {primitive}>(value)) }}"
    provider = work["identities"]
    work = client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], "fp8-abi", [
        {"op": "put_contract", "id": "abi_contract", "rules": [{"kind": "ensures", "predicate": "result <= 2"}]},
        {"op": "put_function", "id": "entry", "signature": "(value: U8) -> U8", "canonical_body": body,
         "provided_contract": contract},
        {"op": "put_interface", "id": "entry_api", "name": f"{case}.entry", "public_contract": contract},
        {"op": "bind", "interface": local("entry_api"), "implementation": local("entry"), "expected_implementation": None},
        {"op": "put_export", "interface": local("entry_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_fp8_classify"}},
    ]))
    source = verified_source(client, work, work["identities"]["entry"], body)
    verified = client.call("verify_workspace", scope(work))["report"]["report"]
    assert verified["status"] == "VERIFIED", verified
    rows = [row for row in verified["floating_checks"] if row["implementation_hash"] == work["identities"]["entry"]]
    assert {row["kind"] for row in rows} == {"body_conformance", "public_refinement"}, rows
    assert all(row["status"] == "VERIFIED" for row in rows), rows
    published = client.call("commit_workspace", scope(work))
    bindings = json.loads((Path(published["package_path"]) / "bindings.json").read_text())
    actual = {(row["interfaceHash"], row["implHash"]) for row in bindings}
    assert actual == {(provider["api"], provider["provider"]),
                      (work["identities"]["entry_api"], work["identities"]["entry"])}
    observations = {}
    for level in (0, 3):
        built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                            "artifact_kind": "c_shared", "optimize": level == 3})
        artifact = Path(built["artifact"])
        function = ctypes.CDLL(str(artifact)).llmlang_c_fp8_classify
        function.argtypes = [ctypes.c_uint8]
        function.restype = ctypes.c_uint8
        values = bytes(function(word) for word in range(256))
        assert values == expect, (case, level, values.hex(), expect.hex())
        observations[level] = {"calls": len(values), "artifact_bytes": artifact.stat().st_size,
                               "artifact_sha256": fingerprint(artifact), "native_table_hex": values.hex()}
    return {"bridge": source, "bridge_checks": rows, "bindings": bindings, "optimized": observations}


def experiment(args, scratch):
    """Keep every fixture's first wire run in an isolated normal Toolchain daemon."""
    results = {}
    for format_id in FORMATS:
        other, = set(FORMATS) - {format_id}
        for logic_id in (format_id, other):
            case = f"fp8_{format_id}_{logic_id}"
            trace = scratch / f"{case}.wire"
            wrapper = scratch / f"{case}-z3"
            wrapper.write_text(f'#!/bin/sh\ntee -a {shlex.quote(str(trace))} | {shlex.quote(str(args.z3))} "$@"\n')
            wrapper.chmod(0o755)
            oracle = bytes(reference(format_id, word) for word in range(256))
            actual = bytes(reference(logic_id, word) for word in range(256))
            mismatches = {word: {"expected": oracle[word], "body": actual[word]}
                          for word in range(256) if oracle[word] != actual[word]}
            expected = "REJECTED" if mismatches else "VERIFIED"
            with patch.dict(os.environ, {"Z3": str(wrapper)}), server(args.server, scratch / case) as client:
                work, source = author(client, case, format_id, logic_id)
                report = client.call("verify_workspace", scope(work))["report"]["report"]
                assert report["status"] == expected, report
                rows = {row["kind"]: row for row in report["floating_checks"]}
                body, refinement = rows["body_conformance"], rows["public_refinement"]
                assert body["status"] == expected and refinement["status"] == "VERIFIED", rows
                assert refinement["interface_hash"] == work["identities"]["api"], rows
                for row in rows.values():
                    assert row["implementation_hash"] == source["impl_hash"]
                    assert row["contract_hash"] == row["provided_contract_hash"] == work["identities"]["provided"]
                if mismatches:
                    witness = body["counterexample"]
                    assert body["failed"] == "body-postcondition" and body["predicate"] == PROVIDER_PUBLIC
                    value = int(witness["value"]["bits"], 16)
                    result = int(witness["result"]["bits"], 16)
                    assert witness["value"]["type"] == FORMATS[format_id][0]
                    assert witness["result"]["type"] == "U8"
                    assert value in mismatches and result == mismatches[value]["body"]
                queries = solver_transcript(trace)
                output = args.captured / f"{case}.smt2"
                output.write_text("".join(queries))
                replay = wire_replay(args.z3, args.cvc5, queries, mismatches)
                if mismatches:
                    refusal = client.call("commit_workspace", scope(work), succeeds=False)
                    assert refusal["code"] == "VerificationFailed", refusal
                    publication = {"disposition": refusal["code"]}
                else:
                    publication = native(client, work, case, format_id, oracle)
            stop_suite_daemon(scratch / case)
            shutil.rmtree(scratch / case)
            results[case] = {
                "source": source, "provider_identities": work["identities"], "checks": rows,
                "reference_table_hex": oracle.hex(), "reference_counts": dict(Counter(oracle)),
                "source_counterexamples": {f"{word:02x}": value for word, value in mismatches.items()},
                "capture": {"file": output.name, "sha256": fingerprint(output)},
                "wire": replay, "publication": publication,
            }
    assert len({case["provider_identities"]["provided"] for case in results.values()}) == 1
    assert len({case["source"]["impl_hash"] for case in results.values()}) == len(results)
    assert len({case["capture"]["sha256"] for case in results.values()}) == len(results)
    return results


def main():
    """Record exact capture, proof, target and reference oracle identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "z3", "cvc5"):
        parser.add_argument(arg, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("captured", type=Path)
    args = parser.parse_args()
    assert fingerprint(args.server) == SERVER_SHA256
    maintained = [TESTS / "mcp_e2e.py", *(ROOT / "draft/src/server" / name for name in
                  ("float_verification.rs", "floating_native.rs", "floating_terms.rs", "floating_body.rs",
                   "z3_solver.rs", "native_small_float.rs"))]
    for path in maintained:
        archived = subprocess.check_output(["git", "show", f"{SERVER_SOURCE}:{path.relative_to(ROOT)}"], cwd=ROOT)
        assert archived == path.read_bytes(), path
    args.captured.mkdir(parents=True, exist_ok=True)
    try:
        with TemporaryDirectory(prefix="llmlang-fp8-class-") as work:
            outcomes = experiment(args, Path(work))
    finally:
        shutdown_suite_daemons()
    rustc = Path(shutil.which("rustc")).resolve()
    executables = {"server": args.server, "z3": args.z3, "cvc5": args.cvc5, "rustc": rustc}
    print(json.dumps({
        "edition": EDITION, "python": platform.python_version(), "machine": platform.machine(),
        "server_source_revision": SERVER_SOURCE,
        "tools": {name: fingerprint(path) for name, path in executables.items()},
        "versions": {name: subprocess.check_output([executables[name], flag], encoding="utf8").splitlines()[0]
                     for name, flag in (("z3", "-version"), ("cvc5", "--version"), ("rustc", "--version"))},
        "source_sha256": {str(path.relative_to(ROOT)): fingerprint(path) for path in (Path(__file__), *maintained)},
        "provider_and_public_predicate": PROVIDER_PUBLIC, "fixtures": outcomes,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
