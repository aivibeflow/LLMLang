"""Check identities, gate observations and independent finite expectations."""
from copy import deepcopy
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import sys

from oracle import expected_cases

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BENCH = HERE.parent
PROFILES = expected_cases()


def check(raw):
    assert raw["cases"].keys() == PROFILES.keys()
    typed_bodies = json.loads((BENCH / "POB-025-TYPED-INDEX-WITNESSES-01/bodies.json").read_text())
    expected_process_ids = {f"cleanup-{n}-{fail}" for n, fail in product(range(4), range(2))}
    subject_hashes = set()
    contract_by_family = {"cleanup": set(), "direct": set()}
    outcomes = {}

    for label, case in raw["cases"].items():
        family = label.split("_", 1)[0]
        ids = case["inputs"]["identities"]
        subject = ids["main" if family == "cleanup" else label]
        assert subject not in subject_hashes, label
        subject_hashes.add(subject)
        contract_hash = ids["process" if family == "cleanup" else "lookup"]
        contract_by_family[family].add(contract_hash)
        reply = case["verify"]
        publication = case["commit"]
        commit_reply = publication["result"]["verification"]
        report = reply["report"]["report"]
        request = case["request"]
        for result in (reply, commit_reply):
            assert result["workspace_id"] == request["workspace_id"], label
            assert result["revision"] == request["expected_revision"] == 1, label
            assert result["report"] == reply["report"], label
            assert result["cache_stats"]["direct_z3_checks_started"] == 0, label
            assert len(set(result["run_ids"])) == (9 if family == "cleanup" else 2), label
        assert not reply["report"]["ok"] and report["checks"] == [], label
        assert publication["tool_error"] and publication["result"]["code"] == "VerificationFailed", label
        for stage in ("verify_backend_inputs", "verify_and_commit_backend_inputs"):
            assert case[stage] == {"boogie": [], "z3": []}, (label, stage)

        if family == "cleanup":
            pins = case["inputs"]["pins"]
            assert all(pin["implementation"] == ids[name] for name, pin in pins.items()
                       if name != "process_contract"), label
            assert pins["process_contract"] == contract_hash, label
            assert report["status"] == "PROCESS_CASES_PENDING", label
            assert report["formal_status"] == "ASSUMPTIONS_RECORDED", label
            assert report["process_status"] == "NOT_RUN" and not report.get("native_cleanup_checks"), label
            assert len(report["primitive_boundaries"]) == 1, label
            assert report["primitive_boundaries"][0]["implementation_hash"] == ids["event_c"], label
            rows = report["process_cases"]
            assert len(rows) == len(expected_process_ids), label
            assert {row["case"]["id"] for row in rows} == expected_process_ids, label
            assert all(row["implementation_hash"] == subject and row["contract_hash"] == contract_hash
                       and row["contract_role"] == "provided" for row in rows), label
        else:
            assert case["inputs"]["canonical_body"] == typed_bodies[label]["canonicalBody"], label
            rules = case["inputs"]["rules"]
            assert len(rules) == 3 and all(rule["contractHash"] == contract_hash for rule in rules), label
            assert {rule["predicate"]["expression"] for rule in rules} == {
                "slice::len(bytes) <= 3usize", "0 <= i and i < (slice::len(bytes) as I64)",
                "result == 256 * i + (bytes[i] as I64)",
            }, label
            assert report["status"] == "UNSUPPORTED", label
            rows = report["unsupported"]
            assert len(rows) == 2 and {row["kind"] for row in rows} == {
                "body_conformance", "public_refinement",
            }, label
            assert all(row["implementation_hash"] == subject and row["contract_hash"] == contract_hash
                       and row["reason"] == "the verifier has no model for this callable signature and body"
                       for row in rows), label
            refinement, = (row for row in rows if row["kind"] == "public_refinement")
            assert refinement["interface_hash"] == ids[label + "_api"], label

        expected = PROFILES[label]
        outcomes[label] = {
            "ordinary_status": report["status"],
            "oracle_counts": {
                obligation: {"pass": sum(comparisons), "total": len(comparisons)}
                for obligation in ("O1", "O2")
                if (comparisons := [row[obligation] for row in expected if obligation in row])
            },
        }

    assert all(len(contracts) == 1 for contracts in contract_by_family.values())
    return outcomes


def main():
    raw = json.loads(Path(sys.argv[1]).read_text())
    for path, expected in raw["fixture_sha256"].items():
        assert sha256((ROOT / path).read_bytes()).hexdigest() == expected, path
    outcomes = check(raw)
    def update_reports(case, mutate):
        for reply in (case["verify"], case["commit"]["result"]["verification"]):
            mutate(reply["report"]["report"])

    def insert_duplicate(report):
        report["process_cases"].append(deepcopy(report["process_cases"][0]))

    def stale(case):
        case["request"]["expected_revision"] = 0
        case["verify"]["revision"] = 0
        case["commit"]["result"]["verification"]["revision"] = 0

    mutations = {
        "omitted-profile": lambda cases: cases.pop("direct_alternative"),
        "duplicate-process-row": lambda cases: update_reports(cases["cleanup_reference"], insert_duplicate),
        "stale-revision": lambda cases: stale(cases["direct_shifted"]),
        "wrong-subject": lambda cases: update_reports(cases["direct_shifted"],
            lambda report: report["unsupported"][0].update(implementation_hash="wrong")),
        "changed-verdict": lambda cases: update_reports(cases["direct_shifted"],
            lambda report: report.update(status="VERIFIED")),
    }
    for name, mutate in mutations.items():
        evidence = deepcopy(raw)
        mutate(evidence["cases"])
        try:
            check(evidence)
        except AssertionError:
            continue
        raise AssertionError(f"Invalid evidence accepted: {name}")
    print(json.dumps({"cases": outcomes, "rejected_evidence_mutations": list(mutations)}, indent=2))


if __name__ == "__main__":
    main()
