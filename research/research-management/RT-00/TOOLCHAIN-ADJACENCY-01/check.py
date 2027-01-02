"""Check a scoped Toolchain adjacency tranche and independent evidence discriminators."""

from collections import Counter
import csv
import hashlib
from itertools import combinations, permutations, product
import json
from pathlib import Path, PurePosixPath
import platform
import subprocess

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["baseline"]
ROOT = "research/research-management/RT-00"
TOPIC = "research/toolchain-and-collaboration"
QUEUE = "c85c8a892d035670601ee456259013083dc5a555"
QUEUE_LEDGER = "075f2166ff03b72d52c67579c9cfebe703611913"


def digest(data):
    """Identify exact source or ledger bytes."""
    return hashlib.sha256(data).hexdigest()


def read(path, revision=PIN):
    """Read only the pinned Git object named by an evidence subject."""
    return subprocess.check_output(["git", "show", f"{revision}:{path}"])


def audited_edges():
    """Recreate the frozen denominator and bind all selected written judgments."""
    prior = json.loads(read(f"{ROOT}/SCENARIO-ADJACENCY-01/evidence.json"))
    assert prior["queue_checkpoint"] == QUEUE
    raw = read(f"{ROOT}/SUPERSESSION-CONTRADICTION-01/pairs.jsonl", QUEUE_LEDGER)
    rows = list(map(json.loads, raw.splitlines()))
    assert len(rows) == 671
    pending = {index for index, row in enumerate(rows, 1)
               if row["state"] == "pending" and row["cues"] == ["adjacency"]}
    reviewed = {int(index) for index in prior["reviews"]}
    residual = set(prior["population"]["adjacency_pairs_outside_cohort"])
    assert len(pending) == 494 and len(reviewed) == 83 and len(residual) == 411
    assert pending - reviewed == residual
    selected = {}
    for index in residual:
        row = rows[index - 1]
        a, b = map(PurePosixPath, row["paths"])
        if a.parent == b.parent and str(a.parent.parent) == TOPIC and a.parent.name.startswith("RT-"):
            selected[index] = row
    occurrence_bytes = read(f"{ROOT}/SUPERSESSION-CONTRADICTION-01/occurrences.jsonl", QUEUE_LEDGER)
    for filename, data in (("pairs.jsonl", raw), ("occurrences.jsonl", occurrence_bytes)):
        anchor = f"{QUEUE_LEDGER}:{ROOT}/SUPERSESSION-CONTRADICTION-01/{filename}"
        assert digest(data) == prior["exact_inputs"][anchor]["sha256"]
    occurrences = {item["id"]: item for item in map(json.loads, occurrence_bytes.splitlines())}
    with (HERE / "review.tsv").open() as stream:
        judgments = list(csv.DictReader(stream, delimiter="\t"))
    assert len(judgments) == len(selected)
    assert {int(item["ordinal"]) for item in judgments} == selected.keys()
    endpoints = {}
    edges = []
    for item in judgments:
        row = selected[int(item["ordinal"])]
        for path in row["paths"]:
            if path not in endpoints:
                old, current = read(path, QUEUE), read(path)
                assert old != b"" and current != b""
                heading = next(line for line in current.decode().splitlines() if line.startswith("# "))
                endpoints[path] = {"heading": heading[2:], "original": digest(old),
                                   "current": digest(current), "changed": old != current}
        cues = []
        for ident in row["occurrences_by_signal"]["source_target"]:
            source = occurrences[ident]
            file = source["source"]
            assert file in row["paths"]
            assert any(target[0] in row["paths"] and target[0] != file for target in source["targets"])
            start, end = source["lines"]
            exact = "\n".join(read(file, QUEUE).decode().splitlines()[start - 1:end]).encode()
            assert digest(exact) == source["raw_block_sha256"]
            cues.append({"id": ident, "path": file, "lines": [start, end], "sha256": digest(exact)})
        assert cues and item["relation"] in {"refinement", "complement", "provenance"}
        edges.append({**item, "paths": row["paths"], "cues": cues})
    return {"queue_sha256": digest(raw), "occurrences_sha256": digest(occurrence_bytes),
            "original_adjacency": len(pending), "earlier_scenario_adjacency": len(reviewed),
            "still_outside": sorted(residual - selected.keys()), "rows": edges, "endpoints": endpoints}


def edit_control():
    """Enumerate prefix equality independently using sets of true input tuples."""
    inputs = list(product((0, 1), repeat=3))
    schedules = list(permutations(range(3)))
    counts = Counter()
    for baseline in inputs:
        def changed(fields):
            return tuple(1 - bit if point in fields else bit for point, bit in enumerate(baseline))

        for wide in range(len(inputs) + 1):
            for group in combinations(inputs, wide):
                truth = frozenset(group)
                expected = baseline in truth
                stable = {frozenset(fields) for size in range(1, 4)
                          for fields in combinations(range(3), size)
                          if (changed(fields) in truth) == expected}
                counts["table_and_baseline_profiles"] += 1
                final_change = frozenset(range(3)) not in stable
                if all(frozenset((field,)) in stable for field in range(3)):
                    counts["single_edit_gate_admitted"] += 1
                    counts["single_edit_gate_false_final_admissions"] += final_change
                if all(frozenset(fields) in stable for size in (1, 2)
                       for fields in combinations(range(3), size)):
                    counts["pairwise_gate_admitted"] += 1
                    counts["pairwise_gate_false_final_admissions"] += final_change
                passes = sum(all(frozenset(order[:size]) in stable for size in (1, 2, 3))
                             for order in schedules)
                counts["ordered_schedules"] += len(schedules)
                counts["verified_schedule_preserves_every_prefix"] += passes
                counts["some_schedule_preserves_prefixes"] += passes > 0
                counts["every_schedule_preserves_prefixes"] += passes == len(schedules)
                counts["some_but_not_every_schedule_preserves_prefixes"] += 0 < passes < len(schedules)
    path = f"{TOPIC}/RT-11/THREE-EDIT-INTERFERENCE-01/evidence.json"
    raw = read(path)
    assert dict(counts) == json.loads(raw)["counts"]
    return {"path": path, "sha256": digest(raw), "counts": counts}


def action_control():
    """Recompute observed cache denominators from the two raw ledgers separately."""
    root = f"{TOPIC}/RT-11"
    timing = read(f"{root}/COMPILE-CACHE-TIMINGS-01/evidence.json")
    samples = json.loads(timing)["samples"]
    manifest = {}
    action_counts = {}
    for sample in samples:
        key = (sample["stage"], sample["trial"])
        manifest.setdefault(key, set()).add(sample["manifest_sha256"])
        key = (sample["method"], sample["stage"])
        action_counts.setdefault(key, set()).add(sample["compiler_invocations"])
    assert len(samples) == 105 and len(manifest) == 35 and all(len(row) == 1 for row in manifest.values())
    stages = ("cold", "warm", "local", "component", "broad")
    profiles = {method: [sorted(action_counts[(method, stage)]) for stage in stages]
                for method in ("clean", "incremental", "content")}
    assert profiles["clean"] == [[12]] * 5
    assert profiles["incremental"] == profiles["content"] == [[12], [0], [1], [4], [12]]

    mixed = read(f"{root}/MULTI-ACTION-HITS-01/evidence.json")
    phases = json.loads(mixed)["phases"]
    totals = Counter()
    hits = Counter()
    for phase in phases.values():
        exact, forced = phase["exact_payload"], phase["forced"]
        assert exact["artifacts"] == forced["artifacts"]
        for row in exact["rows"]:
            totals[row["kind"]] += 1
            hits[row["kind"]] += row["hit"]
    assert totals == {"compile": 28, "archive": 14, "link": 14, "verify": 14}
    assert hits == {"compile": 20, "archive": 9, "link": 9, "verify": 8}
    return {"timing_input": digest(timing), "timing_observations": len(samples),
            "compiled_counts": profiles, "stage_order": stages, "mixed_input": digest(mixed),
            "mixed_stages": len(phases), "mixed_action_counts": totals, "mixed_hits": hits}


if __name__ == "__main__":
    print(json.dumps({"baseline": PIN, "queue": QUEUE, "python": platform.python_version(),
                      "protocol": digest((HERE / "protocol.json").read_bytes()),
                      "review": digest((HERE / "review.tsv").read_bytes()),
                      "relations": audited_edges(), "three_edit_control": edit_control(),
                      "action_count_control": action_control()}, indent=2, sort_keys=True))
