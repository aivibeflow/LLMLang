"""Measure matched JSON and SQLite cases over the pinned native recovery fixture."""

import argparse
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
import json
import os
from pathlib import Path
import platform
from random import Random
from shutil import copytree
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from contextlib import contextmanager
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PARENT = HERE.parent / "PERSISTENT-MCP-WORKSPACE-RECOVERY-01"
BASELINE = "1f80e0fbeb075862c82a6f887099b363ade56b95"
ORDER_SEED = 1904
PAIRS = 5
STAGES = (
    "initial_start", "instrumented_pending_start", "recover_unpublished_start",
    "instrumented_published_start", "recover_published_start",
)
VOLATILE_FILES = {
    "package.json", "verification_runs.dump", "verification_runs.index.json", "verification_runs.json",
}


def load_parent():
    spec = spec_from_file_location("pinned_workspace_fixture", PARENT / "run.py")
    parent = module_from_spec(spec)
    spec.loader.exec_module(parent)
    return parent


def order():
    orientations = ["json"] * 3 + ["sqlite"] * 2
    Random(ORDER_SEED).shuffle(orientations)
    return [[first, "sqlite" if first == "json" else "json"] for first in orientations]


def normal_commit(parent, server, original_state, backend, api, token, winner, timings):
    # c3 calls this hook after the original daemon has shut down cleanly.
    assert not (original_state / "endpoint").exists()
    assert parent.read_catalog(original_state, backend, "pending") is None
    direct_state = original_state.with_name("uninterrupted")
    copytree(original_state, direct_state)
    expected = direct_state / "packages/fixture/2.0.0"
    assert not expected.exists()
    with parent.daemon(server, direct_state, backend, token) as (_, url):
        with parent.client(api, url, token) as session:
            pins = parent.observe_edits(session, winner, "2.0.0", 43)
            started = perf_counter_ns()
            answer = session.call("commit_workspace", parent.scope(winner))
            timings["uninterrupted_commit"] = perf_counter_ns() - started
            assert Path(answer["package_path"]) == expected
            selected = answer["snapshot_id"]
            assert selected in parent.read_catalog(direct_state, backend, "state")["snapshots"]
            assert parent.read_catalog(direct_state, backend, "pending") is None
            observation = parent.check_published(expected, selected, pins)
            inventory = parent.package_inventory(expected)
            assert len(inventory) == 47
    return {"inventory": inventory, "pins": pins, "call_edges": observation}


def measure(parent, server, observer, backend, directory, stable_oracle):
    timings = {}
    launches = []
    auth_probes = []
    direct = None
    original_daemon = parent.daemon
    original_interrupted = parent.interrupted
    original_unauthorized = parent.unauthorized_status

    @contextmanager
    def timed_daemon(server, state, backend, token, **fault):
        if state.name == "uninterrupted":
            with original_daemon(server, state, backend, token, **fault) as active:
                yield active
            return
        stage = STAGES[len(launches)]
        launches.append(stage)
        started = perf_counter_ns()
        with original_daemon(server, state, backend, token, **fault) as active:
            timings[stage] = perf_counter_ns() - started
            yield active

    def with_normal_control(server, state, backend, api, token, observer, point, winner, final):
        nonlocal direct
        if point == parent.AFTER_PENDING:
            assert direct is None
            direct = normal_commit(parent, server, state, backend, api, token, winner, timings)
        return original_interrupted(server, state, backend, api, token, observer, point, winner, final)

    def timed_refusal(url):
        name = ("auth_before", "auth_after")[len(auth_probes)]
        started = perf_counter_ns()
        result = original_unauthorized(url)
        timings[name] = perf_counter_ns() - started
        auth_probes.append(result)
        return result

    with patch.multiple(parent, daemon=timed_daemon, interrupted=with_normal_control,
                        unauthorized_status=timed_refusal):
        observed = parent.run_case(server, observer, directory, backend, "independent")

    assert tuple(launches) == STAGES and auth_probes == [401, 401]
    comparison = json.loads(json.dumps({key: observed[key] for key in stable_oracle}))
    assert comparison == stable_oracle, [key for key in comparison if comparison[key] != stable_oracle[key]]
    assert observed["external_destination_conflict"] == observed["competing_version_conflict"] == "Conflict"
    assert observed["stale_revision"] == "StaleRevision" and observed["committed_retry_conflict"] == "Conflict"
    assert len(timings) == 8 and all(value > 0 for value in timings.values())
    assert direct["pins"] == observed["winner_pins"]
    assert direct["call_edges"] == observed["new_package_edges"]
    late = observed["late"]["complete_staged_or_published_inventory"]
    clean = direct["inventory"]
    assert set(clean) == set(late)
    unequal = {path for path in clean if clean[path] != late[path]}
    assert unequal == VOLATILE_FILES, unequal

    return {
        "timing_ns": timings,
        "before_after_authorization_http_status": auth_probes,
        "process_exit_status": [observed[phase]["process_exit"] for phase in ("early", "late")],
        "early_defers_export": not observed["early"]["package_already_visible"],
        "late_recovers_already_exported": observed["late"]["package_already_visible"],
        "late_recovered_exact_bytes": observed["recovered_package_exact_bytes"],
        "ordinary_files": len(clean),
        "ordinary_files_equal_to_recovered": len(clean) - len(unequal),
        "time_bound_files": sorted(unequal),
        "normal_and_recovered_call_edges": direct["call_edges"],
        "expected_oracle_matched": True,
        "stale_edit": observed["stale_revision"],
        "competing_workspace": observed["competing_version_conflict"],
        "external_destination": observed["external_destination_conflict"],
    }


def profile(parent, server, cpu):
    source_paths = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    source = {path: parent.git(ROOT, "rev-parse", f"{BASELINE}:{path}") for path in source_paths}
    assert source == {path: parent.git(ROOT, "rev-parse", f"{parent.BUILD}:{path}")
                      for path in source_paths}
    solver_inputs = {name: parent.digest(Path(os.environ[name]).resolve(strict=True))
                     for name in ("BOOGIE", "Z3")}
    return {
        "source_git_ids": source,
        "solver_executable_sha256": solver_inputs,
        "server_sha256": parent.digest(server),
        "host": f"{platform.system()} {platform.release()} {platform.machine()}",
        "python": platform.python_version(),
        "git": parent.git(ROOT, "--version"),
        "cpu_affinity": [cpu],
        "cpu_quota": Path("/sys/fs/cgroup/cpu.max").read_text().strip(),
        "scratch_fs": subprocess.check_output(["stat", "-f", "-c", "%T", "/tmp"], text=True).strip(),
    }


def save(path, result):
    path.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    parent = load_parent()
    assert parent.digest(args.server) == parent.BINARY
    previous = json.loads((PARENT / "evidence.json").read_bytes())
    oracle = previous["shared_stable_observations"]
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    result = {
        "baseline": BASELINE, "source_fixture_build": parent.BUILD, "profile": profile(parent, args.server, cpu),
        "unit": "ns", "order_seed": ORDER_SEED, "expected_pairs": PAIRS,
        "cases": [], "failures": [],
        "oracle_sha256": sha256((PARENT / "evidence.json").read_bytes()).hexdigest(),
    }
    with TemporaryDirectory(prefix="llmlang-store-benchmark-") as temp:
        work = Path(temp)
        observer = work / "checkpoint.so"
        subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC",
                        "-o", str(observer), str(PARENT / "checkpoint.c"), "-ldl"], check=True)
        for pair, backends in enumerate([["sqlite", "json"], *order()]):
            for position, backend in enumerate(backends):
                cells = {"pair": pair, "position": position, "backend": backend, "warmup": pair == 0}
                with TemporaryDirectory(dir=work, prefix=f"{backend}-{pair}-") as directory:
                    try:
                        measured = measure(parent, args.server, observer, backend, Path(directory), oracle)
                    except Exception as err:
                        result["failures"].append(cells | {"error": type(err).__name__})
                        save(args.output, result)
                        raise
                result["cases"].append(cells | measured)
                save(args.output, result)


if __name__ == "__main__":
    assert __debug__
    main()
