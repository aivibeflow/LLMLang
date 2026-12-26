"""Recompute selected c4 findings from all five registered receipt families."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCES = {}


def read(path):
    data = (ROOT / path).read_bytes()
    SOURCES[path] = sha256(data).hexdigest()
    return json.loads(data)


def main():
    artifact = read("F32-VERIFIER-ARTIFACT-REUSE-01/evidence.json")
    direct = artifact["direct"]["previews"]
    counts = {label: row["direct_checks"] for label, row in direct.items()}
    assert counts == {"fresh_A": 5, "isolated_A": 5, "isolated_B": 5, "repeat_A": 0, "repeat_B": 0,
                      "return_A": 0, "switch_B": 5}
    assert artifact["solver_artifacts"]["A"] != artifact["solver_artifacts"]["B"]
    restart = read("F32-VERIFIER-CATALOG-RESTART-01/evidence.json")
    restarts = {}
    for backend, obs in restart["observations"].items():
        matched = obs["matched_environment"]["rows"]
        restarts[backend] = {label: row["direct_checks"] for label, row in matched.items()}
        assert restarts[backend] == {"first_A": 5, "isolated_A": 5, "isolated_B": 5, "restart_A": 0,
                                     "restart_B": 5, "restart_B_repeat": 0, "restart_return_A": 0, "same_process_A": 0}
    seq = read("SEQUENCE-PIN-REUSE-01/grounded.json")
    grounded = {}
    for label, case in seq["outcomes"].items():
        verdicts = Counter(row["actual_query_result"] for row in case["finite_groundings"])
        assert all(row["actual_query_result"] == row["expected_query_result"] for row in case["finite_groundings"])
        grounded[label] = dict(verdicts)
    assert grounded == {"A": {"unsat": 42}, "B": {"unsat": 42}, "bad": {"sat": 20, "unsat": 22}}
    pair = read("SEQUENCE-PIN-REUSE-01/evidence-37.json")["experiment"]["rows"]
    cold, rebound, fresh = [pair[key]["runs"][0]["subject"] for key in ("A_cold", "B_rebound", "B_fresh")]
    assert rebound == fresh and cold["obligation_hash"] != fresh["obligation_hash"]
    assert cold["caller_required_contract_hash"] == fresh["caller_required_contract_hash"]
    assert pair["B_rebound"]["direct_z3_checks"] == 0 and pair["B_fresh"]["direct_z3_checks"] == 1

    record = read("RECORD-CLAIM-REUSE-01/evidence-37.json")
    observed_record = {}
    for key in ("A", "B", "wrong"):
        warm, new = (record[track][key] for track in ("edit_track", "fresh"))
        assert warm["first"]["status"] == new["first"]["status"]
        assert warm["first"]["z3_calls"] == new["first"]["z3_calls"] == 2
        observed_record[key] = {"status": warm["first"]["status"], "firstQueriesEach": 2,
                                "grounded": record["grounding"][key]}
    assert record["edit_track"]["A"]["ids"]["contract"] != record["edit_track"]["B"]["ids"]["contract"]

    f16 = read("F16-ZERO-CLAIM-BOUNDARY-01/audit-37.json")["cases"]
    inputs = {key: len(data["query_sha256"]) for key, data in f16.items()}
    assert inputs == {"broadened_public": 5, "lost_sign": 5, "reference": 5, "restricted": 5}
    assert all(f16[key]["excluding_negative_zero_in_failing_query"] == "unsat"
               for key in ("broadened_public", "lost_sign"))
    print(json.dumps({"receiptSha256": SOURCES, "r28ArtifactQueries": counts, "r30SequenceGrounded": grounded,
                      "r31Record": observed_record, "r32F16QueryCounts": inputs, "r33RestartQueries": restarts},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
