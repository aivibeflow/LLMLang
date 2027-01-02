"""Recompute fixed-seed mutation and repair observations from run receipts."""
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path
import sys


def project(evidence):
    columns = {}
    for seed, paths in sorted(evidence["seeds"].items()):
        withheld = paths["withheld-exact"]
        disclosed = paths["disclosed-exact"]
        weak = paths["disclosed-weak"]
        for branch in paths.values():
            assert branch["events"][2] == {"checkpoint": "first-complete", "revision": 1}
            assert branch["events"][3]["tool"] == "verify_workspace"
        assert withheld["first_complete"] == disclosed["first_complete"]
        assert withheld["actor_delivery"] == "withheld" and withheld["repair_calls"] == {}
        assert disclosed["first_complete"]["canonical_body_sha256"] == weak["first_complete"]["canonical_body_sha256"]
        assert disclosed["first_complete"]["contract"] != weak["first_complete"]["contract"]
        for exact in (withheld, disclosed):
            assert exact["initial_publication"] == "VerificationFailed"
            assert exact["organizer_initial_verification"]["status"] == "REJECTED"
        assert weak["initial_publication"] == "committed" and weak["organizer_initial_verification"]["ok"]
        assert weak["repair_calls"] == {}
        initial = weak["native"]["helper"]
        assert initial["total"] == 80002 and initial["failures"] > 0
        exact_native = disclosed["native"]["helper"]
        assert exact_native["total"] == initial["total"] and exact_native["failures"] == 0
        assert disclosed["final_verification"]["ok"]
        assert disclosed["final_draft"]["contract"] == disclosed["first_complete"]["contract"]
        assert disclosed["final_draft"]["interface"] == disclosed["first_complete"]["interface"]
        assert disclosed["final_draft"]["revision"] == disclosed["first_complete"]["revision"] + 1
        events = disclosed["events"]
        repair_at = next(i for i, event in enumerate(events) if event.get("expected_revision") == 2)
        repair_events = [events[repair_at - 1], *events[repair_at:]]
        assert dict(Counter(event["tool"] for event in repair_events)) == disclosed["repair_calls"]
        assert all(branch["native"]["public_examples_projected"]["failures"] == 0 for branch in (weak, disclosed))
        assert weak["native"]["witnesses"]
        columns[seed] = {"exact_rejections": 2, "weak_escapes": 1, "inconclusive_attempts": 0,
                         "confirmed_repairs": 1, "weak_mismatches": initial["failures"],
                         "previously_passing_inputs": initial["total"] - initial["failures"],
                         "repaired_mismatches": exact_native["failures"],
                         "repair_tool_actions": sum(disclosed["repair_calls"].values()),
                         "native_counterexamples": weak["native"]["witnesses"]}
    retained = evidence["binding_only_control"]
    assert retained["rebound_verification"]["status"] == "REJECTED"
    assert retained["rebound_verification"]["counterexamples"] == retained["organizer_initial_verification"]["counterexamples"]
    return {"pin": evidence["baseline"], "binary": evidence["server_sha256"], "seeds": columns,
            "retained_body_rejection": retained["rebound_verification"]["counterexamples"]}


def without_per_run_publication_ids(receipt):
    normalized = deepcopy(receipt)
    for seed in normalized["seeds"].values():
        for branch in seed.values():
            if "final_snapshot" in branch:
                del branch["final_snapshot"]
                del branch["native"]["artifact_sha256"]
    return normalized


if __name__ == "__main__":
    raw_archived, *raw_replays = [json.loads(Path(path).read_bytes()) for path in sys.argv[1:]]
    archived = project(raw_archived)
    for replay in raw_replays:
        assert project(replay) == archived
        assert without_per_run_publication_ids(replay) == without_per_run_publication_ids(raw_archived)
    print(json.dumps(archived, indent=2, sort_keys=True))
