#!/usr/bin/env python3
"""Verify the preregistered numbered Scenario cohorts and exact evidence boundaries."""

from collections import Counter
import csv
import importlib.util
import json
from pathlib import Path, PurePosixPath
import platform
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location(
    "frozen_source", HERE.parent / "PLAN-AUTHORITY-RELATIONSHIPS-01/check.py"
)
source = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(source)
PIN = "075f2166ff03b72d52c67579c9cfebe703611913"
ARCHIVED_TESTS = "b808c3a8f984bbc5c175ecf45d61e0e8db7a00bb"
QUEUE = f"{source.RT00}/SUPERSESSION-CONTRADICTION-01"


def require(condition, explanation):
    if not condition:
        raise SystemExit(f"Scenario adjacency evidence mismatch: {explanation}")


def scenario(path):
    """Identify first-party numbered Scenario report paths, retaining letter suffixes."""
    return (path.startswith("research/") and not path.startswith("research/references/") and
            re.match(r"RESEARCH-SCENARIO-[0-9]+(?:[^0-9]|$)", PurePosixPath(path).name) is not None)


def choose(read):
    """Partition the old queue before inspecting the new report dispositions."""
    pair_bytes = read(f"{QUEUE}/pairs.jsonl")
    occurrence_bytes = read(f"{QUEUE}/occurrences.jsonl")
    inventory = json.loads(read(f"{QUEUE}/evidence.json"))
    rows = list(map(json.loads, pair_bytes.splitlines()))
    numbers = [i for i, row in enumerate(rows, 1) if row["state"] == "pending"]
    adjacency = {i: rows[i - 1] for i in numbers if rows[i - 1]["cues"] == ["adjacency"]}
    require(inventory["checkpoint"] == source.BASE and inventory["candidate_pairs"] == len(rows) == 671,
            "original queue identity and size")
    require(len(numbers) == 632 and len(adjacency) == 494, "original pending denominator")
    cohorts = {}
    for i, row in adjacency.items():
        paths = row["paths"]
        scenario_count = sum(map(scenario, paths))
        if scenario_count and not any(p.startswith("research/references/") for p in paths):
            cohorts[i] = (row, "scenario-pair" if scenario_count == 2 else "scenario-context")
    occurrences = {r["id"]: r for r in map(json.loads, occurrence_bytes.splitlines())}
    require({121, 593, 637} <= cohorts.keys(), "traceable membership controls")
    require(rows[478]["cues"] != ["adjacency"] and 479 not in cohorts, "exclude earlier reviewed strong pair")
    require(len(cohorts) == 83 and len(set(adjacency) - cohorts.keys()) == 411, "exact selected partition")
    return cohorts, occurrences, {
        "adjacency_only_original_pending": len(adjacency), "selected": len(cohorts),
        "cohorts": Counter(cohort for _, cohort in cohorts.values()),
        "adjacency_pairs_outside_cohort": sorted(adjacency.keys() - cohorts.keys()),
        "strong_pairs_outside_cohort_already_reviewed": len(numbers) - len(adjacency),
        "unbound_strong_blocks_outside_queue": inventory["cue_blocks_without_targets"],
        "unresolved_endpoint_occurrences_outside_queue": inventory["unresolved_endpoint_occurrences"],
    }


def bind_reviews(cohorts, occurrences, read):
    """Bind each human scope judgment to the exact paths, source blobs and cue blocks."""
    reviewed = {}
    endpoint_contents = {}
    cue_records = {}
    categories = {"complement", "navigation", "provenance", "refinement", "synthesis"}
    with (HERE / "review.tsv").open() as handle:
        for item in csv.DictReader(handle, delimiter="\t"):
            ordinal = int(item["ordinal"])
            require(ordinal in cohorts and ordinal not in reviewed, (ordinal, "eligible, unique judgment"))
            row, cohort = cohorts[ordinal]
            require(item["disposition"] in categories and item["scope"], (ordinal, "explicit reading"))
            for path in row["paths"]:
                if path not in endpoint_contents:
                    archived = read(path, source.BASE)
                    current = read(path)
                    lines = current.decode().splitlines()
                    heading, title = next((i, line) for i, line in enumerate(lines, 1) if line.startswith("# "))
                    status = next(
                        (i for i, line in enumerate(lines, 1) if line.startswith(("**Status:", "**Status**"))),
                        None,
                    )
                    endpoint_contents[path] = {
                        "archived_sha256": source.digest(archived), "current_sha256": source.digest(current),
                        "changed_since_queue": archived != current, "heading_line": heading, "heading": title[2:],
                        "status_line": status,
                    }
            identifiers = {identifier for ids in row["occurrences_by_signal"].values() for identifier in ids}
            for identifier in identifiers:
                if identifier not in cue_records:
                    cue = occurrences[identifier]
                    archive = read(cue["source"], source.BASE)
                    start, end = cue["lines"]
                    exact = "\n".join(archive.decode().splitlines()[start - 1:end])
                    require(source.digest(exact.encode()) == cue["raw_block_sha256"], identifier)
                    cue_records[identifier] = {"path": cue["source"], "lines": [start, end],
                                               "sha256": cue["raw_block_sha256"]}
                cue = occurrences[identifier]
                require(cue["source"] in row["paths"] and any(
                    target[0] in row["paths"] and target[0] != cue["source"] for target in cue["targets"]
                ), (ordinal, identifier, "both exact endpoints in nominated relation"))
            reviewed[ordinal] = {"cohort": cohort, "disposition": item["disposition"],
                                 "endpoint_paths": row["paths"], "cue_block_ids": sorted(identifiers)}
    require(reviewed.keys() == cohorts.keys(), "complete human review and no additions")
    return reviewed, endpoint_contents, cue_records


def comparison_tests(read):
    """Replay four finite subject suites at historical and applicability pins."""
    root = "research/PROTOTYPES/RT-04-01"
    models = {"rt04_close_evidence": 8, "optional_presence_model": 8,
              "schema_evolution_model": 6, "scheduler_fairness_model": 5}
    outcomes = {}
    with tempfile.TemporaryDirectory() as work:
        for module, expected in models.items():
            filenames = [f"{module}.py", f"test_{module}.py"]
            snapshots = []
            for revision in (ARCHIVED_TESTS, PIN):
                payload = [read(f"{root}/{file}", revision) for file in filenames]
                for filename, data in zip(filenames, payload, strict=True):
                    (Path(work) / filename).write_bytes(data)
                snapshots.append(payload)
                run = subprocess.run([sys.executable, "-B", "-m", "unittest", f"test_{module}"],
                                     cwd=work, capture_output=True, text=True, check=True)
                require(f"Ran {expected} tests" in run.stderr and run.stderr.rstrip().endswith("OK"),
                        (module, revision, "finite unittest fixture"))
            outcomes[module] = {"passed_at_each_pin": expected, "identical_source_and_tests": snapshots[0] == snapshots[1]}
    return outcomes


def independent_discriminators():
    """Derive selected contrast cases without importing or using the model runners."""
    cases = [{}, {"value": None}, {"value": 0}]
    collapsed = [document.get("value") for document in cases]
    lossless = [(("value" in document), document.get("value")) for document in cases]
    require(len(set(collapsed)) == 2 and len(set(lossless)) == 3, "JSON presence discriminator")
    cycles = {"continuous": [True], "intermittent": [False, True, True]}
    classification = {
        name: {"weak_permits_starvation": not all(enabled), "strong_permits_starvation": not any(enabled)}
        for name, enabled in cycles.items()
    }
    require(classification == {"continuous": {"weak_permits_starvation": False, "strong_permits_starvation": False},
                               "intermittent": {"weak_permits_starvation": True, "strong_permits_starvation": False}},
            "abstract fairness outcomes")
    old_wire = {"port": 42}
    inherited_defaults = [old_wire.get("flag", default) for default in (False, True)]
    explicit_value = [{"flag": False}.get("flag", default) for default in (False, True)]
    require(inherited_defaults != explicit_value, "absence and explicit default differ")
    return {"optional_presence_input_cases": cases, "optional_collapsed_outcomes": len(set(collapsed)),
            "optional_lossless_outcomes": len(set(lossless)), "fairness": classification,
            "schema_absent_default_results": inherited_defaults, "schema_explicit_false_results": explicit_value}


def applicability_control(read, endpoints):
    """Check the changed semantic-status marker and the wire comparison boundary."""
    scenario34 = ("research/formal-verification/RT-07/"
                  "RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md")
    old_status = read(scenario34, source.BASE).decode().splitlines()[2]
    new_status = read(scenario34).decode().splitlines()[2]
    require("JSON correspondence and source-derived CPC binding remain open." in old_status and
            "SCW-31 through SCW-33 cover canonical JSON" in new_status and
            "SCW-34 through SCW-41 are open" in new_status, "correct historical versus current status")
    adr = "draft/adr/023-immutable-components-and-toolchain-compatibility.md"
    decision = read(adr).decode()
    require("**Status** — Accepted" in decision and
            "one coherent version of the LLMLang toolchain" in decision and
            "no promise of cross-version wire compatibility" in decision, "accepted external wire scope")
    changed = sorted(path for path, item in endpoints.items() if item["changed_since_queue"])
    require(changed == ["research/README.md", scenario34], "all changed endpoints reviewed")
    return {"changed_endpoints": changed, "scenario_34_status_line": 3,
            "scenario_34_old_status": old_status, "scenario_34_new_status": new_status,
            "adr_023_source": adr}


def main():
    exact_inputs = {}
    cached = {}

    def read(path, revision=PIN):
        key = (revision, path)
        if key not in cached:
            cached[key] = source.read(path, exact_inputs, revision)
        return cached[key]

    cohorts, occurrences, population = choose(read)
    reviews, endpoints, cue_records = bind_reviews(cohorts, occurrences, read)
    results = {
        "schema": "llmlang.rt00.scenario-adjacency.v1", "queue_checkpoint": source.BASE,
        "review_checkpoint": PIN, "historical_test_checkpoint": ARCHIVED_TESTS,
        "python": platform.python_version(), "git": source.git("--version").decode().strip(),
        "review_tsv_sha256": source.digest((HERE / "review.tsv").read_bytes()), "population": population,
        "dispositions": Counter(item["disposition"] for item in reviews.values()),
        "reviews": reviews, "endpoints": endpoints, "cue_blocks": cue_records,
        "exact_inputs": exact_inputs, "finite_test_replays": comparison_tests(read),
        "independent_discriminators": independent_discriminators(),
        "applicability_controls": applicability_control(read, endpoints),
    }
    print(json.dumps(results, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
