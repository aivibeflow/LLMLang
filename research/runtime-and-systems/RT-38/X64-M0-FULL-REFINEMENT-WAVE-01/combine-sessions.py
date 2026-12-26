#!/usr/bin/env python3
"""Combine attempt receipts without promoting imported theories to finished sessions."""
import json
import sys
from pathlib import Path

root = Path(sys.argv[1])
attempts = [(f"attempt-{i:02d}", json.loads((root / f"attempt-{i:02d}" / "receipt.json").read_text()))
            for i in (1, 2, 3)]
attempts.append(("attempt-04", json.loads((root / "receipt.json").read_text())))
local = list(attempts[-1][1]["source_declarations"])
rows = {}
for name in local:
    observations = {attempt: receipt["sessions"][name] for attempt, receipt in attempts}
    completed = [attempt for attempt, row in observations.items() if row["build_finishes"]]
    starts = [attempt for attempt, row in observations.items() if row["build_starts"]]
    theories = sorted({theory for row in observations.values() for theory in row["completed_theories"]})
    if completed:
        status = "finished"
    elif starts:
        status = "started without finish"
    elif theories:
        status = "imported theory processing"
    else:
        status = "no execution observed"
    rows[name] = {"status": status, "build_starts": starts, "build_finishes": completed,
                  "observed_completed_theories": theories}
summaries = {
    attempt: {"launcher_exit": receipt["launcher_exit"],
              "regression_execution_order": receipt["regression_execution_order"],
              "passed_regressions": sum(row["live"] == "passed" for row in receipt["regression"].values())}
    for attempt, receipt in attempts
}
print(json.dumps({"sessions": rows, "attempts": summaries}, indent=2, sort_keys=True))
