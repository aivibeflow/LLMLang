"""Measure separate cvc5 solve and proof export, then check with Carcara."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

from benchmark import digest

PROTOCOL = Path(__file__).with_name("certificate-protocol.json")
OPTIONS = ["--lang=smt2", "--seed=37", "--tlimit-per=5000"]
PROOF = ["--proof-granularity=macro", "--produce-proofs", "--proof-format-mode=alethe",
         "--proof-alethe-res-pivots", "--dump-proofs"]


def normalize(wire):
    lines = wire.splitlines()
    assert lines[0] == "(reset)" and lines[-1] == '(echo "llmlang-response-end")'
    assert lines[1:3] == ["(set-option :produce-models true)", "(set-option :produce-unsat-cores true)"]
    assert lines[3].startswith("(set-option :timeout ") and lines[-2] == "(check-sat)"
    return "(set-logic QF_LIA)\n" + "\n".join(lines[4:-1]) + "\n"


def measure(work, timer, *cmd):
    metric = work / "timing.out"
    out = subprocess.run([timer, metric, *cmd], cwd=work, capture_output=True, text=True, timeout=20)
    elapsed, rss = map(int, metric.read_text().split())
    return {"elapsed_ns": elapsed, "peak_wait4_kib": rss, "exit": out.returncode,
            "stdout": out.stdout, "stderr": out.stderr}


def result_of(run):
    return run["exit"] == 0 and run["stdout"].strip() == "valid" and not run["stderr"]


def run(args):
    evidence = json.loads(args.timings.read_text())
    results = {}
    with tempfile.TemporaryDirectory(prefix="vcg-comp-cert-") as out:
        work = Path(out)
        timer = work / "measure"
        subprocess.run(["cc", "-O2", args.root / "research/formal-verification/RT-33/PROOF-CACHE-BENCHMARK-01/measure.c",
                        "-o", timer], check=True)
        for origin in ("parent", "embedded"):
            selected = {row["fixture"][1]: row for row in evidence["cases"]
                        if row["fixture"][0] == origin and row["fixture"][2] == "static"}
            query, alternate, certificate = [work / name for name in ("exact.smt2", "consistent.smt2", "exact.alethe")]
            query.write_text(normalize(selected["lt"]["wire"]["requests"][0]))
            alternate.write_text(normalize(selected["ge"]["wire"]["requests"][0]))
            solve = measure(work, timer, args.cvc5, *OPTIONS, query.name)
            output = measure(work, timer, args.cvc5, *OPTIONS, *PROOF, query.name)
            reply, _, proof = output["stdout"].partition("\n")
            certificate.write_text(proof)
            check, mismatch = [measure(work, timer, args.carcara, "check", certificate.name, problem.name)
                               for problem in (query, alternate)]
            results[origin] = {
                "native_root": selected["lt"]["identities"]["outer"], "inputs": query.read_text(),
                "consistent_control": alternate.read_text(), "proof_sha256": digest(certificate),
                "normalized_query_bytes": query.stat().st_size, "proof_bytes": certificate.stat().st_size,
                "normalized_query_sha256": digest(query), "solve": solve, "proof_export_with_solve": output,
                "check": check, "consistent_control_check": mismatch,
                "classification": ("checked" if solve["stdout"].strip() == reply == "unsat"
                                   and result_of(check) and not result_of(mismatch) else "unresolved"),
            }
    return {"protocol_sha256": digest(PROTOCOL), "cvc5_sha256": digest(args.cvc5),
            "carcara_sha256": digest(args.carcara), "results": results}


def audit(data, evidence):
    assert data["protocol_sha256"] == digest(PROTOCOL)
    assert list(data["results"]) == ["embedded", "parent"]
    for origin, row in data["results"].items():
        selected = {case["fixture"][1]: case for case in evidence["cases"]
                    if case["fixture"][0] == origin and case["fixture"][2] == "static"}
        query = normalize(selected["lt"]["wire"]["requests"][0])
        alternate = normalize(selected["ge"]["wire"]["requests"][0])
        reply, _, proof = row["proof_export_with_solve"]["stdout"].partition("\n")
        assert row["inputs"] == query and row["consistent_control"] == alternate
        assert row["native_root"] == selected["lt"]["identities"]["outer"]
        assert row["normalized_query_bytes"] == len(query.encode())
        assert row["normalized_query_sha256"] == hashlib.sha256(query.encode()).hexdigest()
        assert row["proof_bytes"] == len(proof.encode())
        assert row["proof_sha256"] == hashlib.sha256(proof.encode()).hexdigest()
        for key in ("solve", "proof_export_with_solve", "check", "consistent_control_check"):
            assert row[key]["elapsed_ns"] > 0 and row[key]["peak_wait4_kib"] > 0
        success = row["solve"]["stdout"].strip() == reply == "unsat" and result_of(row["check"])
        assert row["classification"] == ("checked" if success and not result_of(row["consistent_control_check"])
                                        else "unresolved")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("timings", type=Path)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--root", type=Path)
    parser.add_argument("--cvc5", type=Path)
    parser.add_argument("--carcara", type=Path)
    args = parser.parse_args()
    if args.root is not None:
        data = run(args)
        args.evidence.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")
    audit(json.loads(args.evidence.read_text()), json.loads(args.timings.read_text()))


if __name__ == "__main__":
    main()
