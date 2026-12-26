"""Recompute the matched matrix from the retained ordinary observations."""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
record = json.loads((HERE / "evidence.json").read_text())
cases = {}
for cell in record["cells"]:
    before = cell["active_before"]
    matches = [row for row in before["rows"]
               if row["axes"][0] in ("", "x86_64") and row["axes"][1] in ("", "linux")]
    greatest = max(sum(bool(axis) for axis in row["axes"]) for row in matches)
    winners = [row for row in matches if sum(bool(axis) for axis in row["axes"]) == greatest]
    assert winners == before["winners"]
    old_value = next(row["value"] for row in matches
                     if row["provider"] == record["cached_discovery"]["impl_hash"])
    policy = cell["policy"]
    if policy == "active-exhaustive":
        permits = len(winners) == 1 and winners[0]["value"] >= before["bound"]
    else:
        minimum = record["original"]["bound"] if policy == "retained-snapshot" else before["bound"]
        permits = old_value >= minimum
    assert permits == (cell["result"] == "published")
    if permits:
        assert cell["selected"] == cell["action"]["implementation"] == cell["published"]["winners"][0]["provider"]
        assert cell["verified_refinements"]
    assert cell["stale_authoring"]["code"] == "StaleRevision"
    rows = cases.setdefault(cell["case"], {})
    assert policy not in rows
    rows[policy] = cell["result"]

expected = {
    "unique": ["published", "published", "published"],
    "tie": ["held", "published", "published"],
    "incompatible": ["held", "published", "held"],
}
assert set(cases) == expected.keys()
for case, outcomes in cases.items():
    assert [outcomes[key] for key in ("active-exhaustive", "retained-snapshot", "candidate-only")] == expected[case]

negative, = (cell["deliberate_incompatible_authoring"] for cell in record["cells"]
             if "deliberate_incompatible_authoring" in cell)
assert negative["code"] == "VerificationFailed"
failure, = negative["failures"]
assert failure["evidence"]["model_outcome"] == failure["evidence"]["observed_outcome"] == {
    "error": None, "value": 42}
assert failure["implementation"] == record["cached_discovery"]["impl_hash"]
snapshots = []
for seed in (37, 91):
    receipt = json.loads((HERE / f"{seed}-snapshots.json").read_text())
    assert len(set(receipt.values())) == len(receipt) == 7
    snapshots.append(set(receipt))
assert snapshots[0] == snapshots[1]

print(json.dumps(cases, indent=2, sort_keys=True))
