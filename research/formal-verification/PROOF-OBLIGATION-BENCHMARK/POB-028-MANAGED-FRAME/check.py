"""Reconcile exact receipt subjects and independently enumerate their finite scope."""
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys


def i64_limits(rows):
    return {row["parameter"]: (row["minimum"], row["maximum"]) for row in rows}


def check_subject(variant, status, phase_counts):
    verification = variant["verification"]
    report = verification["report"]["report"]
    assert report["status"] == status
    evidence = report["managed_region_checks"]
    assert Counter((row["phase"], row["status"]) for row in evidence) == phase_counts
    for row in evidence:
        assert row["contract_hash"] == variant["pins"]["domain"]
        assert row["implementation_hash"] == variant["pins"]["probe"]
        assert row["struct_impl_hash"] == variant["pins"]["record"]
        assert row["check_boundary"] == "transaction_commit"
        assert row["role_mapping"] == {"target_slot": "target", "other_slot": "other"}
        assert i64_limits(row["input_ranges"]) == {"target_value": (0, 2), "other_value": (0, 2), "step": (1, 1)}
    return evidence


def check_receipt(ledger):
    baseline, mutant, overlap = [ledger["variants"][name] for name in ("reference", "mutation", "overlap")]
    assert baseline["declarations"] == mutant["declarations"] == overlap["declarations"]
    assert {key: value for key, value in baseline["pins"].items() if key != "probe"} == {
        key: value for key, value in mutant["pins"].items() if key != "probe"
    }
    baseline_body = baseline["operations"][0]["canonical_body"]
    mutant_body = mutant["operations"][0]["canonical_body"]
    changed_write = "draft.other.value = draft.other.value + request;"
    assert mutant_body.replace("                " + changed_write + "\n", "") == baseline_body
    alias_body = overlap["operations"][0]["canonical_body"]
    assert alias_body.replace('("other_slot", "target")', '("other_slot", "other")') == baseline_body

    common = {("admission", "VERIFIED"): 4}
    baseline_rows = check_subject(baseline, "VERIFIED", {
        **common, ("publication", "VERIFIED"): 6, ("arithmetic", "VERIFIED"): 1,
    })
    mutant_rows = check_subject(mutant, "REJECTED", {
        **common, ("publication", "VERIFIED"): 5, ("publication", "REJECTED"): 1,
        ("arithmetic", "VERIFIED"): 2,
    })
    for rows, targets in ((baseline_rows, ["target"]), (mutant_rows, ["target", "other"])):
        writes = sorted((row for row in rows if row["phase"] == "arithmetic"), key=lambda row: row["step"])
        assert [row["writes"] for row in writes] == [[[target, "value"]] for target in targets]
        assert [row["arithmetic"] for row in writes] == [
            {"operator": "add", "base": {"parameter": target + "_value"}, "parameter": "step"}
            for target in targets
        ]

    assert baseline["verification"]["failures"] == []
    packaged = baseline["published"]["run_obligations"]
    assert len(packaged) == 22
    assert set(baseline["verification"]["run_ids"]) <= {run["runId"] for run, _ in packaged}
    runs_per_obligation = Counter(run["obligationHash"] for run, _ in packaged)
    assert len(runs_per_obligation) == 11 and set(runs_per_obligation.values()) == {2}
    for run, obligation in packaged:
        assert run["status"] == "VERIFIED" and run["obligationHash"] == obligation["obligationHash"]
        assert obligation["kind"] == "structure_contract_check"
        assert obligation["callerImplHash"] == baseline["pins"]["probe"]
        assert obligation["structImplHash"] == baseline["pins"]["record"]

    failure, = mutant["verification"]["failures"]
    failed = failure["evidence"]
    failed_rules = [rule for rule in failure["contract"]["rules"] if rule["rule_hash"] == failed["rule_hash"]]
    frame, = failed_rules
    assert frame["kind"] == "transition"
    assert frame["predicate"] == {
        "op": "binary", "operator": "eq",
        "left": {"op": "field", "role": "other_slot", "path": ["value"], "state": "after"},
        "right": {"op": "field", "role": "other_slot", "path": ["value"], "state": "before"},
    }
    assert failed["phase"] == "publication" and failure["kind"] == "managed-publication-rejected"
    assert failure in mutant["commit_error"]["verification"]["failures"]
    assert mutant["commit_error"]["code"] == "VerificationFailed"
    assert overlap["authoring_error"] == {
        "code": "ValidationFailed", "message": "duplicate managed role or overlapping region members",
    }
    assert "verification" not in overlap and "published" not in overlap

    oracle = {(row["alias"], tuple(row["before"])): row for row in ledger["independent_oracle"]}
    assert len(oracle) == 18
    for target in range(3):
        for other in range(3):
            before = (target, other)
            # Invert the relation instead of reusing the fixture's forward operation:
            # the only admissible after target has one less equal to before target.
            after_target, = [candidate for candidate in range(4) if candidate - 1 == target]
            good, bad = oracle[(False, before)], oracle[(True, before)]
            assert good["expected"] == [after_target, other]
            assert good["mutated"] != good["expected"] and good["mutated"][0] == after_target
            assert good["mutated"][1] - 1 == other
            assert bad["expected"] is None and bad["mutated"] is None
    witness_before = tuple(failed["before"][key] for key in ("target.value", "other.value"))
    witness_after = [failed["after"][key] for key in ("target.value", "other.value")]
    assert failed["arguments"] == dict(zip(("target_value", "other_value", "step"), (*witness_before, 1)))
    assert witness_after == oracle[(False, witness_before)]["mutated"]
    assert witness_after != oracle[(False, witness_before)]["expected"]
    print("9 admitted reference pairs, 9 mutated oracle pairs, 9 alias exclusions")
    print("11 unique VERIFIED publication obligations, 22 historical verification runs")
    print(f"Frame witness {witness_before} -> {tuple(witness_after)}; alias role map refused in authoring")


if __name__ == "__main__":
    directory = Path(__file__).parent
    document = json.loads(Path(sys.argv[1]).read_text())
    assert document["protocol_sha256"] == hashlib.sha256((directory / "protocol.json").read_bytes()).hexdigest()
    check_receipt(document)
