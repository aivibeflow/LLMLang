"""Observe the local-run Alethe writer cutoff separately from proof checking."""

import argparse
from base64 import b64decode
from hashlib import file_digest, sha256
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
PLAN = json.loads((HERE / "protocol.json").read_bytes())
PRIOR = "research/formal-verification/RT-33/SMT-EXTERNAL-CERTIFICATE-CACHE-01"
PROXY = f"{PRIOR}/checker-proxy.py"
TESTS = "draft/build/server/tests"
ORIGIN_SERVER = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
FORMAT = "alethe/carcara-qf-lia-v1"
NAME = "alethe_writer_size"


def file_sha(path):
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def key(semantics, query):
    subject = ["llmlang-certificate-query/v1", FORMAT, semantics, query]
    return sha256(json.dumps(subject, separators=(",", ":")).encode()).hexdigest()


def wire(kind):
    lower, upper = {"U64": ("0", 2**64 - 1), "I64": (f"(- {2**63})", 2**63 - 1)}[kind]
    return ("(set-logic QF_LIA)\n(declare-const arg_0 Int)\n"
            f"(assert (>= arg_0 {lower}))\n(assert (<= arg_0 {upper}))\n"
            "(assert (not (>= arg_0 0)))\n(check-sat)\n(exit)\n")


def padded_proof(proof, size):
    """Append a harmless Alethe comment and preserve every existing proof byte."""
    assert proof.endswith(b"\n")
    comment = b";" + b"x" * (size - len(proof) - 2) + b"\n"
    candidate = proof + comment
    assert len(candidate) == size and candidate.removesuffix(comment) == proof
    return candidate


def log_rows(path):
    return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []


def expected_call(query, proof, disposition):
    return {"wire": query, "payload_sha256": sha256(proof).hexdigest(),
            "stdout": disposition, "exit": int(disposition != "valid")}


def independent_tool_query(z3, carcara, work, proof, kind):
    """Check exact proof/query independently and derive the source range witness."""
    work.mkdir()
    query = wire(kind)
    (work / "query.smt2").write_text(query)
    (work / "proof.alethe").write_bytes(proof)
    result = subprocess.run([carcara, "check", "proof.alethe", "query.smt2"], cwd=work,
                            capture_output=True, text=True, timeout=8)
    expected = expected_call(query, proof, "valid" if kind == "U64" else "invalid")
    assert result.returncode == expected["exit"] and result.stdout.strip() == expected["stdout"]
    if kind == "U64":
        assert not result.stderr
        model_wire = query
    else:
        model_wire = "(set-option :produce-models true)\n" + query.replace("(exit)", "(get-value (arg_0))\n(exit)")
    decision = subprocess.check_output([z3, "-in", "-smt2"], input=model_wire, text=True, timeout=8).strip()
    if kind == "U64":
        assert decision == "unsat"
        source_fact = {"unsigned_lower_bound": 0, "violating_upper_bound_exclusive": 0}
    else:
        model = re.fullmatch(r"sat\s+\(\(arg_0\s+\(- ([0-9]+)\)\)\)", decision)
        assert model, decision
        signed = -int(model[1])
        assert -2**63 <= signed <= 2**63 - 1 and signed < 0
        source_fact = {"argument_amount": signed, "constructed_balance": signed}
    return {"checker": expected, "checker_stderr": result.stderr, "solver": decision, "source_fact": source_fact}


def environment(args, proxy, work, stage):
    return {"Z3": str(args.z3), "LC_ALL": "C",
            "LLMLANG_CERTIFICATE_CVC5": str(work / "unconfigured-producer"),
            "LLMLANG_CERTIFICATE_CARCARA": str(proxy),
            "LLMLANG_SMT12_REAL_CHECKER": str(args.carcara),
            "LLMLANG_SMT12_CHECK_LOG": str(work / (stage + ".jsonl"))}


def source_tuple(client, request, ids):
    selector = {"workspace_id": request["workspace_id"]}
    table = client.call("inspect_spg", selector)["tables"]["functions"]
    row = table[ids["make"]]
    expected = f"{{ Record_{ids['account']} {{ balance : amount }} }}"
    assert row["canonicalBody"] == expected and row["providedContractHash"] == ids["plain"], (row, expected, ids)
    return {"body": row["canonicalBody"], "implementation": ids["make"],
            "ordinary_contract": ids["plain"], "state_contract": ids["nonnegative"],
            "record": ids["account"]}


def publication(args, proxy, work, semantics, proof, kind):
    """Place valid bytes in the ordinary local artifact cache before the first commit."""
    from mcp_e2e import published_verification_runs, scope, server
    from verification_certificate_target import author

    state = work / "author"
    query = wire(kind)
    digest = key(semantics, query)
    persisted = len(proof) < 10000
    unsigned = kind == "U64"
    with patch.dict(os.environ, environment(args, proxy, work, "first-check")),             server(args.server, state, state_store="json") as client:
        authored = author(client, NAME, kind)
        ids = authored["identities"]
        request = scope(authored)
        actual_source = source_tuple(client, request, ids)
        program = json.loads((state / "state.json").read_bytes())["workspaces"][request["workspace_id"]]["program"]
        manifest = program["manifest"]
        assert [manifest[field] for field in ("language_version", "language_component_registry_digest")] == semantics
        candidate = state / "proof-cache" / "certificates" / digest
        candidate.parent.mkdir(parents=True)
        candidate.write_bytes(proof)
        response = client.call("commit_workspace", request, succeeds=unsigned)
        assert candidate.read_bytes() == proof

        if unsigned:
            matches = [(run, ob) for run, ob in published_verification_runs(response["package_path"])
                       if ob["kind"] == "structure_contract_check"]
            (run, obligation), = matches
            assert run["status"] == "VERIFIED" and obligation["callerImplHash"] == ids["make"]
            assert ("certificate" in run) == persisted
            if persisted:
                assert run["certificate"]["format"] == FORMAT
                assert b64decode(run["certificate"]["payload"], validate=True) == proof
            stats = response["cache_stats"]
            assert stats["certificates"] == {"generated": 0, "replayed": 1}
            package = response["package_path"]
            outcome = {"status": run["status"], "package_published": True, "stored_certificate": persisted,
                       "obligation": obligation, "certificate_stats": stats["certificates"]}
        else:
            assert response["code"] == "VerificationFailed"
            assert not (state / "packages" / NAME / "1").exists()
            report = response["verification"]["report"]["report"]
            rejected, = report["state_construction_checks"]
            assert rejected["status"] == "REJECTED" and rejected["solver_check"]
            assert rejected["certificate_query_digest"] == digest and "certificate_evidence" not in rejected
            amount = rejected["arguments"]["amount"]
            assert -2**63 <= amount < 0 and rejected["state"] == {"balance": amount}
            package = None
            outcome = {"status": rejected["status"], "package_published": False, "error": response["code"],
                       "source_countermodel": {"amount": amount, "balance": rejected["state"]["balance"]}}
    checker_calls = log_rows(work / "first-check.jsonl")
    assert checker_calls == [expected_call(query, proof, "valid" if unsigned else "invalid")]
    return package, {"source": actual_source, "query_key": digest, "checker_calls": checker_calls,
                     "unchanged_local_proof": True, "commit": outcome}


def cold_verify(args, proxy, work, package, semantics, proof):
    """Distinguish checked package replay from a fresh trusted verdict in an empty catalog."""
    from mcp_e2e import published_verification_runs, scope, server
    from verification_certificate_target import check

    persisted = len(proof) < 10000
    state = work / "cold"
    with patch.dict(os.environ, environment(args, proxy, work, "cold-check")), server(args.server, state) as client:
        imported = client.call("import_package", {"path": package})
        assert not (state / "proof-cache").exists()
        workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        ok, result = check(client, workspace)
        assert ok and result["status"] == "VERIFIED" and result["solver_check"] != persisted
        assert result["certificate_query_digest"] == key(semantics, wire("U64"))
        if persisted:
            hit = result["verification_run_reuse"]
            matches = [run for run, ob in published_verification_runs(package)
                       if ob["obligationHash"] == hit["obligation_hash"] and run["runId"] == hit["run_id"]]
            run, = matches
            assert b64decode(run["certificate"]["payload"]) == proof
            assert hit["source"] == "package" and hit["certificate_rechecked"] and hit["solver_check_avoided"]
        else:
            assert all(field not in result for field in
                       ("verification_run_reuse", "certificate_evidence", "checked_certificate"))
    calls = log_rows(work / "cold-check.jsonl")
    assert calls == ([expected_call(wire("U64"), proof, "valid")] if persisted else [])
    return {"status": result["status"], "fresh_solver": result["solver_check"], "checked_package_layer": persisted,
            "checker_calls": calls}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "z3", "carcara"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    checkout = args.checkout
    archived = json.loads((checkout / PLAN["archived_proof"]).read_bytes())
    names = (PLAN["archived_proof"], PROXY, f"{TESTS}/mcp_e2e.py", f"{TESTS}/verification_certificate_target.py",
             "draft/src/library/verification_certificate.rs", "draft/src/server/proof_certificates.rs",
             "draft/src/server/state_solver.rs")
    pinned = {}
    for name in names:
        material = subprocess.check_output(["git", "-C", checkout, "show", f'{PLAN["baseline"]}:{name}'])
        assert material == (checkout / name).read_bytes()
        pinned[name] = sha256(material).hexdigest()
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", ORIGIN_SERVER,
                                        PLAN["baseline"], "--", "draft/src/server", "draft/src/library",
                                        "draft/build/server/Cargo.lock"])
    tools = {name: file_sha(getattr(args, name)) for name in ("server", "z3", "carcara")}
    assert {name: archived["tools_sha256"][name] for name in tools} == tools
    semantics = archived["profiles"]
    original = b64decode(archived["origin"]["certificate"]["payload"], validate=True)
    assert archived["origin"]["checker"] == expected_call(wire("U64"), original, "valid")
    sys.path.insert(0, str(checkout / TESTS))
    from mcp_e2e import shutdown_suite_daemons

    measured = {}
    with TemporaryDirectory(prefix="llmlang-alethe-writer-") as directory:
        scratch = Path(directory)
        proxy = scratch / "carcara"
        proxy.write_text("#!/bin/sh\nexec " + shlex.join((sys.executable, str(checkout / PROXY))) + ' "$@"\n')
        proxy.chmod(0o700)
        try:
            for label, kind, raw in [
                *((str(size), "U64", padded_proof(original, size)) for size in PLAN["sizes"]),
                ("signed_scope", "I64", padded_proof(original, 10000)),
            ]:
                work = scratch / label
                work.mkdir()
                independently = independent_tool_query(args.z3, args.carcara, work / "independent", raw, kind)
                package, local = publication(args, proxy, work, semantics, raw, kind)
                cold = cold_verify(args, proxy, work, package, semantics, raw) if package else None
                measured[label] = {"payload_bytes": len(raw), "payload_sha256": sha256(raw).hexdigest(),
                                   "independent": independently, "ordinary": local, "cold": cold}
        finally:
            shutdown_suite_daemons()
    originals = [measured[str(size)]["ordinary"] for size in PLAN["sizes"]]
    assert all(item["source"] == originals[0]["source"] and item["query_key"] == originals[0]["query_key"]
               for item in originals)
    assert measured["signed_scope"]["ordinary"]["query_key"] != originals[0]["query_key"]
    print(json.dumps({"baseline": PLAN["baseline"], "pinned_sources": pinned, "tools": tools,
                      "original_proof_bytes": len(original), "original_proof_sha256": sha256(original).hexdigest(),
                      "runner_sha256": file_sha(Path(__file__)), "protocol_sha256": file_sha(HERE / "protocol.json"),
                      "python": platform.python_version(), "specimens": measured}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
