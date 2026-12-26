"""Recompute denominators and compare complete audited projections across seeds."""
from collections import Counter
import json
from pathlib import Path

here = Path(__file__).resolve().parent
a, b = [json.loads((here / f"audit-{seed}.json").read_bytes()) for seed in (37, 91)]
assert a["imports"] == b["imports"]
rows = a["paired"]
assert rows.keys() == b["paired"].keys()
changed = set()
for key, row in rows.items():
    other = b["paired"][key]
    if row != other:
        assert {field for field in row if row[field] != other[field]} == {"obligations"}
        changed.add(key)
assert changed == {"portable-base", "portable-switch", "concurrency-base", "concurrency-switch", "concurrency-relaxed"}
print("Per seed", len(rows), "pairs", len({key.split("-")[0] for key in rows}), "families")
print(Counter(row["status"] for row in rows.values()))
print("Warm, fresh, repeat", [sum(x) for x in zip(*(row["counts"] for row in rows.values()))])
print("Verdict hits", sum(row["hits"] for row in rows.values()))
print("Imports", a["imports"])
print("Different obligation inventories", sorted(changed))
