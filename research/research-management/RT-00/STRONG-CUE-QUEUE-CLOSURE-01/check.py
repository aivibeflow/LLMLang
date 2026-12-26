#!/usr/bin/env python3
"""Reconcile the final frozen cue cohort and recheck selected bounded observations."""

from collections import Counter
import csv
import gzip
import importlib.util
from itertools import accumulate, product, zip_longest
import json
from pathlib import Path
import platform
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location(
    "frozen_source", HERE.parent / "PLAN-AUTHORITY-RELATIONSHIPS-01/check.py"
)
source = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(source)
PIN = "ed47c9fde55b0fa52cc119adaf37ef195a5fb6af"
RT00 = source.RT00
RT01 = "research/language-design/RT-01"
STRONG = {"conflict", "replacement"}


def require(condition, detail):
    if not condition:
        raise SystemExit(f"Strong-cue closure evidence mismatch: {detail}")


def has_strong(row):
    return bool(STRONG.intersection(row["cues"]))


def queue(read):
    archive = f"{RT00}/SUPERSESSION-CONTRADICTION-01"
    rows = [json.loads(line) for line in read(f"{archive}/pairs.jsonl").splitlines()]
    occurrences = [json.loads(line) for line in read(f"{archive}/occurrences.jsonl").splitlines()]
    record = json.loads(read(f"{archive}/evidence.json"))
    require(record["checkpoint"] == source.BASE, "original checkpoint")
    indexed = {tuple(row["paths"]): (number, row) for number, row in enumerate(rows, 1)}
    require(len(indexed) == len(rows) == record["candidate_pairs"] == 671, "unique pair keys")
    states = Counter(row["state"] for row in rows)
    require(states == record["pair_states"], "historical pair partition")
    strong = {key for key, (_, row) in indexed.items() if row["state"] == "pending" and has_strong(row)}
    require(len(strong) == record["pending_distinct_strong_pairs"] == 138, "strong denominator")
    previous = set()
    tranches = {}
    for name, field, expected in (
        ("PLAN-AUTHORITY", "review", 26),
        ("RUNTIME-GATE", "reviewed", 29),
        ("VERIFICATION-BOUNDARY", "reviewed", 51),
    ):
        receipt = json.loads(read(f"{RT00}/{name}-RELATIONSHIPS-01/evidence.json"))
        pairs = [tuple(pair["paths"]) for group in receipt[field].values() for pair in group["pairs"]]
        unique = set(pairs)
        require(len(pairs) == len(unique) == expected, (name, "denominator or duplicate"))
        require(unique <= strong and previous.isdisjoint(unique), (name, "eligibility and disjointness"))
        previous.update(unique)
        tranches[name] = expected
    selected = {indexed[key][0]: indexed[key][1] for key in strong - previous}
    by_id = {row["id"]: row for row in occurrences}
    require(len(by_id) == record["cue_blocks"] == len(occurrences), "unique occurrence IDs")
    unbound = [row for row in occurrences if has_strong(row) and not row["targets"]]
    missing = [(row, target) for row in occurrences for target in row["targets"] if not target[1]]
    require(len(unbound) == 379, "unbound strong cue blocks")
    require(len(missing) == record["unresolved_endpoint_occurrences"] == 3, "unresolved target count")
    require({row["id"] for row, _ in missing} == {315, 316} and all(
        target[0] == "research/references/snapshots/OCI/layer.md" for _, target in missing
    ), "two copied OCI source blocks")
    require(len(selected) == 32 and states["pending"] - len(strong) == 494, "selected and residual populations")
    return selected, by_id, {
        "original_candidate_pairs": len(indexed), "original_pair_states": states,
        "original_cue_blocks": len(occurrences), "original_pending_strong_pairs": len(strong),
        "prior_strong_tranches": tranches, "final_strong_tranche": len(selected),
        "strong_pending_after_review": len(strong) - len(previous) - len(selected),
        "adjacency_only_pending_pairs": states["pending"] - len(strong),
        "strong_blocks_without_targets": len(unbound),
        "unresolved_endpoint_occurrences": len(missing),
        "blocks_containing_unresolved_endpoints": sorted({row["id"] for row, _ in missing}),
    }


def bind_review(selected, occurrences, read):
    def mark(path, marker):
        lines = read(path).decode().splitlines()
        matches = [(line, text) for line, text in enumerate(lines, 1) if marker in text]
        require(len(matches) == 1, (path, marker, len(matches)))
        line, text = matches[0]
        return {"path": path, "line": line, "line_sha256": source.digest(text.encode())}

    def cue(identifier):
        row = occurrences[identifier]
        lines = read(row["source"], source.BASE).decode().splitlines()
        start, end = row["lines"]
        exact = source.digest("\n".join(lines[start - 1:end]).encode())
        require(exact == row["raw_block_sha256"], (identifier, "archived cue mismatch"))
        return {"id": identifier, "path": row["source"], "lines": [start, end], "sha256": exact}

    reviewed = {}
    categories = {"navigation", "compatible", "supersession-with-provenance-gap", "chronological-extension"}
    with (HERE / "review.tsv").open() as report:
        for item in csv.DictReader(report, delimiter="\t"):
            ordinal = int(item["ordinal"])
            require(ordinal in selected and ordinal not in reviewed, (ordinal, "new selected ordinal"))
            row = selected[ordinal]
            cues = {identifier for ids in row["occurrences_by_signal"].values() for identifier in ids}
            require(item["disposition"] in categories and item["scope"], (ordinal, "complete scope"))
            reviewed[ordinal] = {
                "disposition": item["disposition"],
                "endpoints": [mark(path, item[key]) for path, key in
                              zip(row["paths"], ("first_marker", "second_marker"), strict=True)],
                "cue_blocks": [cue(identifier) for identifier in sorted(cues)],
            }
    require(reviewed.keys() == selected.keys(), "all source-pinned judgments")
    return reviewed


def refund_check(read):
    """Recompute every archived prefix increment using cumulative exact entitlement."""
    folder = f"{RT01}/T16-PARTIAL-REFUND-01"
    record = json.loads(read(f"{folder}/evidence.json"))["outcomes"]
    raw = {}
    for variant in ("reference", "per_call_rounding", "remaining_balance"):
        archive = read(f"{folder}/generated/{variant}.jsonl.gz")
        raw[variant] = gzip.decompress(archive)
        require(record[variant]["sha256"] in {source.digest(archive), source.digest(raw[variant])},
                (variant, "published observation digest"))
    mismatches = {key: Counter() for key in raw}
    partitions = steps = 0
    for lines in zip_longest(*(data.splitlines() for data in raw.values())):
        require(all(lines), "aligned complete refund variants")
        rows = [json.loads(line) for line in lines]
        units, paid, partition, _ = rows[0]
        require(all(row[:3] == rows[0][:3] for row in rows), "same arithmetic subject")
        prefixes = [0, *(qty * paid // units for qty in accumulate(partition))]
        credits = [after - before for before, after in zip(prefixes, prefixes[1:])]
        for variant, row in zip(raw, rows, strict=True):
            differences = sum(a != b for a, b in zip(row[3], credits, strict=True))
            if differences:
                mismatches[variant].update(partitions=1, steps=differences)
        steps += len(credits)
        partitions += 1
    for variant, mismatch in mismatches.items():
        require(mismatch == record[variant]["mismatches"] and
                (partitions, steps) == (record[variant]["partitions"], record[variant]["steps"]),
                (variant, "independent recomputation"))
    return {"partitions_per_variant": partitions, "steps_per_variant": steps, "mismatches": mismatches}


def ledger_check(read):
    """Replay two ordered commands from the archived T51 receipt grid."""
    folder = f"{RT01}/T51-OVERLAPPING-WRITERS-01"
    record = json.loads(read(f"{folder}/evidence.json"))
    archive = gzip.decompress(read(f"{folder}/observations.json.gz"))
    require(source.digest(archive) == record["observation_grid_sha256"], "T51 archived grid")
    rows = json.loads(archive)
    keys = set()
    outcomes = Counter()
    for left, right, x, y, first, observed in rows:
        key = left, right, x, y, first
        require(key not in keys, "unique T51 observation")
        keys.add(key)
        # Express both signed transfers as a positive debit and a positive credit.
        order = ("X", "Y") if first == "X" else ("Y", "X")
        balances = [left, right]
        expected = []
        for revision, name in enumerate(order, 1):
            transfer = {"X": x, "Y": y}[name]
            debit, credit = ((0, 1) if transfer > 0 else (1, 0))
            amount = abs(transfer)
            if balances[debit] < amount:
                verdict = "Insufficient"
            elif balances[credit] + amount > 5:
                verdict = "Full"
            else:
                verdict = "Posted"
                balances[debit] -= amount
                balances[credit] += amount
            expected.append([name, verdict, *balances, revision])
        require(expected == observed, (key, "T51 signed transition replay"))
        outcomes[f"{observed[0][1]} then {observed[1][1]}"] += 1
    moves = (*range(-4, 0), *range(1, 5))
    require(keys == set(product(range(6), range(6), moves, moves, ("X", "Y"))), "T51 full finite grid")
    require(len(keys) == record["histories"] and outcomes == record["outcomes"], "T51 receipt totals")
    return {"histories": len(keys), "receipts": 2 * len(keys), "outcomes": outcomes}


def result_policy(read):
    """Replay the exact historical and checkpoint Scenario 102 source tests."""
    old = "b808c3a8f984bbc5c175ecf45d61e0e8db7a00bb"
    observations = {}
    files = ("rt03_feasibility_outcomes.py", "test_rt03_feasibility_outcomes.py")
    snapshots = []
    with tempfile.TemporaryDirectory() as temporary:
        for revision in (old, PIN):
            payload = []
            for name in files:
                content = read(f"research/PROTOTYPES/RT-04-01/{name}", revision)
                (Path(temporary) / name).write_bytes(content)
                payload.append(source.digest(content))
            snapshots.append(payload)
            process = subprocess.run(
                [sys.executable, "-B", "-m", "unittest", "test_rt03_feasibility_outcomes"],
                cwd=temporary, capture_output=True, text=True, check=True,
            )
            require("Ran 8 tests" in process.stderr and process.stderr.rstrip().endswith("OK"),
                    (revision, "Scenario 102 archived policy replay"))
            observations[revision] = {"passing_tests": 8}
    repeated = sorted({(x, x) for x in (False, True)})
    nested = sorted({(x, x or y) for x, y in product((False, True), repeat=2)})
    def encode(vectors):
        return ["".join("T" if bit else "F" for bit in row) for row in vectors]

    return {"scenario_99_vectors": encode(repeated), "scenario_101_vectors": encode(nested),
            "scenario_102": observations, "scenario_102_source_blobs_match": snapshots[0] == snapshots[1]}


def historical_counts(read):
    """Verify the distinct candidate screens and the linked continuation pin."""
    earlier = json.loads(read(f"{RT00}/CURRENT-CORPUS-RELATIONSHIPS-01/evidence.json"))
    delta = json.loads(read(f"{RT00}/RELATIONSHIP-DELTA-01/evidence.json"))
    continuation = json.loads(read(f"{RT00}/RELATIONSHIP-CONTINUATION-01/evidence.json"))
    earlier_count = len({(item["first"], item["second"]) for item in earlier["candidates"]})
    first, second = (delta[key]["unique_pairs"] for key in ("base", "follow_up"))
    updates = continuation["delta"]
    additions = {(item["first"], item["second"]) for item in updates["added"]}
    require(delta["follow_up"]["revision"] == continuation["base"], "unchanged continuation baseline")
    require((earlier_count, first, second, len(additions), len(updates["removed"])) ==
            (535, 623, 683, 97, 0), "distinct nomination denominators")
    require(second + len(additions) == continuation["latest_candidate_count"] == 780 and
            len(continuation["reviewed"]) == 7, "continued candidate count and manual subset")
    return {"older_nomination_population": earlier_count, "delta_nomination_populations": [first, second],
            "continuation_new_candidates": len(additions), "continuation_candidates": second + len(additions),
            "continuation_manually_reviewed": len(continuation["reviewed"])}


def link_attribution(read):
    """Preserve the differing checkout and link totals instead of picking a run silently."""
    path = f"{RT00}/RT-00-E-GLOBAL-LINK-AND-ANCHOR-AUDIT-2026-11-21.md"
    report = read(path).decode()
    pins = {
        "header_256": "94f459d4facfde50ca0eae62d5b801e1d1f6ff96",
        "method_256": "9b780f67b3e4a33cee32e3e0c0200ea395be1848",
        "later_288": "1e20da507308bccdb5780ad4834e939d0f3bb8eb",
    }
    require(all(f"`{revision}`" in report for revision in pins.values()), "recorded link-audit pins")
    require(all(token in report for token in ("256 documents total", "2,891 |", "2,890 occurrences",
                                               "285 Markdown and 3 MDX", "3,142 link occurrences")),
            "recorded link-audit populations")
    return {"reported_checkouts": pins, "reported_document_totals": [253 + 3, 285 + 3],
            "differing_link_totals_for_256": [2891, 2890], "latest_reported_link_total": 3142,
            "original_run_attribution": "conflicting report fields; raw run was not replayed"}


def main():
    tracked = {}
    cache = {}

    def read(path, revision=PIN):
        """Stream each exact Git object once and retain its digest and address."""
        key = (path, revision)
        if key not in cache:
            cache[key] = source.read(path, tracked, revision)
        return cache[key]

    selected, occurrences, populations = queue(read)
    review = bind_review(selected, occurrences, read)
    strength = Counter(item["disposition"] for item in review.values())
    output = {
        "schema": "llmlang.rt00.strong-cue-queue-closure.v1", "reviewed_checkpoint": PIN,
        "original_checkpoint": source.BASE, "python": platform.python_version(),
        "git": source.git("--version").decode().strip(), "populations": populations,
        "review_tsv_sha256": source.digest((HERE / "review.tsv").read_bytes()),
        "disposition_counts": strength, "dispositions": review,
        "selected_rechecks": {"t16": refund_check(read), "t51": ledger_check(read),
                              "scenario_paths": result_policy(read), "rt00e_link_archive": link_attribution(read),
                              "historical_counts": historical_counts(read)},
        "exact_inputs": tracked,
    }
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
