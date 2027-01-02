"""Independently classify finite rebind observations and the exact timed-out prefix."""
import argparse
import gzip
import json
from pathlib import Path

PRIORS = "research/language-design/RT-03/PARSED-OWNERSHIP-CLEANUP-01/raw-37.json"
MODES = (0, 1, 2, 5, 6, 7)


def events(value):
    return [int(line) for line in bytes.fromhex(value).splitlines()]


def equivalent_source(candidate, historical, fuel):
    for name, row in candidate["source"].items():
        if name == "budget_v2":
            assert fuel == 3
            assert row["implementation"] == historical["revised_budget"]["implementation"]
            continue
        if name == "legacy_entry":
            old = historical["stored_bodies"]["main"]
            assert row["implementation"] != old["implementation"]
        else:
            old = historical["stored_bodies"][name]
            assert row["implementation"] == old["implementation"]
        assert row["canonical_sha256"] == old["stored_body_sha256"]
    assert ("budget_v2" in candidate["source"]) == (fuel == 3)


def proof_gate(candidate, success):
    assert candidate["formal"] == "ASSUMPTIONS_RECORDED"
    boundaries = {row["primitive"]: row["status"] for row in candidate["primitive_boundaries"]}
    assert len(boundaries) == 9 and set(boundaries.values()) == {"ASSUMED"}
    assert "c_import" in boundaries
    assert candidate["status"] == ("TESTED_WITH_ASSUMPTIONS" if success else "REJECTED")
    assert candidate["process_status"] == ("PASSED" if success else "FAILED")
    assert candidate["commit"] == ("published" if success else "VerificationFailed")
    assert set(candidate["images"]) == {"verify", "commit"}
    images = list(candidate["images"].values())
    assert len({image["rust_source_sha256"] for image in images}) == 1
    assert all(image["optimize"] == [] and len(image["sha256"]) == 64 for image in images)


def predicate_identity(candidate, row, mode):
    assert row["implementation_hash"] == candidate["selected_impl"]
    assert row["contract_hash"] == candidate["contract"] and row["contract_role"] == "provided"
    assert row["case"]["id"] == f"cleanup-mode-{mode}"
    assert row["case"]["args"] == ["78"] * mode
    assert row["case"]["stdin"] == "" and row["case"]["stdout_sink"] == "capture"


def finite(candidate, actual, expected):
    outcomes = {}
    for row in candidate["process_cases"]:
        mode = int(row["case"]["id"].split("-")[-1])
        predicate_identity(candidate, row, mode)
        observed = row["observed"]
        oracle = actual[str(mode)]
        asks = expected[str(mode)]
        assert events(observed["stdout"]) == oracle["events"]
        assert events(row["case"]["stdout"]) == asks["events"]
        assert observed["exit"] == oracle["returncode"] and row["case"]["exit"] == asks["returncode"]
        if mode in (6, 7):
            assert b"attempt to add with overflow" in bytes.fromhex(observed["stderr"])
        else:
            assert observed["stderr"] == ""
        passing = observed["exit"] == asks["returncode"] and oracle["events"] == asks["events"]
        assert row["status"] == ("PASSED" if passing else "FAILED")
        outcomes[mode] = {"status": row["status"], "exit": observed["exit"], "events": oracle["events"]}
    assert set(outcomes) == set(MODES)
    misses = [mode for mode in MODES if outcomes[mode]["status"] == "FAILED"]
    assert {entry["evidence"]["case"]["id"] for entry in candidate["failures"]} == {
        f"cleanup-mode-{mode}" for mode in misses}
    return {"outcomes": outcomes, "mismatches": misses}


def timed(candidate, actual, divergent, fuel):
    row, = candidate["process_cases"]
    predicate_identity(candidate, row, 8)
    assert row["status"] == "TIMEOUT" and row["observed"] == {"status": "TIMEOUT"}
    failure, = candidate["failures"]
    assert failure["evidence"]["observed"] == row["observed"]
    past = actual["1"]["events"] + actual["2"]["events"]
    stage = 191 if fuel == 2 else 190
    expected = past + [stage] + divergent["events"]
    assert row["case"]["exit"] == 0 and row["case"]["stderr"] == ""
    assert events(row["case"]["stdout"]) == expected + [204, 40]
    for image in candidate["images"].values():
        prefix = image["prefix"]
        assert prefix["status"] == "TIMEOUT" and prefix["stderr"] == "" and prefix["seconds"] == 1
        assert events(prefix["stdout"]) == expected
    assert expected[-1] == 104 and 204 not in expected
    steps = expected.count(81)
    assert steps == fuel
    return {"stock_process_result": row["observed"], "monitored_prefix": expected,
            "last_reached_cleanup_marker": expected[-1], "authored_work_steps": steps}


def check(raw, historical):
    decoded = json.loads(gzip.decompress(raw.read_bytes()))
    exact = decoded["matrix"]
    previous = {"2": historical["initial"]["observations"], "3": historical["revised"]["observations"]}
    result = {}
    for selection, candidate in exact.items():
        starting, claim = selection.split("-")
        fuel = int(starting)
        equivalent_source(candidate, historical, fuel)
        success = starting == claim
        proof_gate(candidate, success)
        actual = previous[starting]
        if claim == "timeout":
            result[selection] = timed(candidate, actual, previous["2"]["3"], fuel)
        else:
            result[selection] = finite(candidate, actual, previous[claim])
            assert result[selection]["mismatches"] == ([] if success else [2, 7])
    sources = {key: case["images"]["verify"]["rust_source_sha256"] for key, case in exact.items()}
    assert sources["3-2"] == sources["3-3"]
    assert sources["2-2"] != sources["3-3"]
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("receipts", type=Path, nargs=2)
    args = parser.parse_args()
    historical = json.loads((args.checkout / PRIORS).read_text())
    first, second = [check(path, historical) for path in args.receipts]
    assert first == second
    print(json.dumps(first, sort_keys=True, indent=2))
