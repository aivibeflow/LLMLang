"""Summarize a single capture. Use the registered audit for correctness."""

from collections import Counter
import json
from pathlib import Path

here = Path(__file__).resolve().parent
rows = [json.loads(line) for line in (here / "raw.jsonl").read_text().splitlines()]
checks = [json.loads(line) for line in (here / "audit.txt").read_text().splitlines()
          if line.startswith("{")]
for route in ("setup", "commands", "wire"):
    group = [row for row in rows if row["route"] == route]
    jobs = [row for row in group if row["arguments"].get("action") == "start"]
    outcomes = Counter(row.get("reply", {}).get("structuredContent", {}).get("status", "no status")
                       for row in group)
    print(route, "calls", len(group), "jobs", len(jobs), "ns", sum(row["ns"] for row in group),
          "max_ns", max((row["ns"] for row in group), default=0),
          "outcomes", dict(sorted(outcomes.items())))
print("all calls", len(rows), "ns", sum(row["ns"] for row in rows))
print("Z3", len(checks), "ns", sum(row["ns"] for row in checks),
      dict(Counter(row["stdout"].strip() for row in checks)))
print("negative controls", sum(line.startswith("rejected ")
                               for line in (here / "audit.txt").read_text().splitlines()))
for phase in ("build", "collector", "audit"):
    print(phase, "exit", (here / (phase+".exit")).read_text().strip(), "wall_ns",
          (here / (phase+".ns")).read_text().strip())
