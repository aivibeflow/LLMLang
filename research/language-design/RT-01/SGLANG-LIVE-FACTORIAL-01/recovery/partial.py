"""Only compare slots whose four genuine backend replies were durably observed."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

import oracle

ARMS = ("independent/free", "fork/free", "independent/schema", "fork/schema")
PAIRS = (("independent/schema", "independent/free"), ("fork/schema", "fork/free"),
         ("fork/free", "independent/free"), ("fork/schema", "independent/schema"))
P = oracle.ROSTER
CASES = {c["id"]: c for c in P["heldout"]}


def record_line(item):
    case, arm, request, row = (item[k] for k in ("case", "arm", "request", "row"))
    assert case in CASES and arm in ARMS
    raw_prompt = request["text"]
    c = CASES[case]
    assert all(t in raw_prompt for t in (case, *c["task"]))
    slot, = [i for i, cue in enumerate(P["slots"])
             if raw_prompt.endswith(cue + "\n<|im_end|>\n<|im_start|>assistant\n")]
    params = request["sampling_params"]
    assert row["prompt_sha256"] == sha256(raw_prompt.encode()).hexdigest()
    assert row["budget"] == params["max_new_tokens"] == 72 and params["temperature"] == 0.
    assert bool(params.get("json_schema")) == arm.endswith("/schema")
    ids = row["generated_ids_including_eos"]
    assert 0 < len(ids) <= 72 and (len(ids) == 72 if row["stop"] == "length" else row["stop"] == "eos")
    assert 0 < row["prompt_tokens"] < 1024-72 and row["decode_ns"] > 0
    assert bytes.fromhex(row["reply_hex"]).decode("utf-8", errors="replace") == row["reply"]
    sample = oracle.check(case, row["reply"])
    return (case, slot, arm), {"request_without_schema": [raw_prompt, {k:v for k,v in params.items() if k!="json_schema"}],
                                "verdict": sample, "native_decode_ns":row["decode_ns"], "positions":len(ids)}


def audit(seed, journal, status_file):
    rows = {}
    for line in journal.read_text().splitlines() if journal.exists() else ():
        key, value = record_line(json.loads(line))
        assert key not in rows
        rows[key] = value
    worker = json.loads(status_file.read_bytes()) if status_file and status_file.exists() else None
    if worker is not None:
        assert worker["seed"] == seed and worker["completed_journal_rows"] == len(rows)
    observed = {a: Counter() for a in ARMS}
    matched = {}
    missing = {}
    for key, row in rows.items():
        totals = observed[key[2]]
        totals["completed"] += 1
        totals["native_decode_ns"] += row["native_decode_ns"]
        totals["positions"] += row["positions"]
    for case in CASES:
        assert oracle.controls(case)["accepted"] == "accepted"
        for slot in range(len(P["slots"])):
            absent = [arm for arm in ARMS if (case,slot,arm) not in rows]
            name = f"{case}/slot-{slot}"
            if absent:
                missing[name] = absent
                continue
            vals = {arm: rows[case,slot,arm] for arm in ARMS}
            projections = [v["request_without_schema"] for v in vals.values()]
            assert all(p == projections[0] for p in projections)
            verdicts = {a: v["verdict"] for a,v in vals.items()}
            matched[name] = {"verdicts": verdicts, "effect_counts": {
                f"{a} minus {b}": int(verdicts[a] == "accepted") - int(verdicts[b] == "accepted")
                for a,b in PAIRS}}
    return {"seed":seed, "worker_status":worker, "planned":24, "completed":len(rows),
            "unobserved_or_incomplete":24-len(rows), "collected_by_arm":observed,
            "complete_four_arm_slots":matched, "other_unmatched_slots":missing,
            "limits":"Decode spans only, not frontend/edit publication or full cost-per-accepted result."}


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("directory", type=Path)
    args = p.parse_args()
    directory = args.directory
    out = {str(seed):audit(seed,directory/f"heldout-{seed}.jsonl",directory/f"status-{seed}.json")
           for seed in (37,91)}
    print(json.dumps(out, sort_keys=True, indent=2))
