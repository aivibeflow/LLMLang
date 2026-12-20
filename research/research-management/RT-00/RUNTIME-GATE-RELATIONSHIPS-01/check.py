#!/usr/bin/env python3
"""Review a second decision-facing tranche from the existing scoped pair queue."""

import argparse
import ast
from collections import Counter, defaultdict
from fractions import Fraction
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / "PLAN-AUTHORITY-RELATIONSHIPS-01"
module = importlib.util.spec_from_file_location("relationship_source", PREVIOUS / "check.py")
source = importlib.util.module_from_spec(module)
module.loader.exec_module(source)
digest, git, read, require = source.digest, source.git, source.read, source.require

PIN = "e1e58bfd09af2b7b3cc8101a6623bb0ee0e359de"
GROUPS = {
    10: "cleanup_composition",
    59: "proof_receipt_roles",
    107: "certificate_transport",
    174: "workspace_revision",
    189: "worker_handoff",
    206: "list_public_controls",
    243: "human_requirement_approval",
    254: "alias_and_feasibility",
    283: "effect_prototype_history",
    358: "exact_provider_release",
    644: "operation_lifetime",
}
RT04 = "research/PROTOTYPES/RT-04-01"
RT05 = "research/semantic-representation/RT-05"
RT01 = "research/language-design/RT-01"
RT33 = "research/formal-verification/RT-33"
RT00 = "research/research-management/RT-00"
SNAPSHOTS = {
    "earlier_declaration_model": ("e1d2a20a1f50c98c82dfe53675393cc1f2e42d4f", 27),
    "later_declaration_model": ("015a8299cb32b09c77e8bd35443bef203d196f5d", 52),
}


def select(tracked):
    """Exclude every pair reviewed in tranche one and fix the second selection by exact cue IDs."""
    data = {name: (source.QUEUE / name).read_bytes() for name in ("pairs.jsonl", "occurrences.jsonl")}
    prior_bytes = (PREVIOUS / "evidence.json").read_bytes()
    prior = json.loads(prior_bytes)
    require(prior["queue"]["pairs_sha256"] == digest(data["pairs.jsonl"]) and
            prior["queue"]["occurrences_sha256"] == digest(data["occurrences.jsonl"]), "unchanged first queue")
    treated = {tuple(pair["paths"]) for group in prior["review"].values() for pair in group["pairs"]}
    require(len(treated) == 26, "first tranche size")
    occurrences = {row["id"]: row for row in map(json.loads, data["occurrences.jsonl"].splitlines())}
    for index in GROUPS:
        row = occurrences[index]
        lines = read(row["source"], tracked, source.BASE).decode().splitlines()
        start, end = row["lines"]
        require(digest("\n".join(lines[start - 1:end]).encode()) == row["raw_block_sha256"],
                (index, "fixed prior source cue"))

    eligible = []
    groups = defaultdict(list)
    for row in map(json.loads, data["pairs.jsonl"].splitlines()):
        pair = tuple(row["paths"])
        if row["state"] == "pending" and source.STRONG.intersection(row["cues"]) and pair not in treated:
            eligible.append(pair)
            ids = {index for seq in row["occurrences_by_signal"].values() for index in seq}
            for index in ids & GROUPS.keys():
                groups[GROUPS[index]].append(pair)
    accepted = {pair for subset in groups.values() for pair in subset}
    require(len(eligible) == 112 and len(accepted) == sum(map(len, groups.values())) == 29 and
            groups.keys() == set(GROUPS.values()), "second fixed cohort and remaining population")
    return groups, {
        "base_queue_checkpoint": source.BASE,
        "previous_tranche_sha256": digest(prior_bytes),
        "queue_inputs_sha256": {name: digest(value) for name, value in data.items()},
        "selected_by_source_block": GROUPS,
        "selected_by_group": {group: len(rows) for group, rows in groups.items()},
        "strong_pending_before": len(eligible), "reviewed_this_tranche": len(accepted),
        "strong_unreviewed_after": len(eligible) - len(accepted),
    }


def adjudicate(groups, tracked):
    """Keep a decision for every pair attached to exact pinned endpoint passages."""
    manual = json.loads((HERE / "review.json").read_bytes())
    require(groups.keys() == manual.keys(), "one scoped review per chosen group")
    results = {}
    for group, pairs in groups.items():
        review = manual[group]
        endpoints = {path for pair in pairs for path in pair}
        require(endpoints <= review["source_markers"].keys(), (group, "unlocated endpoint"))
        markers = {}
        for path, excerpt in review["source_markers"].items():
            body = read(path, tracked, PIN).decode()
            require(body.count(excerpt) == 1, (group, path, "nonunique claim excerpt", excerpt))
            markers[path] = {"line": body[:body.index(excerpt)].count("\n") + 1, "excerpt": excerpt}
        specific = {tuple(row["paths"]): row["disposition"] for row in review.get("pair_specific", [])}
        require(specific.keys() <= set(pairs), (group, "exception belongs to a selected pair"))
        results[group] = {
            "finding": review["finding"], "decision_boundary": review["decision_boundary"],
            "source_markers": markers,
            "pairs": [{"paths": pair, "disposition": specific.get(pair, review["disposition"])} for pair in pairs],
        }
    return results


def case_json(path, tracked):
    """Read a pinned experimental ledger."""
    return json.loads(read(path, tracked, PIN))


def old_declaration_runs(tracked):
    """Independently count and freshly rerun the two exact tiny RT-04 model snapshots."""
    results = {}
    for label, (revision, expected) in SNAPSHOTS.items():
        with TemporaryDirectory(prefix="llmlang-rt04-count-") as scratch:
            root = Path(scratch)
            for file in ("rt04_model.py", "test_rt04_model.py"):
                data = read(f"{RT04}/{file}", tracked, revision)
                (root / file).write_bytes(data)
            tree = ast.parse((root / "test_rt04_model.py").read_bytes())
            count = sum(isinstance(node, ast.FunctionDef) and node.name.startswith("test_") for node in ast.walk(tree))
            run = subprocess.run([sys.executable, "-B", "-m", "unittest", "-q", "test_rt04_model"],
                                 env={"LC_ALL": "C", "PATH": "/usr/bin:/bin"}, cwd=root,
                                 text=True, capture_output=True, check=False, timeout=15)
            observed = re.search(r"(?m)^Ran (\d+) tests? in", run.stderr)
            require(observed and (count, int(observed[1]), run.returncode) == (expected, expected, 0) and
                    run.stderr.rstrip().endswith("OK"), (revision, "exact RT-04 suite replay"))
            results[label] = {"commit": revision, "source_test_methods": count, "fresh_passes": int(observed[1])}
    return results


def guard_transport(text, dimension):
    """Recognize terminal empty-clause syntax for the small recorded DRAT rows."""
    if not text or len(text.encode()) > 4096 or not text.endswith("\n") or len(text.splitlines()) > 64:
        return "text-refused"
    rows = []
    for line in text.splitlines():
        delete = line.startswith("d ")
        fields = line[2:].split() if delete else line.split()
        if not fields or fields[-1] != "0" or any(not re.fullmatch(r"-?[1-9][0-9]*", x) for x in fields[:-1]):
            return "line-refused"
        if any(abs(int(x)) > dimension for x in fields[:-1]):
            return "literal-refused"
        rows.append((delete, bool(fields[:-1])))
    empty_adds = [index for index, row in enumerate(rows) if row == (False, False)]
    return "eligible" if empty_adds == [len(rows) - 1] else "ending-refused"


def drat_boundary(tracked):
    """Check paired query identities and independently reclassify the exact transport controls."""
    drat = case_json(f"{RT33}/DRAT-MATCHED-SCOPE-01/evidence.json", tracked)
    earlier = read(f"{RT33}/LRAT-CHECKER-BASELINE-01/evidence.json", tracked)
    require(digest(earlier) == drat["lrat_receipt_sha256"], "paired LRAT receipt")
    lrat = json.loads(earlier)["positive_inputs"]
    observations = {}
    dimensions = {}
    for label, row in drat["checks"].items():
        original = lrat[label]
        require(row["query"] == original["cnf"] and
                row["lrat_sha256"] == original["certificate_sha256"], (label, "shared formula and earlier proof"))
        dimensions[label] = int(row["query"].split()[2])
        proof = row["drat"]
        prefix = row["strict_prefix"]
        require(digest(proof.encode()) == row["drat_sha256"] and
                digest(prefix.encode()) == row["strict_prefix_sha256"] and proof.startswith(prefix),
                (label, "distinct raw and prefix artifacts"))
        require(guard_transport(proof, dimensions[label]) == row["profile"] and
                guard_transport(prefix, dimensions[label]) == "eligible", (label, "byte-level admissibility"))
        require(all(line.startswith("d ") for line in proof[len(prefix):].splitlines()) and
                row["reference_checker"]["verdict"] == row["strict_prefix_checker"]["verdict"] == "VERIFIED",
                (label, "archived semantic result and cleanup suffix"))
        observations[label] = {"raw_profile": row["profile"], "prefix_changes_bytes": prefix != proof}
    controls = {}
    for name, row in drat["controls"].items():
        dimension = int(lrat[row["query"]]["cnf"].split()[2])
        require(guard_transport(row["proof"], dimension) == row["profile"] and
                digest(row["proof"].encode()) == row["proof_sha256"], (name, "wrong admission classification"))
        reference = row["reference_checker"]
        controls[name] = {"transport": row["profile"], "reference": reference["verdict"] if reference else None}
    require(len(controls) == 6, "full transport control set")
    require(controls["unit_without_bytes"] == {"transport": "text-refused", "reference": "VERIFIED"} and
            controls["four_without_final"] == {"transport": "ending-refused", "reference": "VERIFIED"} and
            controls["sat_wrong_query"] == {"transport": "eligible", "reference": "NOT VERIFIED"},
            "both directions of false equivalence")
    return {"paired_formula_checks": observations, "controls": controls}


def worker_handoff(tracked):
    """Project and compare the complete common receipt fields for all recorded inputs."""
    earlier = read(f"{RT01}/T33-COOPERATIVE-CLEANUP-01/evidence.json", tracked)
    base = json.loads(earlier)
    moved = case_json(f"{RT01}/T33-COOPERATIVE-HANDOFF-01/evidence.json", tracked)
    require(moved["base_evidence_sha256"] == digest(earlier) and base["runtime_revision"] == moved["runtime_revision"],
            "same earlier fixture evidence and native runtime")
    baseline = base["histories"]
    moving = moved["histories"]
    keys = set(baseline[0])
    equal = 0
    for before, after in zip(baseline, moving, strict=True):
        require(set(before) == keys and before == {name: after[name] for name in keys},
                "complete common source-side observation")
        equal += bool(after["distinct_cleanup_worker"])
    require(equal == len(baseline) == len(moving) == 36, "bounded matched handoff histories")
    return {"equal_projected_histories_per_optimization": equal,
            "projected_fields": sorted(keys), "optimization_controls": sorted(moved["controls_by_optimization"])}


def lifetime_policy(tracked):
    """Recompute exact-pair expectations and count alternate-selection disagreements."""
    receipt = case_json(f"{RT05}/OPERATION-LIFETIME-01/evidence.json", tracked)
    alternatives = defaultdict(lambda: Counter(wrong_exact_target=0, unexpected_denial=0, unexpected_execution=0))
    queries = 0
    for history in receipt["histories"]:
        exact = history["checkpoints"][0]["expected_exact"]
        require(exact in history["known_historical_pairs"] and history["original_value_retrievable"] and
                len(history["lifecycle_refusals"]) == 3, "historic archive readability and retired ID refusals")
        for row in history["checkpoints"]:
            queries += 1
            required = exact
            if row["original_state"] == "retired" and not history["archived_execution_allowed"]:
                required = None
            require(row["expected_exact"] == row["compared_resolutions"]["exact"] == required,
                    "exact pair and explicit archive policy")
            for strategy, actual in row["compared_resolutions"].items():
                counts = alternatives[strategy]
                if actual is None and required is not None:
                    counts["unexpected_denial"] += 1
                elif actual is not None and required is None:
                    counts["unexpected_execution"] += 1
                elif actual != required:
                    counts["wrong_exact_target"] += 1
    require(len(receipt["histories"]) == 16 and queries == receipt["queries"] == 112 and
            alternatives == receipt["resolution_comparison"], "finite lifetime comparison denominators")
    return {"histories": len(receipt["histories"]), "queries": queries, "comparison": alternatives}


def selected_observations(tracked):
    """Compare retained public control, release and revision evidence at its declared boundary."""
    t45 = case_json(f"{RT01}/T45-ORGANIZER-CONTROLS-01/evidence.json", tracked)
    require(t45["builds"]["O0"] == t45["builds"]["O3"] and len(t45["builds"]["O0"]) == 10,
            "public organizer controls across optimization builds")
    exposed = t45["builds"]["O0"]["T45.08"]
    identity = t45["builds"]["O0"]["T45.09"]
    require(exposed["forward"] == ["end", [9, 6, 1]] and exposed["backward"] == ["end", [1, 6, 9]]
            and not exposed["intermediate_frame_accepted"], "intermediate frame can disagree with final structure")
    require(identity["matching_payloads"] and not identity["identity_accepted"], "payload equality versus node identity")
    t51 = case_json(f"{RT01}/T51-PUBLICATION-QUALIFICATION-01/evidence.json", tracked)["results"]
    states = [row["balances"] for row in t51["fresh_import_history"]]
    mutant_final = t51["oracle_stale_mutant"][0]
    require(states == [[0, 1], [1, 0], [0, 1]] and
            all(sum(state) == 1 for state in [*states, mutant_final]) and mutant_final != states[-1],
            "local conservation does not distinguish a stale publication")
    require(t51["stale_commit"]["code"] == "StaleRevision" and
            t51["candidate_revision_after_stale_request"] == 1, "preserved verified workspace revision")
    release = case_json("research/research-management/planning-and-synthesis/"
                        "EXACT-PROVIDER-RELEASE-01/evidence.json", tracked)
    routes = {}
    for route, result in release["outcomes"].items():
        previous_release = None
        accepted = []
        refused = []
        for label, action in result["attempts"].items():
            if action["verdict"] == "published":
                accepted.append(label)
            else:
                refused.append(label)
        for before, after, _ in result["history"]:
            require(before == previous_release, (route, "continuous selected release chain"))
            previous_release = after
        require(len(accepted) == len(result["history"]) == 3 and len(refused) == 11 and
                previous_release == result["history"][0][1], (route, "local gate and rollback results"))
        routes[route] = {"successful_selected_revisions": len(accepted), "refused_attempts": len(refused)}
    return {"T45_public_controls_per_build": 10, "T51_publishable_balance_history": states,
            "T51_stale_mutant_final_balances": mutant_final, "provider_release_receipt": routes}


def check():
    """Bind selected pairs and collect independent checks without running a corpus scan."""
    tracked = {}
    groups, selection = select(tracked)
    reviewed = adjudicate(groups, tracked)
    require(2 * Fraction(1, 2) == 1 and 1 % 2 != 0, "rational witness and integer-only refutation")
    return {
        "schema": "llmlang.rt00.runtime-gate-relationships.v1", "reviewed_tree": PIN,
        "selection": selection, "reviewed": reviewed,
        "historical_rt04_test_runs": old_declaration_runs(tracked),
        "drat_lrat_comparison": drat_boundary(tracked), "t33_handoff": worker_handoff(tracked),
        "rt05_lifetime": lifetime_policy(tracked), "selected_observations": selected_observations(tracked),
        "restricted_affine_control": {"rational_model_for_2x_eq_1": "1/2", "integer_models": 0},
        "exact_git_inputs": tracked, "python": ".".join(map(str, sys.version_info[:3])),
    }


def main():
    """Emit the new evidence receipt or replay it byte for byte."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", type=Path)
    args = parser.parse_args()
    rendered = json.dumps(check(), ensure_ascii=False, indent=2, sort_keys=True) + "\n"
    if args.verify:
        require(rendered == args.verify.read_text(encoding="utf-8"), "archived merged evidence receipt")
    else:
        print(rendered, end="")


if __name__ == "__main__":
    main()
