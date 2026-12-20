"""Reconstruct the typed state queries and independently audit publication and recheck scope."""

import argparse
from base64 import b64decode
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
FORMAT = "alethe/carcara-qf-lia-v1"
BOUNDS = {"U64": (0, 2**64 - 1), "I64": (-2**63, 2**63 - 1)}


def digest(data):
    return sha256(data).hexdigest()


def integer(value):
    return f"(- {-value})" if value < 0 else str(value)


def wire(kind, guarantee="(>= arg_0 0)"):
    low, high = map(integer, BOUNDS[kind])
    return ("(set-logic QF_LIA)\n(declare-const arg_0 Int)\n"
            f"(assert (>= arg_0 {low}))\n(assert (<= arg_0 {high}))\n"
            f"(assert (not {guarantee}))\n(check-sat)\n(exit)\n")


def key(query, semantics):
    return digest(json.dumps(["llmlang-certificate-query/v1", FORMAT, semantics, query],
                             separators=(",", ":")).encode())


def independent_z3(solver, query, signed_model=False):
    input_ = query
    if signed_model:
        input_ = "(set-option :produce-models true)\n" + query.replace("(exit)", "(get-value (arg_0))\n(exit)")
    response = subprocess.check_output([solver, "-in", "-smt2"], input=input_, text=True, timeout=10)
    if not signed_model:
        assert response.strip() == "unsat"
        return {"verdict": "unsat"}
    match = re.fullmatch(r"sat\s+\(\(arg_0\s+\(- (\d+)\)\)\)\s*", response)
    assert match and 0 < int(match[1]) <= 2**63
    return {"verdict": "sat", "negative_amount": -int(match[1])}


def detached_check(args, query, proof):
    with TemporaryDirectory(prefix="state-revision-independent-") as directory:
        root = Path(directory)
        ir = root / "query.smt2"
        ir.write_text(query)
        if proof is None:
            issued = subprocess.check_output([args.cvc5, "--produce-proofs", "--proof-format-mode=alethe",
                                              "--proof-alethe-res-pivots", "--dump-proofs", ir], timeout=10)
            response, proof = issued.split(b"\n", 1)
            assert response == b"unsat"
        pa = root / "proof.alethe"
        pa.write_bytes(proof)
        checked = subprocess.run([args.carcara, "check", pa, ir], text=True, capture_output=True,
                                 check=False, timeout=10)
        return {"certificate_sha256": digest(proof), "verdict": checked.stdout.strip(), "exit": checked.returncode}


def assert_direct(query, stage):
    assertion = query.split("\n", 1)[1].split("(check-sat)", 1)[0].strip()
    bodies = ["\n".join(line for line in request.split("(check-sat)", 1)[0].splitlines()
                        if not line.startswith("(set-option ")).strip() for request in stage["solver"]]
    assert bodies.count(assertion) == 1, (stage["selected"], bodies)


def checked_row(stage, query, payload, token):
    row = stage["selected"]
    assert row["certificate_query_digest"] == token and row["status"] == "VERIFIED"
    cert = row["checked_certificate"]
    assert cert["format"] == FORMAT and b64decode(cert["payload"], validate=True) == payload
    assert stage["checker"] == [{"wire": query, "certificate_sha256": digest(payload),
                                  "verdict": "valid", "exit": 0}]


def count(stage):
    stats = stage["cache"]
    return {"direct_checks": stats["direct_z3_checks_started"], "actual_checker_calls": len(stage["checker"]),
            "certificate_history_rechecks": stats["verification_runs"]["certificates_rechecked"],
            "package_status": stage["status"], "selected_status": stage["selected"]["status"],
            "query": stage["selected"]["certificate_query_digest"]}


def evaluate(args, measured):
    obs = measured["observed"]
    assert obs["revisions"] == [1, 2, 3, 4]
    assert obs["isolated_peer_completed_during_hold"] and obs["edit_completed_after_release"]
    assert obs["stale_A"] == {"commit_workspace": "StaleRevision", "verify_workspace": "StaleRevision"}
    semantics = [obs["publication"]["manifest"][field] for field in
                 ("language_version", "language_component_registry_digest")]
    a_wire, b_wire = wire("U64"), wire("I64")
    a_key, b_key = key(a_wire, semantics), key(b_wire, semantics)
    payload = b64decode(obs["A"]["selected"]["checked_certificate"]["payload"], validate=True)
    assert b_key != a_key
    source = {}
    for label, kind in (("A", "U64"), ("B", "I64")):
        record = obs["source_records"][label]
        function = record["function"]
        signature = record["signature"]["function_signature_content"]
        params, result = signature.split(" -> ", 1)
        layout = json.loads(result)["struct_impl_hash"]
        assert params == f"(amount: {kind})"
        assert function["canonical_body"] == f"{{ Record_{layout} {{ balance : amount }} }}"
        source[label] = (function["impl_hash"], layout)

    a_stages = ("A", "A_fresh_peer", "A_warm", "A_restored", "A_commit_with_retained_B", "A_after_exact_removal")
    for label in a_stages:
        stage = obs[label]
        assert (stage["selected"]["implementation_hash"], stage["selected"]["struct_impl_hash"]) == source["A"]
        checked_row(stage, a_wire, payload, a_key)
    for label in ("A", "A_fresh_peer"):
        assert obs[label]["selected"]["certificate_evidence"]["source"] == "generated"
        assert_direct(a_wire, obs[label])
    assert obs["A"]["runs"] == obs["A_fresh_peer"]["runs"]
    assert obs["A_warm"]["unaddressable_run_ids_after_edit"] == 1
    warm = obs["A_warm"]["selected"]
    assert warm["verification_run_reuse"]["source"] == "local" and not warm["solver_check"]
    assert not obs["A_warm"]["solver"]

    for label in ("B", "B_fresh", "B_fresh_roster", "B_commit"):
        stage = obs[label]
        row = stage["selected"]
        assert (row["implementation_hash"], row["struct_impl_hash"]) == source["B"]
        amount = row["arguments"]["amount"]
        assert BOUNDS["I64"][0] <= amount < 0 and row["state"] == {"balance": amount}
        assert row["certificate_query_digest"] == b_key and row["status"] == "REJECTED" and row["solver_check"]
        assert "checked_certificate" not in row and "verification_run_reuse" not in row
        assert_direct(b_wire, stage)
    assert obs["B"]["selected"] == obs["B_fresh"]["selected"] == obs["B_fresh_roster"]["selected"]
    assert obs["B"]["runs"] != obs["B_fresh"]["runs"]
    assert obs["B"]["runs"] == obs["B_fresh_roster"]["runs"]
    for label in ("B", "B_fresh", "B_fresh_roster"):
        selected_run, = obs[label]["runs"]
        role = selected_run["obligation"]
        assert role["caller_impl_hash"] == source["B"][0] and role["struct_impl_hash"] == source["B"][1]
        assert role["kind"] == "structure_contract_check" and selected_run["status"] == "REJECTED"
    assert obs["B_commit"]["error"] == "VerificationFailed"
    assert not obs["B_fresh"]["checker"]
    assert obs["B"]["checker"] == obs["A_warm"]["checker"] == obs["B_fresh_roster"]["checker"]
    assert obs["B"]["other_construction_rows"][0]["certificate_query_digest"] == a_key

    for label in ("A_restored", "A_commit_with_retained_B"):
        stage = obs[label]
        assert stage["status"] == "REJECTED"
        assert stage["other_construction_rows"] == [{"implementation_hash": source["B"][0],
            "struct_impl_hash": source["B"][1], "status": "REJECTED", "has_certificate": False,
            "certificate_query_digest": b_key}]
    assert obs["A_commit_with_retained_B"]["error"] == "VerificationFailed"
    clean = obs["A_after_exact_removal"]
    assert clean["status"] == "VERIFIED" and not clean["other_construction_rows"] and not clean["solver"]
    assert any(h["certificate"] == clean["selected"]["checked_certificate"] for h in obs["publication"]["history"])
    approved = detached_check(args, a_wire, payload)
    misapplied = detached_check(args, b_wire, payload)
    assert approved["verdict"] == "valid" and approved["exit"] == 0 and misapplied["verdict"] != "valid"
    all_stages = (*a_stages, "B", "B_fresh", "B_fresh_roster", "B_commit")
    return {"publication_at_revision": obs["revisions"][-1], "cost_counts": {label: count(obs[label]) for label in all_stages},
            "stale_after_rebind": obs["stale_A"], "source": obs["source_records"],
            "roles": {name: obs[name]["runs"] for name in ("A", "A_restored", "A_after_exact_removal",
                                                             "B", "B_fresh", "B_fresh_roster")},
            "exact_checker_replay": {"A": approved, "foreign_query_B": misapplied},
            "solver_model": {"A": independent_z3(args.z3, a_wire), "B": independent_z3(args.z3, b_wire, signed_model=True)}}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("raw", "z3", "cvc5", "carcara"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    tools = runpy.run_path(str(HERE / "check.py"))["PINS"]
    assert all(digest(getattr(args, name).read_bytes()) == tools[name] for name in ("z3", "cvc5", "carcara"))
    summary = [evaluate(args, json.loads((args.raw / f"{seed}.json").read_bytes())) for seed in (37, 91)]
    assert summary[0] == summary[1]
    diagnostic = json.loads((args.raw / "literal.json").read_bytes())["observed"]
    checked, = diagnostic["checker"]
    assert checked["wire"] == wire("I64", "(>= 0 0)")
    assert checked["verdict"] == "holey" and checked["exit"] == 0
    assert diagnostic["selected"]["status"] == "VERIFIED" and "checked_certificate" not in diagnostic["selected"]
    signed_min = wire("I64", f"(>= arg_0 {integer(BOUNDS['I64'][0])})")
    detached = detached_check(args, signed_min, None)
    assert detached["verdict"] == "holey" and independent_z3(args.z3, signed_min) == {"verdict": "unsat"}
    print(json.dumps(summary[0] | {"signed_positive_diagnostics": {
        "literal_direct_solver_status": diagnostic["selected"]["status"], "literal_checker": checked,
        "signed_min_wire": signed_min, "signed_min_checker": detached}}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
