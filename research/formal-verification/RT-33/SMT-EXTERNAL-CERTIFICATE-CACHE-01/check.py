"""Trace normal state certificate admission from a cold local proof cache."""

import argparse
import base64
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import published_verification_runs, scope, server, shutdown_suite_daemons, stop_suite_daemon
from verification_certificate_target import author, check

PIN = "ed47c9fde55b0fa52cc119adaf37ef195a5fb6af"
NAME = "smt12_cache_account"
FORMAT = "alethe/carcara-qf-lia-v1"
BOUNDS = {"U64": (0, (1 << 64) - 1), "I64": (-(1 << 63), (1 << 63) - 1)}


def git_blob(path):
    """Read an exact checked-in input from the plan checkpoint."""
    return subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)


def file_digest(path):
    """Identify the actual executable or source with bounded memory."""
    checksum = sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(2**20), b""):
            checksum.update(block)
    return checksum.hexdigest()


def rows(directory):
    """Decode the actual checker calls for one cold workspace."""
    log = directory / "checks.jsonl"
    return [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []


def wire_and_key(kind, semantics):
    """Reconstruct the complete query and canonical cache key independently."""
    lo, hi = BOUNDS[kind]
    lower_literal = f"(- {-lo})" if lo < 0 else str(lo)
    wire = ("(set-logic QF_LIA)\n(declare-const arg_0 Int)\n"
            f"(assert (>= arg_0 {lower_literal}))\n(assert (<= arg_0 {hi}))\n"
            "(assert (not (>= arg_0 0)))\n(check-sat)\n(exit)\n")
    payload = json.dumps(["llmlang-certificate-query/v1", FORMAT, semantics, wire], separators=(",", ":")).encode()
    return wire, sha256(payload).hexdigest()


def environment(args, directory, proxy, produce=False):
    """Select the exact ordinary tools and record each external checker invocation."""
    directory.mkdir()
    return {
        "Z3": str(args.z3), "LLMLANG_CERTIFICATE_CVC5": str(args.cvc5 if produce else directory / "none"),
        "LLMLANG_CERTIFICATE_CARCARA": str(proxy), "LLMLANG_SMT12_REAL_CHECKER": str(args.carcara),
        "LLMLANG_SMT12_CHECK_LOG": str(directory / "checks.jsonl"), "LC_ALL": "C",
    }


def mint(args, root, proxy, unsigned_wire, unsigned_key):
    """Create one real checked certificate through the ordinary state proof route."""
    origin = root / "origin"
    env = environment(args, origin, proxy, produce=True)
    state = origin / "state"
    with patch.dict(os.environ, env), server(args.server, state) as client:
        work = author(client, NAME, "U64")
        ok, proof = check(client, work)
        assert ok and proof["status"] == "VERIFIED" and proof["solver_check"] is True
        certificate = proof["checked_certificate"]
        assert certificate["format"] == FORMAT
        assert proof["certificate_evidence"]["source"] == "generated"
        assert proof["certificate_evidence"]["query_digest"] == unsigned_key
    stop_suite_daemon(state)
    payload = base64.b64decode(certificate["payload"], validate=True)
    lookup, = rows(origin)
    assert lookup == {"wire": unsigned_wire, "payload_sha256": sha256(payload).hexdigest(),
                      "stdout": "valid", "exit": 0}
    return payload, certificate, work["identities"], lookup


def oracle(z3, wire, kind):
    """Cross-check exact assertion polarity with an independent integer-range model."""
    query = wire.removesuffix("(exit)\n")
    if kind == "I64":
        query = "(set-option :produce-models true)\n" + query + "(get-value (arg_0))\n"
    result = subprocess.run([z3, "-in", "-smt2"], input=query + "(exit)\n", capture_output=True,
                            text=True, check=True, timeout=7)
    assert not result.stderr
    lo, hi = BOUNDS[kind]
    if lo >= 0:
        assert result.stdout.strip() == "unsat"
        return {"search": "unsat", "integer_oracle": "all admitted values nonnegative"}
    match = re.fullmatch(r"sat\s+\(\(arg_0\s+\(- (\d+)\)\)\)", result.stdout.strip())
    assert match
    witness = -int(match[1])
    assert lo <= witness <= hi and witness < 0
    return {"search": "sat", "source_witness": {"amount": witness, "balance": witness}}


def publication(args, root, proxy, name, kind, payload, certificate, semantics, origin_ids):
    """Attempt the normal first commit with one precisely scoped cache situation."""
    variant = root / name
    env = environment(args, variant, proxy)
    state = variant / "state"
    wire, key = wire_and_key(kind, semantics)
    with patch.dict(os.environ, env), server(args.server, state) as client:
        authored = author(client, NAME, kind)
        ids = authored["identities"]
        if kind == "U64":
            assert ids == origin_ids
        else:
            assert ids["make"] != origin_ids["make"] and ids["nonnegative"] != origin_ids["nonnegative"]
        assert not (state / "run-provenance").exists() and not rows(variant)
        if payload is not None:
            cache = state / "proof-cache" / "certificates" / key
            cache.parent.mkdir(parents=True, exist_ok=True)
            cache.write_bytes(payload)
        request = scope(authored)
        if name == "empty":
            inspection = {"workspace_id": authored["workspace_id"]}
            before = client.call("inspect_workspace", inspection)
            limits = {action: client.call(action, request | {"evidence_policy": "strict"}, succeeds=False)
                      for action in ("verify_workspace", "commit_workspace")}
            assert all(row["code"] == "InvalidArguments" and "unknown field `evidence_policy`" in row["message"]
                       for row in limits.values())
            assert before == client.call("inspect_workspace", inspection)
        else:
            limits = None
        response = client.call("commit_workspace", request, succeeds=kind == "U64")
        if kind == "I64":
            assert response["code"] == "VerificationFailed" and not (state / "packages" / NAME / "1").exists()
            report = response["verification"]["report"]["report"]
            proof, = report["state_construction_checks"]
            assert proof["status"] == "REJECTED" and proof["solver_check"] is True, proof
            assert proof["certificate_query_digest"] == key and "checked_certificate" not in proof, proof
            assert "verification_run_reuse" not in proof
            observed = {"status": proof["status"], "source_state": proof["state"], "arguments": proof["arguments"],
                        "published": False, "commit_error": response["code"]}
            witness = observed["arguments"]["amount"]
            bounds = BOUNDS[kind]
            assert bounds[0] <= witness <= bounds[1] and observed["source_state"] == {"balance": witness} and witness < 0
        else:
            stored = [(run, obligation) for run, obligation in published_verification_runs(response["package_path"])
                      if obligation["kind"] == "structure_contract_check"]
            (verified, obligation), = stored
            assert obligation["callerImplHash"] == ids["make"] and verified["status"] == "VERIFIED"
            exact = name == "exact"
            assert (verified.get("certificate") == certificate) if exact else "certificate" not in verified
            stats = response["cache_stats"]
            counts = stats["verification_runs"]
            assert counts["local_rows"] == counts["package_rows"] == 0
            observed = {"status": verified["status"], "certificate_persisted": exact, "published": True,
                        "checker_cache_stats": stats["certificates"], "history_rows": 0}
    stop_suite_daemon(state)
    calls = rows(variant)
    assert len(calls) == (payload is not None)
    if calls:
        call, = calls
        assert call["wire"] == wire and call["payload_sha256"] == sha256(payload).hexdigest()
        if name == "exact":
            assert call["stdout"] == "valid" and call["exit"] == 0
        else:
            assert call["stdout"] != "valid"
    return {"query_digest": key, "wire": wire, "subject": ids, "checker_calls": calls,
            "commit": observed, "strict_argument_controls": limits, "independent_model": oracle(args.z3, wire, kind)}


def main():
    """Emit exact scoped checks using the published evidence route and normal commit."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "z3", "cvc5", "carcara"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    archived_path = "research/formal-verification/RT-33/VCG-STATE-CERTIFICATE-DEADLINE-01/evidence.json"
    archived = json.loads(git_blob(archived_path))
    previous = archived["independent_controls"]
    semantics = [previous["language_version"], previous["language_component_registry_digest"]]
    unsigned_wire, key = wire_and_key("U64", semantics)
    assert [unsigned_wire, key] == previous["exact_current_proof_query_and_digest"]
    tools = {name: file_digest(getattr(args, name)) for name in ("server", "z3", "cvc5", "carcara")}
    assert all(digest == archived["binary_sha256"][name] for name, digest in tools.items())
    try:
        with TemporaryDirectory(prefix="llmlang-smt12-cache-") as work:
            root = Path(work)
            proxy = root / "carcara"
            proxy.write_text("#!/bin/sh\nexec " + shlex.join((sys.executable, str(HERE / "checker-proxy.py"))) + ' "$@"\n')
            proxy.chmod(0o755)
            payload, certificate, origin, produced = mint(args, root, proxy, unsigned_wire, key)
            assert certificate == previous["certificate"]
            shortened = b"".join(payload.splitlines(keepends=True)[:-1])
            variants = {"exact": ("U64", payload), "empty": ("U64", None),
                        "truncated": ("U64", shortened), "signed_transplant": ("I64", payload)}
            outcomes = {name: publication(args, root, proxy, name, kind, candidate, certificate, semantics, origin)
                        for name, (kind, candidate) in variants.items()}
    finally:
        shutdown_suite_daemons()
    float_prior = "research/formal-verification/RT-33/FP8-CLASSIFICATION-CORRESPONDENCE-01/evidence.json"
    policy_prior = "research/formal-verification/RT-36/TOOLCHAIN-VERDICTS-01/evidence.json"
    fp = json.loads(git_blob(float_prior))["fixtures"]["fp8_e4m3fn_e5m2"]
    assumptions = json.loads(git_blob(policy_prior))["states"]["native_assumptions"]
    assert assumptions["status"] == "ASSUMPTIONS_RECORDED" and assumptions["count"] == 4
    assert fp["checks"]["body_conformance"]["status"] == "REJECTED"
    assert fp["source_counterexamples"]["7c"] == {"body": 1, "expected": 0}
    refs = [archived_path, "draft/src/server/proof_certificates.rs", "draft/src/server/state_solver.rs",
            "draft/src/server/verification_runs.rs", "draft/src/server/verification_report.rs",
            "draft/src/server/sequence_proof.rs", "draft/src/server/boolean_certificates.rs", "draft/src/server/main.rs",
            "draft/build/server/tests/verification_certificate_target.py", "draft/build/server/tests/mcp_e2e.py",
            float_prior, policy_prior, "plan-smt.md"]
    print(json.dumps({"id": "RT33-SMT12-EXTERNAL-CACHE-01", "source_pin": PIN, "python": platform.python_version(),
                      "profiles": semantics, "tools_sha256": tools,
                      "sources_sha256": {name: sha256(git_blob(name)).hexdigest() for name in refs},
                      "fixture_sha256": {name: file_digest(HERE / name) for name in
                                         ("criteria.json", "check.py", "checker-proxy.py")},
                      "separate_scope_evidence": {"assumed_native_boundary": assumptions,
                          "floating_model": fp["checks"]["body_conformance"]["counterexample"]},
                      "origin": {"subject": origin, "certificate": certificate, "checker": produced},
                      "truncated_payload_hex": shortened.hex(), "first_commit": outcomes}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
