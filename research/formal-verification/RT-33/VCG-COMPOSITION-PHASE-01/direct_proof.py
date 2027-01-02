"""Assemble and check the contradiction without relying on cvc5 proof generation."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

from benchmark import digest, timed
from certificates import measure, result_of

PROTOCOL = Path(__file__).with_name("direct-proof-protocol.json")


def assemble(query):
    assert "(assert (! (< field_0 0) :named rule_0))" in query.splitlines()
    assert "(assert (! (>= field_0 0) :named rule_1))" in query.splitlines()
    return (
        "(assume left (< field_0 0))\n"
        "(assume right (>= field_0 0))\n"
        "(step contradiction (cl (not (< field_0 0)) (not (>= field_0 0))) :rule la_generic :args (1 1))\n"
        "(step remainder (cl (not (>= field_0 0))) :rule resolution :premises (contradiction left))\n"
        "(step result (cl) :rule resolution :premises (remainder right))\n"
    )


def run(args, baseline):
    cases = {}
    with tempfile.TemporaryDirectory(prefix="vcg-compose-direct-") as out:
        work = Path(out)
        timer = work / "measure"
        subprocess.run(["cc", "-O2", args.root / "research/formal-verification/RT-33/PROOF-CACHE-BENCHMARK-01/measure.c",
                        "-o", timer], check=True)
        for origin, source in baseline["results"].items():
            query, alternate, proof, mutated = [work / name for name in ("exact.smt2", "consistent.smt2",
                                                                       "exact.alethe", "mutated.alethe")]
            query.write_text(source["inputs"])
            alternate.write_text(source["consistent_control"])
            text, ns = timed(assemble, source["inputs"])
            proof.write_text(text)
            mutated.write_text(text.replace("(assume left (< field_0 0))", "(assume left (< field_0 1))"))
            checks = {name: measure(work, timer, args.carcara, "check", artifact.name, input_.name)
                      for name, artifact, input_ in [("exact", proof, query),
                                                    ("changed_query", proof, alternate),
                                                    ("changed_proof", mutated, query)]}
            cases[origin] = {"query_sha256": digest(query), "proof": text, "proof_sha256": digest(proof),
                             "proof_bytes": proof.stat().st_size, "assembly_ns": ns, "checks": checks}
    return {"protocol_sha256": digest(PROTOCOL), "carcara_sha256": digest(args.carcara), "results": cases}


def audit(data, baseline):
    assert data["protocol_sha256"] == digest(PROTOCOL)
    assert set(data["results"]) == set(baseline["results"]) == {"embedded", "parent"}
    for origin, row in data["results"].items():
        source = baseline["results"][origin]
        assert row["query_sha256"] == source["normalized_query_sha256"]
        assert row["proof"] == assemble(source["inputs"])
        assert len(row["proof"].encode()) == row["proof_bytes"]
        assert row["assembly_ns"] > 0
        for check in row["checks"].values():
            assert check["elapsed_ns"] > 0 and check["peak_wait4_kib"] > 0
        exact = result_of(row["checks"]["exact"])
        controls = [row["checks"][key] for key in ("changed_proof", "changed_query")]
        assert all(check["exit"] != 0 and check["stdout"].strip() == "invalid" for check in controls)
        print(f"{origin} {'valid' if exact else 'unresolved'}, two controls rejected")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("baseline", type=Path)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--root", type=Path)
    parser.add_argument("--carcara", type=Path)
    args = parser.parse_args()
    baseline = json.loads(args.baseline.read_text())
    if args.root is not None:
        args.evidence.write_text(json.dumps(run(args, baseline), indent=2, sort_keys=True) + "\n")
    audit(json.loads(args.evidence.read_text()), baseline)


if __name__ == "__main__":
    main()
