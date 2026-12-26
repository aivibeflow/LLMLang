"""Post-collection breakdown. Retain failures even when strict global audit fails."""

from collections import Counter
import copy
from audit import verify
import json
from pathlib import Path

from audit import oracle, same
from inputs import roster

records = [json.loads(line) for line in Path(__file__).with_name("raw.jsonl").read_text().splitlines()]
expected = [(case, route, req) for case, req in roster()
            for route in (("cli", "typed", "interrupt") if case.endswith("/exact")
                          else ("cli", "typed"))]
if len(records) != len(expected):
    raise ValueError("incomplete roster")
summary = {}
cost = records[0]["capability"]["ns"]
for row, (case, route, req) in zip(records, expected):
    if not same([row["case"], row["route"], row["request"]], [case, route, req]):
        raise ValueError(case)
    data = summary.setdefault(route, dict(outcomes=Counter(), exits=Counter(), ns=0,
                                         mismatches=[], false_admissions=[]))
    raw = row["raw"]
    target = oracle(case, route, req)
    if not same(raw, target):
        data["mismatches"].append(case)
    if "failure" in raw:
        status = "execution failure"
    elif route == "cli":
        data["exits"][str(raw["exit"])] += 1
        status = json.loads(raw["stdout"])["status"]
    else:
        status = raw["response"]["status"]
    expected_status = (json.loads(target["stdout"]) if route == "cli" else target["response"])["status"]
    if status in ("sat", "unsat") and status != expected_status:
        data["false_admissions"].append(case)
    data["outcomes"][status] += 1
    data["ns"] += row["ns"]
    cost += row["ns"]
print(json.dumps(dict(routes=summary, probe_ns=records[0]["capability"]["ns"], total_ns=cost),
                 indent=2))

# Diagnostic only. Keep captured bytes intact. In a private copy, allow
# exactly one pre-identified field permutation and nothing else.
reference = copy.deepcopy(records)
for row in reference:
    if row["route"] != "cli":
        continue
    expected_raw = oracle(row["case"], "cli", row["request"])
    if same(row["raw"], expected_raw):
        continue
    actual = row["raw"]["stdout"]
    obj = json.loads(actual)
    if list(obj) != ["status", "key", "evidence", "canonical", "rows"] or actual != json.dumps(obj)+"\n":
        raise ValueError("different serialization")
    row["raw"]["stdout"] = json.dumps({k: obj[k] for k in
                                       ("status", "key", "canonical", "rows", "evidence")})+"\n"
revision = "82c7331e69ab06245d6ea362415fff75b025716b"
verify(reference, revision)
print("Post hoc field-order-only comparison passed")
changed = copy.deepcopy(reference)
changed[1]["raw"]["response"]["status"] = "sat"
wrong = copy.deepcopy(reference)
wrong[0]["request"]["subject"]["run_id"] = "f"*64
for name, altered in (("omission", reference[1:]), ("duplication", reference[:1]+reference),
                      ("reordering", reference[::-1]), ("changed verdict", changed),
                      ("wrong subject", wrong),
                      ("stale revision", [dict(reference[0], sha="0"*40)]+reference[1:])):
    try:
        verify(altered, revision)
    except ValueError:
        print("Rejected", name)
    else:
        raise ValueError(name)
