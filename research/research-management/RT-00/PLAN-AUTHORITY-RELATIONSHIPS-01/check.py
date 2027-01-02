#!/usr/bin/env python3
"""Adjudicate a frozen decision-facing tranche without rescanning corpus prose."""

import argparse
from collections import Counter, defaultdict
import gzip
from hashlib import sha256
from itertools import permutations
import json
from pathlib import Path
import re
import subprocess

PIN = "e0e1dfb32d147ccb9d9ada361a08d8c8d3f6783c"
BASE = "c85c8a892d035670601ee456259013083dc5a555"
HISTORICAL = "0e9dd963980a72d04b5975213c0091c1cef2157c"
RT00 = "research/research-management/RT-00"
FORMAL = "research/formal-verification"
RT33 = f"{FORMAL}/RT-33"
RT10 = "research/runtime-and-systems/RT-10"
QUEUE = Path(__file__).resolve().parent.parent / "SUPERSESSION-CONTRADICTION-01"
GROUPS = {50: "vcg_scope", 105: "certificate_formats", 361: "memory_evidence",
          476: "publication_layers", 608: "kernel_scope"}
STRONG = {"conflict", "replacement"}


def require(condition, detail):
    """Refuse an inconsistent endpoint, artifact, or review disposition."""
    if not condition:
        raise SystemExit(f"Plan-authority evidence mismatch: {detail}")


def digest(data):
    """Identify bytes independently of Git path or filename."""
    return sha256(data).hexdigest()


def git(*args):
    """Read exact pinned Git objects."""
    return subprocess.check_output(["git", *args])


def read(path, tracked, revision=PIN):
    """Record the address and exact bytes of each replayed endpoint."""
    address = f"{revision}:{path}"
    content = git("show", address)
    tracked[address] = {"sha256": digest(content), "bytes": len(content),
                        "blob": git("rev-parse", address).decode().strip()}
    return content


def queue_selection(tracked):
    """Select every pending strong pair nominated by the five named source blocks."""
    pair_bytes = (QUEUE / "pairs.jsonl").read_bytes()
    occurrence_bytes = (QUEUE / "occurrences.jsonl").read_bytes()
    occurrences = {r["id"]: r for r in map(json.loads, occurrence_bytes.splitlines())}
    for index in GROUPS:
        row = occurrences[index]
        lines = read(row["source"], tracked, BASE).decode().splitlines()
        start, end = row["lines"]
        require(digest("\n".join(lines[start - 1:end]).encode()) == row["raw_block_sha256"],
                (index, "base cue source"))
    pending = []
    for line in pair_bytes.splitlines():
        row = json.loads(line)
        if row["state"] == "pending" and STRONG.intersection(row["cues"]):
            pending.append(row)
    selected = defaultdict(list)
    for row in pending:
        evidence_ids = {index for seq in row["occurrences_by_signal"].values() for index in seq}
        for index in evidence_ids & GROUPS.keys():
            selected[GROUPS[index]].append(row["paths"])
    counts = {key: len(rows) for key, rows in selected.items()}
    require(len(pending) == 138 and set(counts.values()) == {3, 4, 7, 9} and sum(counts.values()) == 26,
            "complete selected queue and denominator")
    require(len({tuple(pair) for rows in selected.values() for pair in rows}) == 26, "disjoint cohort")
    return selected, {"base_checkpoint": BASE, "pairs_sha256": digest(pair_bytes),
                      "occurrences_sha256": digest(occurrence_bytes), "strong_pending_before": len(pending),
                      "reviewed": 26, "strong_unreviewed_after": len(pending) - 26,
                      "cohort_by_group": counts, "source_occurrences": GROUPS}


def bind_review(selected, tracked):
    """Bind each group-level judgment to every endpoint and its exact source statements."""
    reviewed = {}
    manual = json.loads(Path(__file__).with_name("review.json").read_bytes())
    require(manual.keys() == selected.keys(), "all selected groups responded")
    for group, item in manual.items():
        pairs = selected[group]
        endpoints = {path for pair in pairs for path in pair}
        require(endpoints <= item["exact_source_markers"].keys(), (group, "unreviewed endpoint"))
        numbers = {}
        for path, excerpt in item["exact_source_markers"].items():
            text = read(path, tracked).decode()
            require(text.count(excerpt) == 1, (group, path, excerpt))
            numbers[path] = text[:text.index(excerpt)].count("\n") + 1
        special = {tuple(row["paths"]): row for row in item["pair_specific"]}
        require(special.keys() <= {tuple(pair) for pair in pairs}, (group, "exception within selected group"))
        reviewed[group] = {
            **item, "pairs": [special.get(tuple(pair), {"paths": pair, "classification": item["classification"]})
                              for pair in pairs], "marker_lines": numbers,
        }
    return reviewed


def publication(tracked):
    """Check current feature authority and the historical four-blob receipt."""
    feature_text = read("FEATURE-REGISTRY.md", tracked).decode()
    expected = {
        "F-PORT-002": "Accepted", "F-REQ-004": "Candidate", "F-REQ-005": "Candidate",
        "F-REQ-006": "Candidate", "F-SPG-010": "Proposed", "F-GIT-004": "Proposed", "F-GIT-005": "Candidate",
    }
    status = {}
    for row in feature_text.splitlines():
        fields = row.strip("|").split("|")
        if len(fields) > 3 and fields[0].strip() in expected:
            status[fields[0].strip()] = fields[3].strip()
    require(status == expected, "accepted component identity versus candidate publication and runtime requirements")
    old = {
        "draft/ARCHITECTURE-DECISIONS.md": "c1cdc4c6c2aafbcb6dadb144d3355cd90a1e96eb",
        "FEATURE-REGISTRY.md": "0dd98ff90f7e55009c85a21ac4721a1f2c2590fa",
        "research/toolchain-and-collaboration/RT-20/STRUCTURE-CONTRACTS-AND-ATOMIC-COMMIT-VERIFICATION.md":
            "924b502aed4a2ffa975202ecf950e69662dfada1",
        "research/toolchain-and-collaboration/RT-23/RT-23-SINGLE-INSTANCE-TOOLCHAIN-AND-INCREMENTAL-MULTI-WORKTREE.md":
            "4122d7a0249be54399fe9995329e3a49caca5cce",
    }
    for path, expected_hash in old.items():
        read(path, tracked, HISTORICAL)
        require(tracked[f"{HISTORICAL}:{path}"]["blob"] == expected_hash, path)
    changed = {path: expected_hash != tracked[f"{PIN}:{path}"]["blob"] for path, expected_hash in old.items()}
    require(sum(changed.values()) == 3, "historical source drift")
    transfer_states = [(7, 3), (6, 3), (6, 4)]
    merge_states = [(1, 0), (0, 1), (1, 1)]
    transfer = [sum(state) == 10 for state in transfer_states]
    merge = [sum(state) <= 1 for state in merge_states]
    require(transfer == [True, False, True] and merge == [True, True, False], "distinct invariant counterexamples")
    return {"current_feature_status": status, "source_changed_since_prior_review": changed,
            "transfer_sum_invariant": transfer, "merge_invariant": merge}


def certificates(tracked):
    """Join exact query cores and published proof/checker records across the matched reports."""
    abase = f"{RT33}/ALETHE-CERTIFICATE-SCOPE-01"
    cbase = f"{RT33}/CPC-SCALAR-CLOSURE-01"
    a = json.loads(read(f"{abase}/evidence.json", tracked))
    c = json.loads(read(f"{cbase}/evidence.json", tracked))
    azip = read(f"{abase}/proofs.json.gz", tracked)
    czip = read(f"{cbase}/proofs.json.gz", tracked)
    require(digest(azip) == a["artifact_archive_sha256"] and digest(czip) == c["proof_archive_sha256"],
            "exact certificate archive bytes")
    ap = json.loads(gzip.decompress(azip))
    cp = json.loads(gzip.decompress(czip))
    summary = Counter()
    cpc_hashes = {}
    successful_holey_processes = 0
    for name, case in a["cases"].items():
        query = ap[f"{name}.smt2"].encode()
        require(digest(query) == case["problem_sha256"] and query.endswith(b"(check-sat)\n(exit)\n"),
                (name, "exact Alethe input"))
        core = query[:-len(b"(exit)\n")]
        require(digest(core) == case["wire_sha256"], (name, "common core"))
        for mode, result in case["exports"].items():
            proof = ap[f"{name}.{mode}.alethe"].encode()
            require(digest(proof) == result["proof_sha256"] and not result["strictly_checked"], (name, mode))
            summary[result["checker_status"]] += 1
            successful_holey_processes += result["checker_status"] == "holey" and result["checker_exit"] == 0
        for mode in ("dsl", "no-trust"):
            key = f"{mode}-{name.replace('.', '-')}"
            result = cp[key]
            require(result["query"] == name and result["wire"].encode() == core and result["wire"].encode() != query,
                    (name, mode, "same satisfiability input, distinct transport bytes"))
            proof_digest = digest(result["proof"].encode())
            require(proof_digest == c["results"][key]["proof_sha256"] and
                    c["results"][key]["status"] == "checked-runtime", (name, mode, "preserved checker scope"))
            cpc_hashes[key] = proof_digest
        name_suffix = name.replace(".", "-")
        require(cpc_hashes[f"dsl-{name_suffix}"] == cpc_hashes[f"no-trust-{name_suffix}"],
                (name, "identical CPC proof across these producer modes"))
    require(len(a["cases"]) == 12 and len(cp) == len(cpc_hashes) == 24 and
            summary == {"holey": 30, "invalid": 18} and successful_holey_processes == 30,
            "full selected certificate cohorts")
    controls = c["negative_controls"]
    require(len(controls) == 7 and controls["swap_query"]["status"] ==
            controls["swap_assumption_order"]["status"] == "ordered-assumptions-mismatch", "admission refusal controls")
    return {"matched_query_cores": 12, "exact_whole_transport_matches": 0,
            "alethe_checker_records": summary, "holey_while_exit_zero": successful_holey_processes,
            "cpc_checked_runtime_records": len(cpc_hashes),
            "cpc_refusal_records": len(controls)}


def interleavings(actors):
    """Enumerate bounded two-step histories that preserve each participant's program order."""
    for order in permutations(range(actors * 2)):
        if all(order.index(i) < order.index(i + 1) for i in range(0, actors * 2, 2)):
            yield order


def executions(tracked):
    """Recompute store-buffering total order and per-profile native receipt denominators."""
    location = ("store-x", "load-y", "store-y", "load-x")
    observed = {}
    for order in interleavings(2):
        x = y = 0
        result = [None, None]
        for step in order:
            if step == 0:
                x = 1
            elif step == 2:
                y = 1
            elif step == 1:
                result[0] = y
            else:
                result[1] = x
        observed[tuple(location[step] for step in order)] = result
    base = f"{RT10}/ATOMIC-STORE-BUFFERING-01"
    archived = json.loads(read(f"{base}/evidence.json", tracked))
    expected = {tuple(row["order"]): row["loads"] for row in archived["total_order_witnesses"]}
    require(len(observed) == 6 and observed == expected and [0, 0] not in observed.values(), "six total orders")
    batches = {}
    for filename, expected_zeros in (("native-counts.json", (15, 7, 0)),
                                      ("native-recheck.json", (32, 26, 0))):
        rows = json.loads(read(f"{base}/{filename}", tracked))
        counts = defaultdict(lambda: [0, 0])
        for row in rows:
            counts[row["profile"]][0] += row["counts"][0]
            counts[row["profile"]][1] += sum(row["counts"])
        wanted = dict(zip(("relaxed", "release-acquire", "seq-cst"), [(x, 300000) for x in expected_zeros]))
        require({key: tuple(value) for key, value in counts.items()} == wanted and len(rows) == 18,
                ("archived native trials", filename, dict(counts)))
        batches[filename] = counts
    frame = json.loads(read(f"{FORMAL}/RT-07/DAFNY-CONCURRENT-FRAME-HISTORY-01/evidence.json", tracked))
    actual = defaultdict(set)
    for row in frame["histories"]:
        actors = row["actors"]
        actual[(actors, row["base"])].add(tuple(row["events"]))
    for actors in (2, 3):
        orders = set(interleavings(actors))
        for base_value in frame["base_values"]:
            require(actual[(actors, base_value)] == orders, ("all frame history schedules", actors, base_value))
    totals = defaultdict(Counter)
    for row in frame["histories"]:
        for route, record in row["routes"].items():
            totals[route]["histories"] += 1
            totals[route]["linearizable"] += record["serial_witness"] is not None
            totals[route]["wrong_final_count"] += record["state"] != row["base"] + row["actors"]
    require(totals == {"split": {"histories": 480, "linearizable": 40, "wrong_final_count": 440},
                       "rmw": {"histories": 480, "linearizable": 480, "wrong_final_count": 0}},
            "shared-call histories are a different observation class")
    return {"total_order_count": len(observed), "total_order_values": sorted(set(map(tuple, observed.values()))),
            "native_batches": batches, "scripted_frame_histories": totals}


def check():
    """Bind the selected relationships and evidence without walking the entire corpus."""
    tracked = {}
    selected, selection = queue_selection(tracked)
    reviewed = bind_review(selected, tracked)
    plan = read("PLAN.md", tracked).decode()
    statuses = {int(number): mark for mark, number in re.findall(r"(?m)^- \[([ x])\] VCG-(\d\d):", plan)}
    require(statuses == dict.fromkeys(range(1, 10), "x") | {10: " "}, "fragment studies versus migration")
    return {"schema": "llmlang.rt00.plan-authority-relationships.v1", "checkpoint": PIN,
            "queue": selection, "review": reviewed, "publication_check": publication(tracked),
            "paired_format_check": certificates(tracked), "memory_evidence_check": executions(tracked),
            "initial_vcg_work_packages_checked_in_plan": sum(mark == "x" for mark in statuses.values()),
            "production_migration_checked_in_plan": statuses[10] == "x", "inputs": tracked}


def main():
    """Emit deterministic evidence or compare it with the archived receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", type=Path)
    args = parser.parse_args()
    rendered = json.dumps(check(), ensure_ascii=False, indent=2, sort_keys=True) + "\n"
    if args.verify:
        require(rendered == args.verify.read_text(encoding="utf-8"), "archived evidence bytes")
    else:
        print(rendered, end="")


if __name__ == "__main__":
    main()
