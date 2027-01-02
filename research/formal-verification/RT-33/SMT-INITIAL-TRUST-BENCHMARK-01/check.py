"""Verify a scoped SMT trust map and a planned benchmark without running solvers."""

from argparse import ArgumentParser
from collections import Counter
from copy import deepcopy
from hashlib import file_digest, sha1, sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def digest(data):
    return sha256(data).hexdigest()


def resolve(docs, reference):
    value = docs[reference["artifact"]]
    for field in reference["pointer"].split("/")[1:]:
        value = value[field.replace("~1", "/").replace("~0", "~")]
    return value


def load_artifacts(manifest):
    docs = {}
    for name, entry in manifest["artifacts"].items():
        path = (HERE.parent / entry["path"]).resolve()
        require(path.is_relative_to(HERE.parent), f"unscoped source path: {name}")
        content = path.read_bytes()
        require(digest(content) == entry["sha256"], f"stale source or receipt: {name}")
        if path.suffix == ".json":
            docs[name] = json.loads(content)
    return docs


def public_sources(docs):
    cases = docs["submissions"]["cases"]
    names = {name for name in cases if "git_blob" in cases[name]}
    require(names == {"RC-02", "RC-04", "RF-03"}, "unexpected original public split")
    for name in sorted(names):
        case = cases[name]
        source = (HERE.parent / "SMT-LIB-SUBMISSIONS-SUDOKU-01" / f"{name}.smt2").read_bytes()
        blob = sha1(f"blob {len(source)}\0".encode() + source).hexdigest()
        require(digest(source) == case["sha256"] and blob == case["git_blob"]
                and b'https://creativecommons.org/licenses/by/4.0/' in source
                and case["declared_status"] == case["oracle_status"],
                f"public submission identity or license differs: {name}")
    return sorted(names)


def audit_trust(manifest, docs):
    routes = {}
    for route in manifest["trust_routes"]:
        name = route["id"]
        require(name not in routes and all(route[field] for field in
                ("independent_root", "declared_tcb", "observations", "open_bindings")),
                f"trust route lacks scope: {name}")
        for pin in route["pins"]:
            require(resolve(docs, pin) == pin["value"], f"trust pin differs: {name}")
        for observation in route["observations"]:
            require(resolve(docs, observation) is not None, f"missing route observation: {name}")
        routes[name] = route

    pdg = docs["dependency_graph"]
    require(pdg["externally_observed_verdicts"] == 24 and pdg["independent_kernel_closures"] == 12
            and pdg["foreign_verdict_boundary"]["native_decide_axioms"] == 2118
            and routes["CPC_Logos"]["result"] == "conditional_external_checker_runtime_evidence",
            "CPC scope or unresolved trust premise differs")
    require(routes["ordered_LRAT"]["allowed_axioms"] ==
            docs["external_kernel"]["strict_config"]["permitted_axioms"],
            "documented research axiom policy differs")
    roots = docs["external_kernel"]["root_exports"]
    require(roots["Qualification.checked"]["strict_nanoda"]["exit"] == 0
            and roots["Qualification.direct"]["strict_nanoda"]["exit"] == 0
            and roots["Qualification.reported"]["strict_nanoda"]["exit"] == 1,
            "external kernel qualification changed")
    return sorted(routes)


def roster(sample, docs):
    rows = resolve(docs, sample["source"])
    if sample["roster_mode"] == "physical_stream":
        require(len(rows["independent_oracle_rows"]) == 256 and not sample["exclude"],
                "unsupported change to the archived bit-vector stream")
        members = [["whole_stream", rows["stream_sha256"]]]
        for row in rows["independent_oracle_rows"]:
            left, right = row["pair"]
            members.append([f"{left}:{right}", row["scoped_commands_sha256"]])
        return members, 256, 1
    field = "sha256" if sample["roster_mode"] == "public_original" else "wire_sha256"
    require(set(sample["exclude"]) <= rows.keys(), "missing excluded case")
    members = [[name, row[field]] for name, row in sorted(rows.items()) if name not in sample["exclude"]]
    return members, len(members), len(members)


def audit_samples(manifest, docs):
    totals = {}
    for sample in manifest["benchmark_samples"]:
        name = sample["id"]
        recipe = manifest["artifacts"][sample["recipe"]]
        require(name not in totals and recipe["path"].endswith("/check.py") and
                0 < sample["deadline_seconds"] <= 30, f"sample recipe or limit invalid: {name}")
        members, logical, physical = roster(sample, docs)
        encoded = json.dumps(members, separators=(",", ":")).encode()
        require(digest(encoded) == sample["roster_sha256"]
                and sample["logical_queries"] == logical
                and sample["physical_units_per_engine"] == physical, f"sample membership differs: {name}")
        require(set(sample["solver_tools"]) == set(sample["engine_bytes"]) and sample["solver_tools"],
                f"sample has missing engine identities: {name}")
        for pin in sample["engine_bytes"].values():
            require(resolve(docs, pin) == pin["value"], f"engine bytes differ: {name}")
        totals[name] = {
            "split": sample["split"], "roster_sha256": sample["roster_sha256"],
            "logical_queries": logical, "physical_units_per_engine": physical,
            "planned_units_per_round_all_engines": physical * len(sample["solver_tools"]),
        }

    reference = docs["scalar_wire"]["tools"]["z3"]
    public = docs["submissions"]["tools"]["z3"]
    require(reference["version"] == public["version"] and reference["sha256"] != public["sha256"],
            "expected two exact Z3 binaries with the same version string")
    require(docs["cohort"]["cases"]["DIMACS"]["swapped"]["wire_sha256"] ==
            docs["lrat"]["positive_inputs"]["swapped"]["cnf_sha256"],
            "negative evidence-only subject differs")
    expected_count = sum(sum(counts.values()) for counts in docs["cohort"]["counts"].values())
    reference_count = sum(case["logical_queries"] for case in totals.values()
                          if case["split"] == "frozen_reference")
    require(expected_count == 297 and reference_count == expected_count - 1,
            "timed split improperly includes the swapped DIMACS control")
    require(totals["public_submissions"]["logical_queries"] == len(public_sources(docs)),
            "public sample must only cover unchanged originals")
    for qualification in manifest["qualification_only"]:
        require(resolve(docs, qualification["source"]), f"empty control source: {qualification['id']}")
    return totals


def audit_available_binaries(manifest, docs, tool_root):
    if tool_root is None:
        return {}
    result = {}
    for name, item in manifest["local_archive_paths"].items():
        path = (tool_root / item["relative"]).resolve()
        require(path.is_relative_to(tool_root), f"unscoped binary path: {name}")
        with path.open("rb") as executable:
            fingerprint = file_digest(executable, "sha256").hexdigest()
        require(fingerprint == resolve(docs, item), f"local archive binary differs: {name}")
        result[name] = fingerprint
    return result


def audit_negative_controls(manifest, docs):
    """Verify refusal when a roster, binary identity or trust classification changes."""
    variants = []
    stale_roster = deepcopy(manifest)
    stale_roster["benchmark_samples"][0]["roster_sha256"] = "0" * 64
    variants.append(("stale_roster", audit_samples, stale_roster, "sample membership differs"))
    same_version = deepcopy(manifest)
    scalar = next(sample for sample in same_version["benchmark_samples"]
                  if sample["id"] == "scalar_cold")
    scalar["engine_bytes"]["z3"]["value"] = docs["submissions"]["tools"]["z3"]["sha256"]
    variants.append(("same_version_other_binary", audit_samples, same_version, "engine bytes differ"))
    dropped_premise = deepcopy(manifest)
    cpc = next(route for route in dropped_premise["trust_routes"] if route["id"] == "CPC_Logos")
    cpc["result"] = "independent_kernel_closure"
    variants.append(("promoted_conditional_cpc", audit_trust, dropped_premise, "CPC scope"))
    results = {}
    for name, audit, malformed, message in variants:
        try:
            audit(malformed, docs)
        except ValueError as failure:
            require(message in str(failure), f"unexpected rejection for {name}")
            results[name] = str(failure)
        else:
            raise ValueError(f"malformed manifest accepted: {name}")
    return results


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--tools", type=Path, help="optionally rehash all ten archived executables")
    args = parser.parse_args()
    source = (HERE / "manifest.json").read_bytes()
    manifest = json.loads(source)
    require(manifest["study_id"] == "SMT-INITIAL-TRUST-BENCHMARK-01"
            and set(manifest["criteria"]) == {"TB-01", "TB-02", "TB-03", "TB-04"}
            and manifest["criteria"]["TB-04"]["status"] == "specified_not_measured",
            "study identity or criteria differ")
    docs = load_artifacts(manifest)
    routes = audit_trust(manifest, docs)
    samples = audit_samples(manifest, docs)
    protocol = manifest["protocol"]
    require(protocol["state"] == "specified_not_measured"
            and protocol["incremental_mode"]["status"] == "separate_qualification_slice"
            and resolve(docs, protocol["incremental_mode"]["source"]),
            "measurement specification claims unsupported observation")
    totals = Counter()
    for sample in samples.values():
        totals[sample["split"]] += sample["planned_units_per_round_all_engines"]
    binaries = audit_available_binaries(manifest, docs, args.tools.resolve() if args.tools else None)
    print(json.dumps({"manifest_sha256": digest(source), "artifacts_checked": len(manifest["artifacts"]),
                      "trust_routes_checked": routes, "samples": samples,
                      "planned_physical_units_per_round": dict(totals),
                      "negative_controls": audit_negative_controls(manifest, docs),
                      "measurement_state": protocol["state"], "local_binaries_checked": binaries},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
