"""Recompute the descriptive totals without starting the daemon or a solver."""
from collections import Counter
import gzip
import hashlib
import json
from pathlib import Path

root = Path(__file__).resolve().parent / "evidence"
raw = root / "raw.jsonl.gz"
print("capture", hashlib.sha256(raw.read_bytes()).hexdigest())
with gzip.open(raw) as source:
    events = [json.loads(line) for line in source]
print("events", len(events))
totals, calls, outcomes = Counter(), Counter(), Counter()
group = "setup"
for event in events:
    if "case" in event:
        group = event["case"]
    if "method" in event:
        key = "capabilities" if event["method"] == "tools/list" else group
        totals[key] += event["ns"]
        calls[key] += 1
    if "result" in event:
        outcomes[group, event["result"]["status"]] += 1
for key in calls:
    print(key, calls[key], totals[key])
print("RPCs", sum(calls.values()), sum(totals.values()))
print(outcomes)
for phase in ("build", "collector", "audit"):
    receipt = json.loads((root / (phase + ".json")).read_text())
    print(phase, receipt["exit"], receipt["elapsed_ns"])
audit = [json.loads(line) for line in (root / "audit.stdout").read_text().splitlines()]
print("fresh solvers", [(r["subject"], r["exit"], r["stdout"].strip(), r["ns"])
                        for r in audit if "solver" in r])
print(audit[-1])
