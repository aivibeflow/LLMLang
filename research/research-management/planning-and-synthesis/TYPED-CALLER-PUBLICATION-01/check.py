#!/usr/bin/env python3
"""Audit bounded typed-caller compatibility and exact cross-study evidence joins."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
import platform
import re
import subprocess

PIN = "f25984aa44fd6294f31c4b1700fb23e963d99f24"
SYNTHESIS = "research/research-management/planning-and-synthesis"
MANAGEMENT = "research/research-management"
RT05 = "research/semantic-representation/RT-05"
RT19 = "research/toolchain-and-collaboration/RT-19"
RT24 = "research/toolchain-and-collaboration/RT-24"
RT33 = "research/formal-verification/RT-33"
PROFILES = ("C1-pure", "C2-mutable", "C3-actor", "C4-handler")
SCHEMES = ("stable_entity", "explicit_lineage", "scoped_slot")
FIELDS = ("signature", "body", "effect_order", "ownership", "public_contract", "required_contract", "repr")
EDGES = (7, 12, 46, 68, 87, 91, 93)


def require(condition, detail):
    if not condition:
        raise SystemExit(f"Typed caller compatibility evidence mismatch: {detail}")


def git(*args):
    return subprocess.check_output(["git", *args])


def digest(data):
    return sha256(data).hexdigest()


def typed_routes(read, load):
    """Reconstruct the exact cross product and retain only scoped compatibility."""
    old = load(f"{RT24}/TYPED-CALLER-MERGE-01/evidence.json")
    require(digest(read(f"{RT24}/COMMON-IDENTITY-HISTORIES-01/run.py", old["baseline"])) ==
            old["archived_run_sha256"], "exact archived typed sensitivity experiment")
    require(old["finite_mutations"] == {"DISPROVEN": 12, "UNKNOWN": 16}, "28 source profile inputs")
    rows = {}
    for row in old["records"]:
        mutation = row["mutation"]
        key = mutation["profile"], mutation["changed"], row["scheme"]
        require(key not in rows, (key, "unique exact source row"))
        rows[key] = row
    require(set(rows) == set(product(PROFILES, FIELDS, SCHEMES)), "complete 4×7×3 product")

    # Independent finite premises. The unchanged ordered resource observation is exact.
    allowed = ("read", "close", "release")
    type_witness = -1
    require(-(1 << 63) <= type_witness < (1 << 63) and not 0 <= type_witness < (1 << 64),
            "signed caller input excluded by unsigned body")
    swapped = (allowed[1], allowed[0], allowed[2])
    transferred = (*allowed[:2], "transfer")
    require(swapped != allowed and transferred != allowed, "independent ordered observation witnesses")
    witnesses = {
        "signature": ("-1", None), "effect_order": ("resource", list(swapped)),
        "ownership": ("resource", list(transferred)),
    }
    covered = []
    verdicts = Counter()
    edges = Counter()
    refused = 0
    for (profile, field, scheme), row in sorted(rows.items()):
        caller, finite, merge = (row[k] for k in ("caller", "finite", "merge"))
        decisions = caller["decisions"]
        require(set(decisions) == {"retain_old", "unauthenticated_proven_label", "old_removed",
                                  "pending_migration", "stale_required_contract", "ambiguous_successor",
                                  "recreated_lifetime", "preserve_to_different_hash"}, (profile, field, scheme))
        require({name for name, val in decisions.items() if val["structural_valid"]} ==
                {"retain_old", "unauthenticated_proven_label"} and not caller["authorized_new_pin"],
                "exact shape passes independently of evidence/authority")
        require(merge["retain_old"]["classification"] == "structural-candidate" and
                merge["drop_old"]["classification"] == "dependency" and
                merge["divergent_caller"]["classification"] == "retarget", "scope of old-pin preservation")
        expected_lineage = {"continuation": [0], "split": [0, 1] if scheme == "explicit_lineage" else [],
                            "recreated_slot": [0] if scheme == "scoped_slot" else []}
        require({name: item["candidate_indexes"] for name, item in row["lineage"].items()} == expected_lineage and
                row["lineage"]["split"]["transition"] == "unresolved-successor" and
                row["lineage"]["recreated_slot"]["transition"] == "lifetime-authority-required",
                (scheme, "candidate generation is not selection authority"))
        refused += sum(not item["structural_valid"] for item in decisions.values())
        if field in witnesses:
            val, trace = witnesses[field]
            require(finite["status"] == "DISPROVEN" and
                    [(w["input_value"], w["implementation_trace"]) for w in finite["counterexamples"]] == [(val, trace)],
                    (profile, field, scheme, "independent finite witness"))
            rebind = "conflicts-with-finite-required-contract"
        else:
            require(finite["status"] == "UNKNOWN" and not finite["counterexamples"], (field, "opaque antecedent"))
            rebind = "unresolved-semantics-and-admission"
        callee = merge["divergent_callee"]
        classification = "retarget" if field == "required_contract" else "update-update"
        require(callee["classification"] == classification, "exact nested call conflict class")
        if classification == "retarget":
            require(not callee["matches_preregistered_classification"] and
                    callee["conflicts"][0]["details"] == ["nested/direct"], "nested required Contract has separate identity")
        edges[classification] += 1
        verdicts[rebind] += 1
        covered.append({"profile": profile, "mutation": field, "continuity": scheme,
                        "keep": "structurally-compatible-if-original-pin-and-contract-remain",
                        "keep_composed_admission": "unresolved-without-matching-installed-evidence",
                        "rebind": rebind, "old_callee": caller["old_callee"],
                        "candidate_callee": caller["candidate_callee"],
                        "required_contract": caller["required_contract"],
                        "finite_model_id": finite["implementation_model_hash"]})
    require(len(covered) == 84 and refused == 504 and edges == {"retarget": 12, "update-update": 72} and
            verdicts == {"conflicts-with-finite-required-contract": 36, "unresolved-semantics-and-admission": 48},
            "matrix denominators and reductions")
    return covered, {"profiles": PROFILES, "schemes": SCHEMES, "mutation_count": len(FIELDS),
                     "bounded_compatible_keep": len(covered), "scope_limited_structural_refusals": refused,
                     "rebind": verdicts, "competing_callee_conflict_classes": edges}


def joins(read, load, typed):
    """Verify same-fixture controls while recording absent cross-fixture correspondence."""
    parsed = load(f"{SYNTHESIS}/PARSED-PUBLICATION-01/evidence.json")
    for profile in ("C1", "C2", "C3", "C4"):
        for scenario, disposition in (
            ("fresh", "published"), ("stale_provider", "provider"), ("stale_parent", "parent"),
            ("revoked_generation", "authority"),
            ("omitted_schedule", "schedule-coverage" if profile == "C3" else "already-selected"),
        ):
            require(parsed["policy_counts"][f"{profile} / {scenario} / {disposition}"] == parsed["cases"] == 768,
                    (profile, scenario))
    require(parsed["joint_checks"] == 24576, "whole earlier parsed test denominator")

    archive = load(f"{RT05}/MIXED-NATIVE-ARCHIVE-01/evidence.json")
    a = archive["states"]
    require(a["baseline"] == a["rename"] and a["baseline"]["scope"] == a["proof"]["scope"] and
            a["baseline"]["proof_sha256"] != a["proof"]["proof_sha256"], "archive alone separates scope and proof bytes")
    for edit in ("foreign", "recursive"):
        require(a["baseline"]["scope"] != a[edit]["scope"] and a["baseline"]["proof_sha256"] != a[edit]["proof_sha256"] and
                archive["refusals"][f"{edit}-0"] == "wrong scope" and archive["refusals"][f"{edit}-1"] == "wrong proof_sha256",
                (edit, "refusal of a reused proof or scope"))

    cache = load(f"{RT33}/LEAN-SMT-ARTIFACT-CACHE-01/raw-37.json")
    cold = cache["lean"]["cold"]
    reuse = cache["lean"]["reuse"]
    wrong = reuse["different_valid_theorem"]
    require(wrong["check_exit"] == reuse["warm_exact"]["check_exit"] == 0 and
            wrong["request"] == reuse["warm_exact"]["request"] and
            wrong["offered_sha256"] == cold["signedWitness"]["sha256"] and
            wrong["required_sha256"] == cold["unsigned"]["sha256"] and
            wrong["offered_sha256"] != wrong["required_sha256"] and
            wrong["admission"] == "wrong_proof_root_for_exact_unsigned_request" and
            reuse["changed_domain"]["address"] is None and reuse["changed_epoch"]["address"] is None,
            "valid other theorem cannot supply exact cache request evidence")
    require(cache["tool_sha256"]["nanoda_bin"] == archive["tool_sha256"]["nanoda_bin"] and
            all(state["proof_sha256"] != result["sha256"] for state in a.values() for result in cold.values()),
            "the same proof checker does not bridge distinct proof objects")

    replica = load(f"{RT19}/REPLICA-ENVELOPE-RECOVERY-01/evidence.json")
    root_pairs = set()
    archive_roots = set()
    subjects = {item[k] for item in typed for k in ("old_callee", "candidate_callee")}
    for name, entry in replica["envelopes"].items():
        t = entry["transport"]
        source = replica["fixture"]["graph_pins"]
        r_old, r_new = t["available_but_stale"]["retained_selection"], t["catch_up_selection"]
        require(t["available_but_stale"]["fetch_status"] == 0 and
                t["available_but_stale"]["observed_tracking_ref"] == source["baseline"]["commit"] and
                t["catch_up_tracking_ref"] == source["rebind"]["commit"] and
                t["available_but_stale"]["selection_refusal"] == "observed-ref-differs-from-requested-pin" and
                t["offline_cold_rebuild_exact_inventory"] and t["offline_cold_rebuild_selection"] == r_new and
                r_old != r_new, (name, "fetch success and selection consequence separate"))
        old, new = (entry[when]["graph"] for when in ("baseline", "target"))
        root_pairs.add((old["spg_root"], new["spg_root"]))
        archive_roots.add(entry["target"]["revision"]["root"])
        require(old["binding_dependencies"]["operation"] == new["binding_dependencies"]["operation"] and
                old["binding_dependencies"]["implementation"] != new["binding_dependencies"]["implementation"],
                (name, "same operation and different selected implementation"))
        selected = {g["binding_dependencies"]["implementation"] for g in (old, new)}
        require(selected.isdisjoint(subjects), (name, "no shared exact typed implementation pin"))
    require(set(replica["envelopes"]) == {"expression", "snapshot", "value"} and
            len(root_pairs) == 1 and len(archive_roots) == 3, "three physical roots, one matching semantic target")

    plan = read("PLAN.md").decode()
    require("synthesis-vector-compatibility" in plan, "exact study reference")
    return [
        {"edge": "parsed publication → typed caller", "result": "unresolved",
         "observation": "same profile labels; typed mutation workload differs and complete trace/authority bridge absent",
         "support": [f"{SYNTHESIS}/PARSED-PUBLICATION-01/evidence.json", f"{RT24}/TYPED-CALLER-MERGE-01/evidence.json"]},
        {"edge": "mixed proof archive → exact checker request", "result": "unresolved",
         "observation": "checker binary matches; no supplied proof root, assertion or checker request bridge",
         "support": [f"{RT05}/MIXED-NATIVE-ARCHIVE-01/evidence.json", f"{RT33}/LEAN-SMT-ARTIFACT-CACHE-01/raw-37.json"]},
        {"edge": "Git replica → typed caller", "result": "unresolved",
         "observation": "three physical layouts share the replica root; selected implementation pins differ from typed fixture",
         "support": [f"{RT19}/REPLICA-ENVELOPE-RECOVERY-01/evidence.json", f"{RT24}/TYPED-CALLER-MERGE-01/evidence.json"]},
        {"edge": "replica revision → publication authority", "result": "unresolved",
         "observation": "fixture pins constrain derived replica selection; current publisher generation and parent require separate check",
         "support": [f"{RT19}/REPLICA-ENVELOPE-RECOVERY-01/evidence.json", f"{SYNTHESIS}/PARSED-PUBLICATION-01/evidence.json"]},
    ]


def main():
    tracked = {}
    cache = {}

    def read(path, revision=PIN):
        address = f"{revision}:{path}"
        if address not in cache:
            cache[address] = git("show", address)
            tracked[address] = {"blob": git("rev-parse", address).decode().strip(), "sha256": digest(cache[address])}
        return cache[address]

    def load(path):
        return json.loads(read(path))

    options = read(f"{MANAGEMENT}/RESEARCH-OPTION-MATRIX-01.md").decode().splitlines()
    definitions = {}
    for profile in PROFILES:
        key = profile.split("-")[0]
        record, = [line.split("|")[1:3] for line in options if line.startswith(f"| **{key} —")]
        title, core_bundle = (field.strip() for field in record)
        definitions[key] = {"title": title.strip("*"), "core_bundle": core_bundle, "typed_fixture_tag": profile}
    dependency = read(f"{MANAGEMENT}/RESEARCH-DEPENDENCY-MAP.md").decode().splitlines()
    link_edges = {}
    for i in EDGES:
        tag = f"DEP-{i:03}"
        line, = (line for line in dependency if line.startswith(f"| {tag} |"))
        link_edges[tag] = line.split("|")[2].strip()
    authority = {}
    for path in ("014-git-semantic-merge", "020-immutable-objects-and-implhash-calls",
                 "082-native-verification-ir-and-vcg", "083-self-hosted-sat-smt-and-certified-proof-checking"):
        found, = (line for line in read(f"draft/adr/{path}.md").decode().splitlines()
                  if re.search(r"^- \*\*Status", line))
        require("Accepted" in found, (path, "current exact accepted boundary"))
        authority[path] = found
    decisions, counts = typed_routes(read, load)
    evidence_joins = joins(read, load, decisions)
    print(json.dumps({
        "schema": "llmlang.synthesis.typed-caller-publication.v1", "baseline": PIN,
        "python": platform.python_version(), "git": git("--version").decode().strip(),
        "vectors": definitions, "dependency_edges": link_edges, "authorities": authority,
        "counts": counts, "matrix": decisions, "cross_study_joins": evidence_joins, "exact_inputs": tracked,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
