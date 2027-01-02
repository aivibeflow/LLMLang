"""Check the exact caller selections and native lifecycle observations."""
import json
from pathlib import Path
import sys


summaries = []
for filename in sys.argv[1:]:
    data = json.loads(Path(filename).read_text())
    assert all(x["code"] == "ValidationFailed" and
               "directly return its owned region parameter" in x["message"]
               for x in data["refusals"].values())
    assert set(data["refusals"]) == {"alias", "delegated"}
    first, second = data["consumers"]
    assert first["canonicalBody"] == second["canonicalBody"]
    assert first["proposal"] != second["proposal"]
    assert set(first["callees"]) - {first["proposal"]} == set(second["callees"]) - {second["proposal"]}
    summary = []
    for amount, consumer in zip((2, 3), data["consumers"], strict=True):
        values = []
        for drift in (0, 1):
            old = 9
            debit, credit = old - amount, 4 + amount + drift
            admitted = credit >= 7 and debit + credit == 13
            values.append(old + 16*admitted + (32*debit + 512*credit + 8192*debit if admitted else 0))
        assert set(consumer["observations"]) == {"0", "3"}
        for result in consumer["observations"].values():
            assert result["values"] == values and result["build_status"] == "unchecked"
        summary.append({"proposal": amount, "encoded_results_by_drift": values})
    summaries.append(summary)
assert summaries and all(row == summaries[0] for row in summaries)
print(json.dumps({"replays": len(summaries), "native_calls_per_replay": 8,
                  "cases": summaries, "generalized_forwarding_refusals_per_replay": 2}, indent=2))
