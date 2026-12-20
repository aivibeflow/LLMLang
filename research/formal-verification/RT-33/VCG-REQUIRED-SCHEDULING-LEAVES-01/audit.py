"""Independently check the observed scheduling fixture and proof boundaries."""

import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
CASES = ("local_semaphore", "serialized_executor", "pinned_fiber")
FIBER = {
    "task_fiber_yield", "task_run_fiber_pair_i64", "task_run_cancellable_fiber_pair_i64",
    "task_fiber_wait_cancel", "task_fiber_cancel_current", "task_fiber_wait_cancel_forced",
    "task_fiber_wait_completion_for", "task_fiber_sleep_for", "task_fiber_switch_worker",
    "task_fiber_return_worker", "task_run_movable_fiber_i64", "task_run_movable_fiber_with_peer_i64",
    "task_request_movable_fiber_cancel", "task_request_movable_fiber_cancel_after_return",
    "task_run_cancellable_movable_fiber_pair_i64",
}


def expected_aggregate_exits():
    """Derive diagnostic outcomes for the maintained combined application probes."""
    semaphore = []
    for cancel, released_before in ((True, False), (True, True), (False, True)):
        # Start with zero permits and transfer the one release once.
        received_by_waiter = released_before and not cancel
        received_by_competitor = cancel and not received_by_waiter
        assert int(received_by_waiter) + int(received_by_competitor) == 1
        semaphore.append([7 if received_by_waiter else None, 41])
    assert semaphore == [[None, 41], [None, 41], [7, 41]]
    max_count = 4294967295
    capacity = [max_count, max_count - 1, max_count]
    executor = []
    for cancel in (True, False):
        final_worker = 2 if cancel else 1
        owners = [1, 0, 2, 0, final_worker, 0]
        current = 0
        for owner in owners:
            assert (owner == 0) != (current == 0)
            current = owner
        assert current == 0
        executor.append({"result_pair": [None if cancel else 17, 29], "events": len(owners), "final_owner": current})
    return {"semaphore_pairs": semaphore, "closed_pair": [13, 23],
            "capacity_path": capacity, "serialized_executor": executor}


def evaluate(receipt):
    obs = receipt["observed"]
    scenario = obs["scenario"]
    finished = scenario["state"] == "passed"
    if not finished:
        assert receipt["case"] == "pinned_fiber" and scenario["error"] == "TimeoutExpired", scenario
        assert scenario.get("timed_out_tool", "rustc") == "rustc"
        assert 29 <= scenario.get("timeout_s", 30) <= 30
    if receipt["arm"] == "restricted":
        assert not any(receipt["managed_exec_attempts"].values())
    selected = receipt["case"]
    apps = [entry for entry in obs["native_runs"] if entry["build_call"] is not None]
    rust = [entry for entry in obs["native_runs"] if entry["build_call"] is None]
    assert [entry["exit"] for entry in apps] == [0, 0]
    assert [obs["build_calls"][entry["build_call"]]["optimize"] for entry in apps] == [False, True]
    assert all(obs["build_calls"][entry["build_call"]]["artifact"] for entry in apps)
    statuses = Counter(row["status"] for row in obs["proof_calls"] if row["status"] is not None)
    publications = sum(row["published"] for row in obs["proof_calls"])
    assert publications > 0
    if selected == "local_semaphore":
        refusal, = [row for row in obs["build_calls"] if row["error"]]
        assert refusal["error"] == "BuildFailed" and refusal["placement_diagnostic"] and not refusal["artifact"]
    if selected == "pinned_fiber":
        allowed = [("pinned-fiber-abi-0", 0)]
        if finished:
            allowed.append(("pinned-fiber-abi-3", 0))
        assert [(run["fixture"], run["exit"]) for run in rust] == allowed
        candidates = {entry[0].removeprefix("builtin__") for row in obs["proof_calls"]
                      for entry in row["primitive_boundaries"] if entry[1] == "ASSUMED" and entry[2]}
        assert FIBER <= candidates
    return {"maintenance_scenario_completed": finished, "publications": publications, "proof_status_counts": statuses,
            "primitive_assumptions": len({name for row in obs["proof_calls"]
                                           for name, status, _ in row["primitive_boundaries"] if status == "ASSUMED"}),
            "build_refusals": sum(bool(row["error"]) for row in obs["build_calls"]),
            "authoring_refusals": sum(bool(row["error"]) for row in obs["authoring"]),
            "generated_application_exits": len(apps), "extra_rust_runtime_suite_exits": len(rust),
            "application_artifact_statuses": [obs["build_calls"][entry["build_call"]]["verification_status"]
                                             for entry in apps],
            "direct_z3_checks_observed": sum(row["direct_z3_checks"] or 0 for row in obs["proof_calls"])}


def normalized(receipt):
    observed = receipt["observed"].copy()
    # Additional diagnostic fields were added after the original timeout.
    observed["scenario"] = {key: value for key, value in observed["scenario"].items()
                            if key in ("state", "error")}
    return observed


def pins(checkout):
    tracked = json.loads((HERE / "transitive-pins.json").read_bytes())
    baseline = json.loads((HERE / "protocol.json").read_bytes())["baseline"]
    for path, blob in tracked.items():
        git = ["git", "-C", checkout]
        actual = subprocess.check_output([*git, "rev-parse", f"{baseline}:{path}"], text=True).strip()
        assert actual == blob
        assert not subprocess.check_output([*git, "diff", baseline, "--", path])


def stable_prefix(receipt):
    observed = normalized(receipt)
    if receipt["case"] == "pinned_fiber":
        observed.pop("scenario")
        observed["native_runs"] = [entry for entry in observed["native_runs"]
                                   if entry["fixture"] != "pinned-fiber-abi-3"]
    return observed


def main(directory):
    summary = {}
    for case in CASES:
        arms = {}
        states = {}
        for arm in ("restricted", "managed"):
            a, b = [json.loads((directory / f"{case}-{arm}-{seed}.json").read_bytes()) for seed in (37, 91)]
            assert stable_prefix(a) == stable_prefix(b), (case, arm)
            states[arm] = [evaluate(report)["maintenance_scenario_completed"] for report in (a, b)]
            arms[arm] = stable_prefix(a), evaluate(a)
        assert arms["restricted"][0] == arms["managed"][0], case
        summary[case] = arms["restricted"][1] | {"completed_by_arm_and_seed": states}
    retries = {}
    for path in sorted(directory.glob("pinned_fiber-filtered-*.json")):
        report = json.loads(path.read_bytes())
        assert report["filtered_exec_trace"]
        retries[path.stem] = evaluate(report)
    untraced = directory / "pinned_fiber-untraced-restricted-37.json"
    isolated = json.loads(untraced.read_bytes())
    assert isolated["scenario"]["state"] == "passed" or isolated["scenario"]["timed_out_tool"] == "rustc"
    result = {"source_derived_expected_diagnostics": expected_aggregate_exits(),
              "matched_full_trace_results": summary, "run_count_full_trace": 12,
              "filtered_trace_followups": retries, "untraced_followup": isolated["scenario"]}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--checkout", type=Path, required=True)
    args = parser.parse_args()
    pins(args.checkout)
    main(args.directory)
