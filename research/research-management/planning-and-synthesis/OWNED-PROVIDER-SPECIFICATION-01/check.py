"""Enumerate local claims over two disjoint archived ownership workloads."""

import argparse
import csv
import hashlib
import itertools
import json
import platform
import subprocess
from collections import Counter, defaultdict
from pathlib import Path


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
AXES = PROTOCOL["axes"]


def git(*args):
    return subprocess.check_output(["git", "-C", str(HERE), *args])


def load_input(label):
    spec = PROTOCOL["inputs"][label]
    object_name = f"{PROTOCOL['baseline']}:{spec['path']}"
    if git("rev-parse", object_name).decode().strip() != spec["blob"]:
        raise ValueError(f"Changed pinned object for {label}")
    return git("cat-file", "blob", spec["blob"])


def native_data():
    receipt = json.loads(load_input("native_receipt"))
    axes = PROTOCOL["native_subjects"]
    results = {}
    rebinds = {}
    full_traces = set()
    provider_objects = {name: item["object_sha256"] for name, item in receipt["providers"].items()}
    assert len(set(provider_objects.values())) == len(axes["provider"])
    assert all(item["required_contract"] == receipt["contract"] for item in receipt["providers"].values())
    for transfer in axes["transfer"]:
        caller_sources = set()
        input_count = 0
        for provider in axes["provider"]:
            entry = receipt["results"][f"{transfer}/{provider}"]
            assert entry["substituted_object_rejected"]
            caller_sources.add(entry["caller_source_value"])
            native_routes = [entry["native"][route] for route in axes["route"]]
            assert native_routes[0] == native_routes[1]
            input_count = native_routes[0]["rows"]
            trace = native_routes[0]["trace_sha256"]
            full_traces.add(trace)
            for route in axes["route"]:
                results[f"native/{transfer}/{provider}/{route}"] = {
                    "family": "native", "scope": [receipt["input_rows_sha256"], transfer],
                    "provider": provider_objects[provider], "route": route, "trace": trace,
                    "integrity": "full",
                }
        rebind = receipt["results"][f"{transfer}/rebind"]
        assert len(caller_sources) == 1
        assert rebind["same_caller_source_and_contract"] and rebind["different_exact_roots"]
        assert rebind["total_rows_per_provider"] == input_count == 82 * 2 * 4**3 * 2
        changed = rebind["incorrect_cached_rows_with_caller_and_contract_key"]
        assert 0 < changed == rebind["language_trace_changes"] == rebind["physical_audit_changes"] < input_count
        rebinds[transfer] = {"changed_rows": changed, "rows": input_count}
    assert len(full_traces) == len(axes["transfer"]) * len(axes["provider"])
    return results, rebinds


def rollback_data():
    receipt = json.loads(load_input("rollback_receipt"))
    raw = load_input("rollback_rows")
    assert hashlib.sha256(raw).hexdigest() == receipt["raw_sha256"]
    rows = list(map(json.loads, raw.splitlines()))
    assert len(rows) == receipt["cases"] == len({tuple(row["input"]) for row in rows})
    outcomes = {}
    subjects = {}
    keys = PROTOCOL["rollback_subjects"] + PROTOCOL["rollback_control_offers"]
    for key in keys:
        counts = {projection: 0 for projection in AXES["projection"]}
        effect_mismatches = owner_mismatches = 0
        for row in rows:
            observed = row[key]
            expected = row["independent"]
            assert observed[:4] == expected[:4]
            different_owner = observed[4] != expected[4]
            different_effects = observed[5:] != expected[5:]
            counts["full"] += different_owner or different_effects
            counts["omit_owner"] += different_effects
            counts["omit_effects"] += different_owner
            effect_mismatches += different_effects
            owner_mismatches += different_owner
            if "omit_release_event" in key:
                assert observed[4] == expected[4]
                assert observed[5:] == (expected[5:-1] if row["input"][2] else expected[5:])
            if "discard_failed_owner" in key:
                assert observed[4] == 0 and observed[5:] == expected[5:]
        archived = receipt["outcomes"][key]
        assert archived["mismatches"] == counts["full"]
        assert archived["differing_fields"]["ordered_effects"] == effect_mismatches
        assert archived["differing_fields"]["ownership"] == owner_mismatches
        outcomes[key] = counts
        scope = receipt["scope"]
        subjects[f"rollback/{key}"] = {
            "family": "rollback", "scope": [scope["contract_sha256"], scope["input_sha256"]],
            "provider": "same-scripted-dispositions", "route": key,
            "trace": archived["trace_sha256"], "integrity": "changed" if counts["full"] else "full",
        }
    assert len({subjects[f"rollback/{key}"]["trace"] for key in PROTOCOL["rollback_subjects"]}) == 1
    assert all(outcomes[key]["full"] == 0 for key in PROTOCOL["rollback_subjects"])
    assert all(outcomes[key]["full"] > 0 for key in PROTOCOL["rollback_control_offers"])
    return subjects, {"rows": len(rows), "changes_by_projection": outcomes}


def census():
    matrix = load_input("matrix").decode()
    section = matrix.split("## 3. Normalized decisions", 1)[1].split("## 4.", 1)[0]
    matrix_names = [
        row.split("|")[1].strip()
        for row in section.splitlines()
        if row.startswith("| ") and not row.startswith(("| Decision |", "|---", "| ---"))
    ]
    matrix_rows = set(matrix_names)
    assert len(matrix_names) == len(matrix_rows)
    families = json.loads((HERE / "families.json").read_bytes())
    documented_rows = [
        name for groups in families.values() for group in groups for name in group["decisions"]
    ]
    assert len(documented_rows) == len(set(documented_rows))
    if matrix_rows != set(documented_rows):
        raise ValueError(f"Matrix decisions differ from census: {matrix_rows ^ set(documented_rows)}")
    return {status: sum(len(group["decisions"]) for group in groups) for status, groups in families.items()}


def invalid_reasons(request, offer, offered_id, binding, claim, projection):
    reasons = []
    if binding == "contract_only":
        reasons.append("binding_lacks_selected_implementation")
    if projection != "full":
        reasons.append("projected_observation")
    if offered_id == PROTOCOL["missing_offer"]:
        return reasons + ["absent_receipt"]
    if request["family"] != offer["family"]:
        return reasons + ["different_workload"]
    if request["scope"] != offer["scope"]:
        reasons.append("different_execution_scope")
    if request["provider"] != offer["provider"]:
        reasons.append("different_provider")
    if request["trace"] != offer["trace"] or offer["integrity"] != "full":
        reasons.append("different_complete_observations")
    if claim == "exact_route_receipt" and request["route"] != offer["route"]:
        reasons.append("different_route")
    return reasons


def class_oracle(requests):
    """Derive allowed cell identities from preregistered pairs, without verdict predicates."""
    groups = defaultdict(list)
    for key in requests:
        parts = key.split("/")
        group = tuple(parts[:-1]) if parts[0] == "native" else ("rollback",)
        groups[group].append(key)
    exact_pairs = {(key, key) for key in requests}
    observed_pairs = {
        pair for group in groups.values() for pair in itertools.product(group, repeat=2)
    }
    claims = {"exact_route_receipt": exact_pairs, "same_cohort_observation": observed_pairs}
    valid = {
        (a, b, binding, claim, "full")
        for claim, pairs in claims.items()
        for a, b in pairs
        for binding in ("explicit_pin", "exact_snapshot")
    }
    return groups, valid


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cells", type=Path, required=True)
    args = parser.parse_args()
    native, rebinds = native_data()
    rollback, rollback_summary = rollback_data()
    decision_roster = census()
    earlier_space = json.loads(load_input("original_space"))
    assert "explicit_pin" in earlier_space["axes"]["binding"]
    assert "snapshot_resolved" in earlier_space["axes"]["binding"]
    earlier_protocols = [
        json.loads(load_input(key)) for key in ("schedule_protocol", "archive_protocol")
    ]
    assert all(earlier_protocols)
    requests = sorted(key for key, entry in (native | rollback).items() if entry["integrity"] == "full")
    offers = native | rollback | {PROTOCOL["missing_offer"]: {}}
    cells = []
    accepted = set()
    failed_counts = Counter()
    for key in itertools.product(requests, sorted(offers), *AXES.values()):
        request, offer, binding, claim, projection = key
        reasons = invalid_reasons(offers[request], offers[offer], offer, binding, claim, projection)
        if not reasons:
            accepted.add(key)
        failed_counts.update(reasons)
        cells.append([*key, reasons])
    groups, expected = class_oracle(requests)
    assert accepted == expected
    assert all(len(group) == 2 for group in groups.values())
    exact_counts = Counter(key[3] for key in accepted)
    columns = ["request", "offer", "binding", "claim", "projection", "failed_constraints"]
    with args.cells.open("w", encoding="utf-8", newline="") as output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n")
        writer.writerow(columns)
        for *cell, reasons in cells:
            writer.writerow([*cell, ",".join(reasons)])
    print(json.dumps({
        "protocol_sha256": hashlib.sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
        "family_roster_sha256": hashlib.sha256((HERE / "families.json").read_bytes()).hexdigest(),
        "raw_cell_table_sha256": hashlib.sha256(args.cells.read_bytes()).hexdigest(),
        "baseline": PROTOCOL["baseline"],
        "tool_versions": {"python": platform.python_version(), "git": git("--version").decode().strip()},
        "decision_roster": decision_roster,
        "native_rebind_comparisons": rebinds,
        "rollback_projection_comparisons": rollback_summary,
        "classes": {"/".join(group): members for group, members in sorted(groups.items())},
        "counts": {
            "requests": len(requests), "offers": len(offers), "cells": len(cells),
            "supported_cells_by_claim": dict(sorted(exact_counts.items())),
            "excluded_cells": len(cells) - len(accepted),
            "failure_reason_counts_overlap": dict(sorted(failed_counts.items())),
        },
    }, indent=2))


if __name__ == "__main__":
    main()
