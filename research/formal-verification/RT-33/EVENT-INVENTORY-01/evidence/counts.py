"""Summarize archived observations only. No solver, daemon or audit invocation."""
from collections import Counter
import json
from pathlib import Path

here = Path(__file__).resolve().parent
rows = [json.loads(line) for line in (here/"raw.jsonl").read_text().splitlines()]


def outcome(row):
    if "failure" in row:
        return row["failure"]
    reply = row["reply"]
    if reply["isError"]:
        return json.loads(reply["content"][0]["text"])["code"]
    return "published" if row["published"] else "ok"


for phase in ("build", "collector", "audit"):
    print(phase, "exit", (here/(phase+".exit")).read_text().strip(),
          "seconds", (here/(phase+".seconds")).read_text().strip())
for field in ("case", "tool"):
    for name in dict.fromkeys(r[field] for r in rows):
        group = [r for r in rows if r[field] == name]
        print(name, len(group), sum(r["ns"] for r in group),
              dict(Counter(map(outcome, group))))
times = [r["ns"] for r in rows]
print("all", len(times), "ns", sum(times), "min", min(times), "max", max(times))
refused = [r for r in rows if r.get("reply", {}).get("isError")]
print("refused", len(refused), "ns", sum(r["ns"] for r in refused),
      "unchanged and unpublished", sum(r["before"] == r["after"] and
      not r["published"] for r in refused))
