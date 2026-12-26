"""Check CPU bracket accounting against unchanged managed-read observations."""
from collections import defaultdict
import json
from pathlib import Path
import runpy
import sys

HERE = Path(__file__).resolve().parent
ORIGINAL = runpy.run_path(str(HERE.parent / "MANAGED-MOVABLE-QUOTA-CANCEL-01" / "audit.py"))
ANCHORS = {
    "movable": {"A_NATIVE": "A_END", "B_NATIVE": "B_END", "A_CHECK": "A_DELIVERY", "B_CHECK": "B_DELIVERY"},
    "pinned": {"A_NATIVE": "A_END", "B_NATIVE": "B_END", "ACK_CHECK": "ACK", "B_CHECK": "B_DELIVERY"},
    "scope": {"REFUSAL": "OFFLOAD_UNAVAILABLE"},
}


def check_clocks(rows, events):
    seen = set()
    threads = defaultdict(list)
    measures = defaultdict(list)
    for item in rows:
        kind, arm, bracket, thread, start, end = item.split(",")
        start, end = int(start), int(end)
        assert kind == "CPU" and 0 <= start <= end
        assert (arm, bracket) not in seen
        seen.add((arm, bracket))
        anchor = events[arm][ANCHORS[arm][bracket]]
        assert thread == anchor["worker"]
        threads[arm, thread].append((start, end))
        measures["delegated_provider" if bracket.endswith("NATIVE") else "task_observation"].append(end - start)
    assert seen == {(arm, bracket) for arm, names in ANCHORS.items() for bracket in names}
    for intervals in threads.values():
        for first, later in zip(intervals, intervals[1:]):
            assert first[1] <= later[0]
    return measures


def negatives(rows, events):
    changed = list(rows)
    candidate = changed[0].split(",")
    candidate[3] = "ThreadId(999999)"
    changed[0] = ",".join(candidate)
    overlapping = list(rows)
    index = next(i for i, row in enumerate(rows) if row.startswith("CPU,movable,A_CHECK,"))
    later = next(i for i, row in enumerate(rows) if row.startswith("CPU,movable,B_CHECK,"))
    source = rows[index].split(",")
    target = rows[later].split(",")
    assert source[3] == target[3]
    target[-2] = str(int(source[-1]) - 1)
    overlapping[later] = ",".join(target)
    for altered in (changed, overlapping):
        try:
            check_clocks(altered, events)
        except AssertionError:
            pass
        else:
            raise AssertionError("contradictory CPU evidence admitted")


stats = defaultdict(list)
original = json.loads((HERE.parent / "MANAGED-MOVABLE-QUOTA-CANCEL-01" / "audit.json").read_text())["per_run"]
for filename in sys.argv[1:]:
    result = json.loads(Path(filename).read_text())
    assert result["instrumentation_baseline"] == (HERE / "baseline").read_text().strip()
    assert set(result["optimization"]) == {"0", "3"}
    for run in result["optimization"].values():
        trace = ORIGINAL["parse"](run["trace"])
        assert {arm: ORIGINAL["reconcile"](rows, arm) for arm, rows in trace.items()} == original
        data = check_clocks(run["clock_brackets"], trace)
        negatives(run["clock_brackets"], trace)
        for key, values in data.items():
            stats[key].extend(values)
print(json.dumps({"brackets": {key: {"count": len(values), "minimum_cpu_ns": min(values),
                                    "maximum_cpu_ns": max(values)} for key, values in stats.items()},
                  "replays":len(sys.argv)-1,"optimization_settings_per_replay":2,
                  "two_corruption_controls_rejected_in_each_setting":True}, indent=2, sort_keys=True))
