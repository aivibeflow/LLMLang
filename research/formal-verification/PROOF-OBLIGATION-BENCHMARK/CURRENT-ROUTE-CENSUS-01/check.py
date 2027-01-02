"""Join exact POB cases to published ordinary evidence and the pending POB-040 archive."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
BASE = PLAN["published_baseline"]
FROZEN = "CASE-ROUTE-INDEX-01"
LIMITS = {
    "006": ("assumption_only", "Ordinary cleanup and foreign observer assumptions. No ordinary O1 trace proof."),
    "008": ("finite_projection", "Sequential scalar FIFO step and modeled histories. No overlapping linearization."),
    "023": ("subset_and_unsupported", "Scalar step and finite native trace. The linked proof is unsupported."),
    "025": ("subset_and_unsupported", "Verified scalar index projection. Typed slice and alternate scalar obligations are unsupported."),
    "026": ("finite_projection", "Two-bit addition over an I64 carrier with exact conditional admission."),
    "028": ("finite_projection", "Managed publication and frame for distinct roles. No native execution in this study."),
    "030": ("finite_projection", "Three-voter majority mask arithmetic and admitted disjointness. No distributed protocol."),
    "033": ("nonordinary_exact", "Local undo-journal process exits. No maintained verification request, proof or gate."),
    "036": ("finite_projection", "Seven binary64 words and exact ordinary F64 proof roles. No NaN payload claim."),
    "037": ("scalar_and_separate_storage", "Verified scalar commit-marker projection and separate SQLite process cuts. No proof of SQLite durability."),
    "038": ("finite_projection", "Inert numeric generation and value checks. No runtime ownership or lifetime authority."),
    "039": ("subset_and_model", "Verified source tables. Joint law and success mass are separately checked finite observations."),
    "040": ("scalar_and_assumed_native", "Ordinary scalar cost summary. Separate instrumented loop events with an assumed foreign observer."),
}


def git(checkout, *arguments):
    """Read exact repository storage at a named object."""
    return subprocess.check_output(["git", "-C", checkout, *arguments], timeout=30)


def blob(checkout, revision, path):
    """Read a file from the exact benchmark directory in Git."""
    return git(checkout, "show", f"{revision}:{BENCH}/{path}")


def digest(payload):
    """Identify original wire, report or case bytes."""
    return sha256(payload).hexdigest()


def candidate_blob(checkout, path):
    """Allow a later checkout to supply verified exact candidate bytes."""
    candidate = PLAN["candidate_pob040_revision"]
    present = subprocess.run(["git", "-C", checkout, "cat-file", "-e", f"{candidate}:{BENCH}/{path}"],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                             timeout=20).returncode == 0
    material = blob(checkout, candidate, path) if present else (checkout / BENCH / path).read_bytes()
    assert digest(material) == PLAN["candidate_byte_pins"][path]
    return material


def dispositions(routes, fields):
    """Extract only recorded route statuses, keeping gate outcomes explicit."""
    return {label: {key: row[field] for key, field in fields.items()}
            for label, row in sorted(routes.items())}


def current_observations(case, raw):
    """Reconstruct decisive scoped outcomes from each independent receipt schema."""
    if case == "006":
        status = raw["ordinary_verification"]["status"]
        assert status == "ASSUMPTIONS_RECORDED" and raw["build_status"] == "unchecked"
        assert len(raw["observations"]) == 16
        return {"verification": status, "cleanup_observations": len(raw["observations"])}
    if case == "008":
        observed = raw["common_observations"]
        profiles = observed["profiles"]
        values = {name: {key: row["proof"][key] for key in ("body", "refinement")}
                  for name, row in profiles.items()}
        assert values == {"reference": {"body": "verified", "refinement": "verified"},
                          "mutant": {"body": "error", "refinement": "verified"}}
        assert profiles["mutant"]["proof"]["body_counterexamples"][0]["status"] == "confirmed-source"
        return {"procedure_roles": values, "source_confirmed_test": True}
    if case == "023":
        values = dispositions(raw["ordinary"], {"report": "ordinary", "commit": "commit"})
        assert values["reference"] == {"report": "VERIFIED", "commit": "published"}
        assert values["linked_reference"] == values["linked_stutter"] == {
            "report": "UNSUPPORTED", "commit": "VerificationFailed"
        }
        assert values["stutter_strict_claim"]["report"] == "REJECTED"
        return values
    if case == "025":
        values = {name: {"report": row["report"]["status"], "commit": row["admission"]}
                  for name, row in raw["claims"].items()}
        assert values["scalar_reference"] == {"report": "VERIFIED", "commit": "published"}
        assert all(values[name] == {"report": "UNSUPPORTED", "commit": "VerificationFailed"}
                   for name in ("scalar_alternative", "scalar_shifted",
                                "slice_alternative", "slice_reference", "slice_shifted"))
        return values
    if case == "026":
        values = dispositions(raw["routes"], {"report": "verdict", "commit": "publication"})
        assert values["accepted"] == values["range_only"] == {"report": "VERIFIED", "commit": "accepted"}
        assert values["drop_operand"] == values["wider_public"] == {"report": "REJECTED", "commit": "VerificationFailed"}
        return values
    if case == "028":
        reference, mutation, overlap = (raw["variants"][name] for name in ("reference", "mutation", "overlap"))
        assert reference["verification"]["report"]["report"]["status"] == "VERIFIED"
        assert reference["published"]["snapshot_id"]
        assert mutation["verification"]["report"]["report"]["status"] == "REJECTED"
        assert mutation["commit_error"]["code"] == "VerificationFailed"
        assert overlap["authoring_error"]["code"] == "ValidationFailed"
        return {"reference": "published", "frame_mutation": "VerificationFailed",
                "overlap_authoring": "ValidationFailed"}
    if case == "030":
        values = {label: {"report": row["report"]["status"], "commit": row["published"]}
                  for label, row in raw["proof_routes"].items()}
        assert values["majority_full"] == values["pairwise_full"] == {"report": "VERIFIED", "commit": "published"}
        assert all(values[name] == {"report": "REJECTED", "commit": "VerificationFailed"}
                   for name in ("majority_wide", "threshold_full", "threshold_o1", "threshold_o2"))
        return values
    if case == "033":
        assert raw["observed_maintained_proof_routing_cases"] == 0
        assert raw["local"]["observation_count"] == 30
        return {"local_process_histories": raw["local"]["observation_count"], "ordinary_routes": 0}
    if case == "036":
        values = {label: {"report": row["ordinary"]["status"], "commit": row["admission"]}
                  for label, row in raw["rows"].items()}
        assert values["arithmetic_full"] == {"report": "REJECTED", "commit": "VerificationFailed"}
        assert all(values[label] == {"report": "VERIFIED", "commit": "published"}
                   for label in ("identity_full", "round_trip_full", "arithmetic_o1", "native"))
        assert sum(map(len, raw["rows"]["native"]["output"]["observations"].values())) == 21
        return {"statuses": values, "native_values": 21}
    if case == "037":
        row = raw["ordinary"]
        assert row["admitted"]["status"] == "VERIFIED"
        assert row["rejected"]["status"] == "REJECTED" and row["refused_publication"] == "VerificationFailed"
        assert len(raw["storage"]) == 18 and sum(map(len, row["native"]["abi_calls"].values())) == 54
        return {"ordinary_projection": "VERIFIED", "strong_mutation": "VerificationFailed",
                "sqlite_reopens": 18, "native_values": 54}
    if case == "038":
        values = dispositions(raw["ordinary"], {"report": "status", "commit": "admission"})
        assert values["admitted"] == {"report": "VERIFIED", "commit": "published"}
        assert values["refuse_phase"] == values["refuse_value"] == {"report": "REJECTED", "commit": "VerificationFailed"}
        assert sum(map(len, raw["ordinary"]["admitted"]["native"]["observations"].values())) == 144
        return {"statuses": values, "native_values": 144}
    if case == "039":
        values = dispositions(raw["ordinary"], {"report": "status", "commit": "commit"})
        assert values["truthful_tables"] == {"report": "VERIFIED", "commit": "published"}
        assert values["correlation_under_identity"] == values["first_only_under_or"] == {
            "report": "REJECTED", "commit": "VerificationFailed"
        }
        return {"pointwise_table_statuses": values, "ordinary_joint_law": False}
    if case == "040":
        phases = raw["ordinary"]
        values = dispositions(phases["scalar"], {"report": "status", "commit": "admission"})
        assert values["accepted"] == {"report": "VERIFIED", "commit": "published"}
        assert values["refused"] == {"report": "REJECTED", "commit": "VerificationFailed"}
        scanner = phases["native"]
        assert scanner["ordinary_verification"] == "ASSUMPTIONS_RECORDED"
        assert scanner["artifact_verification"] == "unchecked"
        assert sum(map(len, scanner["rows"].values())) == 72
        return {"scalar_projection_statuses": values, "scanner_assumptions": scanner["ordinary_verification"],
                "scanner_native_rows": 72}
    raise AssertionError(case)


def classify(checkout, row):
    """Join old audited evidence and independently checked late source receipts."""
    case = row["id"].removeprefix("POB-")
    data = blob(checkout, BASE, f"cases/{row['id']}.json")
    decoded = json.loads(data)
    assert digest(data) == row["case_sha256"]
    assert decoded["id"] == row["id"] and decoded["revision"] == row["revision"]
    original = row.pop("ordinary_route")
    row["labels"] = decoded["labels"]
    if original:
        for role in ("report", "receipt"):
            assert digest(blob(checkout, BASE, original[role])) == original[role + "_sha256"]
        row["coverage"] = "published_ordinary"
        row["ordinary_strength"] = "frozen_projection"
        row["evidence"] = original
    elif case in PLAN["late_evidence"]:
        report, receipt = PLAN["late_evidence"][case]
        candidate = case == "040"
        revision = PLAN["candidate_pob040_revision"] if candidate else BASE
        report_material = candidate_blob(checkout, report) if candidate else blob(checkout, BASE, report)
        receipt_material = candidate_blob(checkout, receipt) if candidate else blob(checkout, BASE, receipt)
        assert row["id"] in report_material.decode()
        strength, limit = LIMITS[case]
        row["coverage"] = ("ordinary_candidate" if candidate else
                           "exact_local_only" if case == "033" else "published_ordinary")
        row["ordinary_strength"] = strength
        row["evidence"] = {"revision": revision, "report": report, "report_sha256": digest(report_material),
                           "receipt": receipt, "receipt_sha256": digest(receipt_material),
                           "recorded_observations": current_observations(case, json.loads(receipt_material)),
                           "limit": limit}
    else:
        row["coverage"] = "finite_or_related_only"
        row["ordinary_strength"] = "absent"
    return row


def ranking(rows):
    """Count mutually exclusive missing families at the exact publication baseline."""
    missing = {row["id"].removeprefix("POB-") for row in rows if row["coverage"] != "published_ordinary"}
    with_candidate = missing - {"040"}
    families = PLAN["gap_families"]
    assigned = [case for family in families.values() for case in family]
    assert len(assigned) == len(set(assigned)) and set(assigned) == missing
    return {name: {"at_published_pin": len(set(cases) & missing),
                   "after_candidate": len(set(cases) & with_candidate),
                   "case_ids": ["POB-" + case for case in cases],
                   "eligible_for_execution_proposal": not name.startswith("security")}
            for name, cases in families.items()}


def main(checkout):
    """Replay the old independently audited index, then join the complete exact case roster."""
    path = FROZEN + "/check.py"
    frozen = blob(checkout, BASE, FROZEN + "/coverage.json")
    for entry in (path, FROZEN + "/preregister.json"):
        assert (checkout / BENCH / entry).read_bytes() == blob(checkout, BASE, entry)
    fresh = subprocess.check_output([sys.executable, "-B", str(checkout / BENCH / path)],
                                    cwd=checkout, timeout=30)
    assert fresh == frozen
    old = json.loads(frozen)
    rows = [classify(checkout, row) for row in old["index"]]
    assert [row["id"] for row in rows] == [f"POB-{index:03}" for index in range(1, 41)]
    statuses = Counter(row["coverage"] for row in rows)
    gaps = ranking(rows)
    priority = max((name for name, status in gaps.items() if status["eligible_for_execution_proposal"]),
                   key=lambda name: gaps[name]["after_candidate"])
    return {"published_revision": BASE, "candidate_revision": PLAN["candidate_pob040_revision"],
            "historical_route_index_sha256": digest(frozen),
            "historical_ordinary_count": old["ordinary_family_count"],
            "historical_finite_variants": old["seed_records"], "historical_finite_cells": old["finite_coverage_cells"],
            "coverage": statuses, "published_scope_strength": Counter(
                row["ordinary_strength"] for row in rows if row["coverage"] == "published_ordinary"),
            "gap_families": gaps, "priority": priority, "cases": rows}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    args = parser.parse_args()
    print(json.dumps(main(args.checkout.resolve()), indent=2, sort_keys=True))
