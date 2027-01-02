"""Tabulate the observed transcript without performing new trial operations."""
import json
from collections import Counter
from pathlib import Path

here = Path(__file__).resolve().parent / "receipt"
raw = json.loads((here / "raw.json").read_bytes())
rows = []
for threshold, log in enumerate(raw["logs"], 1):
    votes = Counter(event[-1] for event in log if event[0] == "vote")
    print("quorum", threshold, "votes", dict(votes))
    phases = {}
    for event in log:
        if event[0] in ("vote", "revoke"):
            continue
        phase, name, claim, requested, result = event
        published = result["published"] is not None
        rows.append((threshold, phase, result["closed"], result["allowed"], published))
        phases.setdefault(phase, []).append([
            result["local"] == "server-verified", result["closed"], result["allowed"],
            requested, published, len(result["history"]),
            sum(r["active"] for r in result["history"].values())])
    print("phase | local | closed | allowed | requested | published | retained | active")
    for phase, cells in phases.items():
        print(phase, *map(sum, zip(*cells)), sep=" | ")
    print("decisions", sum(map(len, phases.values())))
    print("requests", sum(c[3] for cells in phases.values() for c in cells))
    print("successful requests", sum(c[4] for cells in phases.values() for c in cells))
counts = Counter(rows)
if (here / "counts.json").stat().st_size:
    assert json.loads((here / "counts.json").read_bytes()) == [
        list(k) + [counts[k]] for k in sorted(counts)]
print("phase seconds", {stage: json.loads((here / (stage + ".json")).read_bytes())["seconds"]
                        for stage in ("build", "collect", "audit")})
