"""Audit bounded native branch effects and package continuity."""
import json
from pathlib import Path
import sys


summary = []
for path in sys.argv[1:]:
    evidence = json.loads(Path(path).read_text())
    gates = evidence["gates"]
    assert gates["unchanged_on_refusal"]
    assert gates["dependency_only"]["code"] == "ValidationFailed"
    assert gates["stale_commit"]["code"] == "StaleRevision"
    before = evidence["old_edge"]
    after = evidence["new_edge"]
    assert (before["exact_provider_version"], after["exact_provider_version"]) == ("1", "2")
    assert before["required"] == after["required"]
    assert before["exact_caller"] != after["exact_caller"]
    for phase, result in zip(("old", "new"), (before, after), strict=True):
        obligation = result["selected_obligation"]
        assert obligation["kind"] == "call_compatibility"
        assert obligation["callerImplHash"] == result["exact_caller"]
        assert obligation["callerRequiredContractHash"] == result["required"]
        assert obligation["calleeImplHash"] in result["resolved_resource_outgoing"]
        assert not result["call_run_statuses"]
        assert sorted(evidence[phase]) == ["0", "3"]
        for observation in evidence[phase].values():
            false_phase, true_phase = observation["markers"].split("T")
            assert false_phase == "F"
            assert true_phase == ("P" if phase == "new" else "")
            assert observation["exit"] == (23 if phase == "new" else 7)
    assert before["selected_obligation"]["calleeImplHash"] != after["selected_obligation"]["calleeImplHash"]
    assert evidence["preview_status"] == ["ASSUMPTIONS_RECORDED", "ASSUMPTIONS_RECORDED"]
    summary.append((evidence["entry_retained"],before["required"]))
assert summary and all(entry == summary[0] for entry in summary)
print(json.dumps({"replays": len(summary), "native_processes": 4 * len(summary),
                  "false_arms_without_provider_marker": 4 * len(summary),
                  "true_arms_with_new_provider_marker": 2 * len(summary),
                  "exact_binding_refusals": len(summary), "stale_commit_refusals": len(summary)}, indent=2))
