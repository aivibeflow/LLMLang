"""Bind the residual language-design review and recompute two cited claims."""

from collections import Counter, defaultdict
import csv
import gzip
from hashlib import sha256
from itertools import accumulate, product
import json
from pathlib import Path, PurePosixPath
import subprocess

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
RT00 = "research/research-management/RT-00"
RT01 = "research/language-design/RT-01"
QUEUE = "c85c8a892d035670601ee456259013083dc5a555"
LEDGERS = "075f2166ff03b72d52c67579c9cfebe703611913"
BASE = PROTOCOL["baseline"]


def read(path, revision=BASE):
    """Read the immutable blob of a published input."""
    return subprocess.check_output(["git", "show", f"{revision}:{path}"])


def digest(data):
    """Identify raw input bytes."""
    return sha256(data).hexdigest()


def endpoint(path):
    """Record original and applicability versions of a source."""
    original, current = read(path, QUEUE), read(path)
    return {"original": digest(original), "current": digest(current),
            "changed": original != current}, current.decode().splitlines()


def adjudication():
    """Reconstruct the disjoint queue and bind every manual source judgment."""
    queue_root = f"{RT00}/SUPERSESSION-CONTRADICTION-01"
    raw_rows = read(f"{queue_root}/pairs.jsonl", LEDGERS)
    raw_cues = read(f"{queue_root}/occurrences.jsonl", LEDGERS)
    raw_scenario = read(f"{RT00}/SCENARIO-ADJACENCY-01/evidence.json")
    raw_toolchain = read(f"{RT00}/TOOLCHAIN-ADJACENCY-01/evidence.json")
    scenario = json.loads(raw_scenario)
    toolchain = json.loads(raw_toolchain)["relations"]
    assert scenario["queue_checkpoint"] == QUEUE
    for name, data in (("pairs", raw_rows), ("occurrences", raw_cues)):
        anchor = f"{LEDGERS}:{queue_root}/{name}.jsonl"
        assert digest(data) == scenario["exact_inputs"][anchor]["sha256"]
    assert digest(raw_rows) == toolchain["queue_sha256"]
    assert digest(raw_cues) == toolchain["occurrences_sha256"]
    rows = list(map(json.loads, raw_rows.splitlines()))
    pending = {ordinal for ordinal, row in enumerate(rows, 1)
               if row["state"] == "pending" and row["cues"] == ["adjacency"]}
    covered_scenarios = set(map(int, scenario["reviews"]))
    covered_toolchain = {int(row["ordinal"]) for row in toolchain["rows"]}
    assert len(rows) == 671 and len(pending) == 494
    assert len(covered_scenarios) == 83 and len(covered_toolchain) == 18
    assert not covered_scenarios & covered_toolchain
    prior = covered_scenarios | covered_toolchain
    assert prior <= pending
    outside = pending - prior
    assert sorted(outside) == toolchain["still_outside"]
    eligible = []
    for ordinal in sorted(outside):
        a, b = map(PurePosixPath, rows[ordinal - 1]["paths"])
        if a.parent == b.parent and str(a.parent.parent) == "research/language-design" and a.parent.name.startswith("RT-"):
            eligible.append(ordinal)
    selected = eligible[:24]
    with (HERE / "review.tsv").open(encoding="utf-8", newline="") as stream:
        judgments = list(csv.DictReader(stream, delimiter="\t"))
    assert [int(row["ordinal"]) for row in judgments] == selected
    occurrences = {row["id"]: row for row in map(json.loads, raw_cues.splitlines())}
    details, files = [], {}
    for verdict in judgments:
        row = rows[int(verdict["ordinal"]) - 1]
        paths = row["paths"]
        cues = []
        for cue_id in row["occurrences_by_signal"]["source_target"]:
            cue = occurrences[cue_id]
            source = cue["source"]
            assert source in paths and ([path for path in paths if path != source][0]
                                        in {target[0] for target in cue["targets"]})
            start, end = cue["lines"]
            text = "\n".join(read(source, QUEUE).decode().splitlines()[start - 1:end])
            assert digest(text.encode()) == cue["raw_block_sha256"]
            cues.append({"id": cue_id, "source": source, "lines": [start, end], "sha256": digest(text.encode())})
        assert cues
        markers = []
        for path, name in zip(paths, ("left_marker", "right_marker"), strict=True):
            if path not in files:
                files[path] = endpoint(path)
            _, lines = files[path]
            marker = verdict[name]
            matches = [n for n, line in enumerate(lines, 1) if line == marker]
            assert len(matches) == 1, (path, marker)
            markers.append({"path": path, "line": matches[0], "heading": marker})
        assert verdict["relation"] in {"complement", "refinement"}
        details.append({"ordinal": int(verdict["ordinal"]), "relation": verdict["relation"],
                        "affected_claim": verdict["affected_claim"], "limit": verdict["and_limit"],
                        "endpoints": markers, "source_cues": cues})
    return {"frozen_queue": QUEUE, "ledger_commit": LEDGERS, "all_adjacency_only": len(pending),
            "input_digests": {"pairs": digest(raw_rows), "occurrences": digest(raw_cues),
                              "scenario": digest(raw_scenario), "toolchain": digest(raw_toolchain)},
            "reviewed_scenario": len(covered_scenarios), "reviewed_toolchain": len(covered_toolchain),
            "eligible": eligible, "retained_outside": sorted(outside - set(selected)),
            "reviewed": details, "relations": Counter(row["relation"] for row in details),
            "endpoints": {file: data for file, (data, _) in files.items()}}


def array_trace():
    """Independently distinguish a final sum from the first overflowing prefix."""
    path = f"{RT01}/T41-NATIVE-READ-ORDER-01/generated/trace.jsonl.gz"
    seed_path = f"{RT01}/T41-CHECKED-ARRAY-SUM-01/evidence.json"
    raw, seed = read(path), read(seed_path)
    alphabet = json.loads(seed)["alphabet"]
    fields = defaultdict(set)
    counts = Counter()
    lo, hi = -(1 << 63), (1 << 63) - 1
    false_final = set()
    for line in gzip.decompress(raw).splitlines():
        row = json.loads(line)
        values, field = tuple(row["input"]), row["field"]
        assert field not in fields[values]
        fields[values].add(field)
        sums = list(accumulate(values))
        failure = next((i for i, total in enumerate(sums) if total < lo or total > hi), None)
        overflow = failure is not None
        required = len(values) if failure is None else failure + 1
        total = (sums or [0])[-1]
        projected = {"tag": int(overflow), "index": failure or 0, "total": 0 if overflow else total}
        assert row["payload"] == projected[field]
        assert row["read_indices"] == list(range(required))
        counts["calls"] += 1
        counts["loads"] += required
        counts["instructions"] += len(row["instructions"])
        counts["skipped_positions"] += len(values) - required
        if overflow and lo <= total <= hi:
            false_final.add(values)
    all_small = {row for length in range(4) for row in product(alphabet, repeat=length)}
    assert all_small == {row for row in fields if len(row) <= 3}
    assert Counter(len(row) for row in fields if len(row) > 3) == {
        4: 7, 7: 7, 16: 7, 31: 7, 64: 7, 257: 7}
    assert all(seen == {"index", "tag", "total"} for seen in fields.values())
    assert (hi, 1, -1) in false_final and (lo, -1, 1) in false_final
    overflow_inputs = sum(any(n < lo or n > hi for n in accumulate(row)) for row in fields)
    assert overflow_inputs == 356
    assert len(fields) == 862 and counts == {"calls": 2586, "loads": 11181,
                                           "instructions": 197992, "skipped_positions": 3852}
    return {"trace": path, "trace_sha256": digest(raw), "alphabet_sha256": digest(seed),
            "inputs": len(fields), "overflow_inputs": overflow_inputs,
            "final_only_false_acceptances": len(false_final), "counts": counts,
            "counterexamples": [[hi, 1, -1], [lo, -1, 1]]}


def ledger_trace():
    """Recompute ordered receipts independently of the archived SQL and model."""
    path = f"{RT01}/T51-OVERLAPPING-WRITERS-01/observations.json.gz"
    raw = read(path)
    roster, counts = set(), Counter()
    for a, b, x, y, first, observed in json.loads(gzip.decompress(raw)):
        key = (a, b, x, y, first)
        assert key not in roster
        roster.add(key)
        expected = []
        for revision, client in enumerate((first, "Y" if first == "X" else "X"), 1):
            delta = x if client == "X" else y
            new = a - delta, b + delta
            if min(new) < 0:
                status = "Insufficient"
            elif max(new) > 5:
                status = "Full"
            else:
                a, b = new
                status = "Posted"
            expected.append([client, status, a, b, revision])
        assert expected == observed, key
        counts["/".join(receipt[1] for receipt in expected)] += 1
    moves = (*range(-4, 0), *range(1, 5))
    assert roster == set(product(range(6), range(6), moves, moves, ("X", "Y")))
    receipt = read(f"{RT01}/T51-OVERLAPPING-WRITERS-01/evidence.json")
    report = json.loads(receipt)
    archived = report["stale_control"]
    assert report["observation_grid_sha256"] == digest(gzip.decompress(raw))
    before = (0, 1)
    current = (1, 0)
    stale = (0, 1)
    assert archived["initial"]["initial"] == list(before)
    legal = archived["legal_stale_attempt"]
    assert (legal["a"], legal["b"], legal["rev"]) == (*current, 1)
    assert legal["ledger"] == [["Y", "Posted", *current, 1]]
    assert archived["stale_write"] == [[*stale, 2], [legal["ledger"][0], ["X", "Insufficient", *stale, 2]]]
    assert sum(stale) == sum(current) == sum(before) and stale != current
    return {"trace": path, "trace_sha256": digest(raw), "histories": len(roster),
            "receipt_pairs": counts, "original_receipt_sha256": digest(receipt),
            "conserved_stale_refusal_control": {
                "before_y": before, "after_y": current, "faulty_force_publish": stale,
                "preserved_sum": 1, "required_revision": 1}}


if __name__ == "__main__":
    print(json.dumps({"baseline": BASE, "protocol": digest((HERE / "protocol.json").read_bytes()),
                      "review": digest((HERE / "review.tsv").read_bytes()), "adjacency": adjudication(),
                      "t41": array_trace(), "t51": ledger_trace()}, indent=2, sort_keys=True))
