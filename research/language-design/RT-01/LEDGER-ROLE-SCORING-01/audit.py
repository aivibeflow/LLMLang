"""Recompute organizer scores from archived claims and witness observations."""
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
evidence = json.loads((HERE / "evidence.json").read_bytes())
roles = evidence["roles"]
all_witnesses = roles["T58-reference"]["witnesses"]
discrepancies = []
for name, row in all_witnesses.items():
    reference = row["reference"]
    actual = row["frozen"]
    if (actual["status"], actual["state"]) != (reference["status"], reference["state"]):
        discrepancies.append(name)
    if name in ("fail0", "fail1", "fail2"):
        assert reference["staged_before_rollback"] != reference["state"]
assert discrepancies == ["fail2"]
failed = all_witnesses["fail2"]
assert failed["reference"]["staged_before_rollback"] == failed["frozen"]["state"]
assert failed["frozen"]["state"]["balances"] == [3, 4, 8]
assert failed["reference"]["state"]["balances"] == [5, 2, 8]

for label, row in roles.items():
    assert row["receipt_mutation"] == "RefusedReceipt"
    assert row["witnesses"] == all_witnesses
    submitted = row["claims"]
    if label.startswith("T58"):
        exact = wrong = omitted = 0
        for name, result in all_witnesses.items():
            expected_status = result["reference"]["status"]
            expected_state = result["reference"]["state"]
            if name not in submitted["status"] and name not in submitted["frame"]:
                omitted += 1
            elif (submitted["status"][name], submitted["frame"][name]) == (expected_status, expected_state):
                exact += 1
            else:
                wrong += 1
        calculated = {"correct": exact, "wrong": wrong, "omitted": omitted,
                      "denominator": len(all_witnesses)}
    else:
        calculated = {}
        for category, target in (("clause", "clauses"), ("body", "body")):
            correct = missed = false_alarms = omitted = 0
            expected = row["audit_labels"][category]
            if category == "body":
                assert {name for name, faulty in expected.items() if faulty} == set(discrepancies)
            for name, expected_label in expected.items():
                if name not in submitted[category]:
                    omitted += 1
                    if expected_label:
                        missed += 1
                elif submitted[category][name] == expected_label:
                    correct += 1
                elif expected_label:
                    missed += 1
                else:
                    false_alarms += 1
            calculated[target] = {"correct": correct, "missed_defects": missed,
                                  "false_alarms": false_alarms, "omitted": omitted,
                                  "denominator": len(expected)}
    assert calculated == row["score"], label
    print(label, json.dumps(calculated, sort_keys=True))
