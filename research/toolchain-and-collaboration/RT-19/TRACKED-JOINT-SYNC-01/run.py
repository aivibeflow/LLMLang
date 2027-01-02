"""Cross durable catalogs, normal frontends and exact tracked Git synchronization workers."""

import argparse
import asyncio
import importlib.metadata
import importlib.util
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import secrets
from shutil import copytree
import signal
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

BASE = "ee8451e2919dfa917ed6f3fb5e605456544cc9e3"
ROOT = Path("research/toolchain-and-collaboration/RT-19")
TRACKED = ROOT / "TRACKED-IMPORT-RESTART-01"
SYNC = ROOT / "TRACKED-PACKAGE-SYNC-COST-01"
ROUTES = ("http", "mcp-stdio")
STORES = ("json", "sqlite")
FIXTURES = (37, 91)


def load(checkout):
    """Read the actual unchanged prior worker and exact Toolchain import fixture."""
    def archived(path):
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])
        assert raw == (checkout / path).read_bytes(), path
        return raw

    pins = {}
    for directory, files in (
        (TRACKED, ("run.py", "bodies.json", "protocol.json", "evidence-37.json", "evidence-91.json")),
        (SYNC, ("check.py", "scope.md", "evidence.json")),
        (ROOT / "PERSISTENT-MCP-WORKSPACE-RECOVERY-01", ("run.py", "evidence.json")),
        (ROOT / "PERSISTENT-STORE-BENCHMARK-01", ("run.py", "evidence.json")),
        (Path("draft/build/server"), ("mcp_client.py", "tests/mcp_e2e.py")),
        (Path("draft"), ("adr/015-toolchain-server-semantic-api.md", "src/server/state_storage.rs")),
    ):
        for name in files:
            path = directory / name
            pins[str(path)] = sha256(archived(path)).hexdigest()
    modules = {}
    for name, path in (("tracked", TRACKED / "run.py"), ("sync", SYNC / "check.py")):
        spec = importlib.util.spec_from_file_location(name, checkout / path)
        loaded = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(loaded)
        modules[name] = loaded
    prior = modules["tracked"]
    assert importlib.metadata.version("mcp") == prior.PROTOCOL["mcp_sdk"]
    server_source = prior.PROTOCOL["server_build_revision"]
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", server_source, BASE, "--",
                                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    return prior, modules["sync"], pins


def digest(data):
    """Bind JSON observations without relying on physical SQLite or JSON encoding."""
    return sha256(json.dumps(data, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def authorization(prior, address, invalid):
    """Record two independent ordinary authorization failures without credentials."""
    rows = {}
    for role, token in (("missing", None), ("unaccepted", invalid)):
        headers = {"Content-Type": "application/json", "Accept": "application/json"}
        if token:
            headers["Authorization"] = f"Bearer {token}"
        start = perf_counter_ns()
        status, _, _ = prior.http_post(address, headers, {"method": "tools/list", "jsonrpc": "2.0", "id": 1})
        elapsed = perf_counter_ns() - start
        assert status == 401
        rows[role] = {"status": status, "elapsed_ns": elapsed}
    return rows


def state_row(prior, path, store):
    """Compare the actual persisted catalog and the absence of a production pending record."""
    state = prior.read_catalog(path, store, "state")
    assert state is not None and prior.read_catalog(path, store, "pending") is None
    primary = path / ("state.json" if store == "json" else "state.sqlite3")
    assert stat.S_IMODE(primary.stat().st_mode) == 0o600
    return state, {"snapshots": len(state["snapshots"]), "workspaces": len(state["workspaces"]),
                   "content_sha256": digest(state), "file_bytes": primary.stat().st_size,
                   "pending_record": False, "file_mode": "0600"}


def refs(tracked, repo):
    """Observe all local refs independently of the predecessor and receipt worker."""
    rows = tracked.GIT(repo, "for-each-ref", "--format=%(refname) %(objectname)")
    return dict(line.split(" ", 1) for line in rows.splitlines() if line)


def worktree(tracked, repo, commit, truth):
    """Check filesystem and independently observed Git tree without repeated blob subprocesses."""
    assert tracked.GIT(repo, "rev-parse", "HEAD") == commit
    assert tracked.GIT(repo, "write-tree") == truth["tree"]
    assert tracked.GIT(repo, "status", "--porcelain", "--untracked-files=all") == ""
    for name, item in truth["files"].items():
        path = repo / name
        assert sha256(path.read_bytes()).hexdigest() == item["sha256"]
        assert f"{stat.S_IMODE(path.stat().st_mode):04o}" == item["mode"]
    return {"head": commit, "tree": truth["tree"], "files": len(truth["files"])}


def execute_sync(sync, repo, strategy, request, parent, target):
    """Time the unmodified published worker from process launch to exit."""
    env = os.environ | {"GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull}
    start = perf_counter_ns()
    process = subprocess.run([sys.executable, "-B", sync.__file__, "request", str(repo), strategy,
                              request, parent, target], env=env, capture_output=True, timeout=40)
    elapsed = perf_counter_ns() - start
    if request == "cut":
        assert (process.returncode, process.stdout, process.stderr) == (74, b"", b""), (
            strategy, request, process.returncode, process.stderr.decode(errors="replace").replace(str(repo), "$REPO"))
        return {"elapsed_ns": elapsed, "exit": 74, "reply_bytes": 0, "reply": None}
    assert process.returncode == 0 and not process.stderr
    return {"elapsed_ns": elapsed, "exit": 0, "reply_bytes": len(process.stdout),
            "reply": json.loads(process.stdout)}


async def both(tracked, client, edited, sibling, new_ids, old_imports, bodies):
    """Read the two exact original workspaces under maintained independent SPG oracles."""
    return {
        "edited": await tracked.workspace(client, edited, new_ids, bodies["local_edit"]["canonicalBody"], 1, "3.0.0"),
        "sibling": await tracked.workspace(client, sibling, old_imports["consumer"]["spg"]["ids"],
                                            bodies["consumer_old"]["canonicalBody"], 0, "1.0.0"),
    }


async def imports(tracked, client, repo, releases, phase, bodies):
    """Time two ordinary imports and their exact Git and SPG observations together."""
    start = perf_counter_ns()
    data = await tracked.snapshots(client, repo, releases[phase], phase, bodies)
    return data, perf_counter_ns() - start


async def cell(tracked, sync, server, scratch, fixture, route, store, strategy, case):
    """Exercise a whole authorized workspace/ref history with a separate final-state oracle."""
    bodies, releases, shared_repo, old_git, fresh_git, competitor = fixture
    old, target = (old_git["head"], fresh_git["head"])
    repo = scratch / "tracked"
    copytree(shared_repo, repo)
    initial_tree = worktree(tracked, repo, old, old_git)
    starting_head = competitor if case == "stale" else old
    tracked.GIT(repo, "update-ref", sync.BRANCH, starting_head)
    initial_refs = refs(tracked, repo)
    assert sync.RECEIPT not in initial_refs
    state = scratch / "persistent"
    old_token, restarted_token, clean_token, unrelated = [secrets.token_urlsafe(32) for _ in range(4)]
    timings, auth, processes = {}, {}, []
    initial_mode = "cut" if case in sync.INTERRUPTED else "publish"
    start = perf_counter_ns()
    with tracked.prior.daemon(server, state, store, old_token) as (proc, address):
        timings["initial_ready_ns"] = perf_counter_ns() - start
        processes.append(proc.pid)
        auth["initial"] = authorization(tracked.prior, address, unrelated)
        async with tracked.endpoint(route, address, old_token) as client:
            old_imports, edited, sibling, new_ids, request = await tracked.phase_before(client, repo, releases, bodies)
            initial = await both(tracked, client, edited, sibling, new_ids, old_imports, bodies)
        state_before, persisted_before = state_row(tracked.prior, state, store)
        launch = execute_sync(sync, repo, strategy, initial_mode, old, target)
        after_action = refs(tracked, repo)
        expected = initial_refs | ({sync.BRANCH: target} if case != "stale" else {})
        if case != "stale" and strategy == "branch_and_receipt":
            expected[sync.RECEIPT] = target
        assert after_action == expected
        assert worktree(tracked, repo, old, old_git) == initial_tree
        if initial_mode == "cut":
            proc.kill()
            daemon_exit = proc.wait(timeout=10)
            assert daemon_exit == -signal.SIGKILL
        else:
            assert launch["reply"]["disposition"] == ("refused" if case == "stale" else "published"), (case, strategy, launch)
            if case == "stale":
                assert launch["reply"]["git_exit"] == 128
            daemon_exit = "clean-stop"

    if case == "interrupted_then_advanced":
        start = perf_counter_ns()
        tracked.GIT(repo, "update-ref", sync.BRANCH, competitor, target)
        timings["competing_ref_write_ns"] = perf_counter_ns() - start
    current = competitor if case in ("stale", "interrupted_then_advanced") else target
    current_phase = "old" if current == competitor else "fresh"
    current_expected = old_git if current_phase == "old" else fresh_git
    assert refs(tracked, repo) == after_action | {sync.BRANCH: current}
    start = perf_counter_ns()
    tracked.GIT(repo, "checkout", "--detach", "-q", current)
    timings["external_checkout_ns"] = perf_counter_ns() - start
    current_tree = worktree(tracked, repo, current, current_expected)
    refs_before_recovery = refs(tracked, repo)
    lookup = execute_sync(sync, repo, strategy, "recover", old, target)
    recovered = case not in ("stale", "interrupted_then_advanced") or (
        case == "interrupted_then_advanced" and strategy == "branch_and_receipt")
    assert lookup["reply"] == ({"disposition": "recovered", "commit": target} if recovered
                               else {"disposition": "unresolved", "commit": None})
    assert refs(tracked, repo) == refs_before_recovery
    target_repo = None
    if recovered and current != target:
        target_repo = scratch / "recovered_target"
        copytree(repo, target_repo)
        tracked.GIT(target_repo, "checkout", "--detach", "-q", target)
        worktree(tracked, target_repo, target, fresh_git)

    start = perf_counter_ns()
    with tracked.prior.daemon(server, state, store, restarted_token) as (proc, address):
        timings["restart_ready_ns"] = perf_counter_ns() - start
        processes.append(proc.pid)
        immediate, persisted_reopened = state_row(tracked.prior, state, store)
        assert immediate == state_before
        auth["restarted"] = authorization(tracked.prior, address, old_token)
        async with tracked.endpoint(route, address, restarted_token) as client:
            start = perf_counter_ns()
            retained = await both(tracked, client, edited, sibling, new_ids, old_imports, bodies)
            timings["retained_workspace_read_ns"] = perf_counter_ns() - start
            assert retained == initial
            start = perf_counter_ns()
            stale = await client.call("apply_change_set", {**request, "idempotency_key": "stale-joint-ref"}, succeeds=False)
            timings["authorized_stale_edit_ns"] = perf_counter_ns() - start
            assert stale == {"code": "StaleRevision", "message": "current revision is 1"}
            current_data, timings["current_import_ns"] = await imports(tracked, client, repo, releases, current_phase, bodies)
            selected_data = current_data if recovered else None
            if target_repo:
                selected_data, timings["receipt_selected_import_ns"] = await imports(tracked, client, target_repo, releases, "fresh", bodies)
            if current_phase == "old" and not recovered:
                missing = await client.call("inspect_spg", {"snapshot_id": releases["fresh"]["consumer"]["snapshot"]}, succeeds=False)
                assert missing["code"] == "MissingReference"
            assert await both(tracked, client, edited, sibling, new_ids, old_imports, bodies) == initial
    after, persisted_after = state_row(tracked.prior, state, store)
    assert after["workspaces"] == state_before["workspaces"]
    assert persisted_after["snapshots"] == (4 if recovered else 2)
    assert worktree(tracked, repo, current, current_expected) == current_tree

    clean = scratch / "clean"
    start = perf_counter_ns()
    with tracked.prior.daemon(server, clean, store, clean_token) as (proc, address):
        timings["clean_ready_ns"] = perf_counter_ns() - start
        processes.append(proc.pid)
        auth["clean"] = authorization(tracked.prior, address, restarted_token)
        async with tracked.endpoint(route, address, clean_token) as client:
            clean_current, timings["clean_current_import_ns"] = await imports(tracked, client, repo, releases, current_phase, bodies)
            assert clean_current == current_data
            if target_repo:
                clean_selected, timings["clean_receipt_import_ns"] = await imports(tracked, client, target_repo, releases, "fresh", bodies)
                assert clean_selected == selected_data
            no_workspace = await client.call("inspect_workspace", {"workspace_id": edited["workspace_id"]}, succeeds=False)
            assert no_workspace["code"] == "MissingReference"
            if current_phase == "old" and not recovered:
                absent = await client.call("inspect_spg", {"snapshot_id": releases["fresh"]["consumer"]["snapshot"]}, succeeds=False)
                assert absent["code"] == "MissingReference"
    _, fresh_catalog = state_row(tracked.prior, clean, store)
    assert fresh_catalog["workspaces"] == 0 and fresh_catalog["snapshots"] == (4 if target_repo else 2)
    assert len(set(processes)) == 3
    assert refs(tracked, repo) == refs_before_recovery
    assert worktree(tracked, repo, current, current_expected) == current_tree
    if target_repo:
        worktree(tracked, target_repo, target, fresh_git)
    return {
        "case": case, "route": route, "store": store, "strategy": strategy, "action": launch, "lookup": lookup,
        "refs_initial": initial_refs, "refs_after_action": after_action, "refs_final": refs_before_recovery,
        "daemon_stop": daemon_exit, "three_distinct_processes": True, "timings": timings, "authority": auth,
        "initial_tree": initial_tree, "actual_final_tree": current_tree, "separate_receipt_checkout": bool(target_repo),
        "catalog": {"initial": persisted_before, "restart": persisted_reopened, "final": persisted_after, "clean": fresh_catalog},
        "semantics": {"old": old_imports, "workspaces": initial, "stale": stale,
                      "current": current_data, "selected_target": selected_data, "clean_workspace_absent": "MissingReference"},
    }


async def all_cases(tracked, sync, server, root):
    """Balance four actual combinations within each fixed history, frontend and ref scenario."""
    output = {}
    for number in FIXTURES:
        with TemporaryDirectory(prefix=f"fixture-{number}-", dir=root) as folder:
            sample = Path(folder)
            bodies = tracked.BODIES[str(number)]
            token, releases = secrets.token_urlsafe(32), {}
            with tracked.prior.daemon(server, sample / "publisher", "sqlite", token) as (_, address):
                async with tracked.endpoint("http", address, token) as client:
                    for phase, version in tracked.VERSIONS.items():
                        releases[phase] = {
                            "dependency": await tracked.publish(client, "dependency", phase, bodies[f"dependency_{phase}"]),
                            "consumer": await tracked.publish(client, "consumer", phase, bodies[f"consumer_{phase}"], version),
                        }
            git = sample / "source_git"
            commits = tracked.create_git(git, releases)
            old = tracked.git_files(git)
            tracked.GIT(git, "checkout", "--detach", "-q", commits["fresh"])
            fresh = tracked.git_files(git)
            competitor = tracked.GIT(git, "commit-tree", old["tree"], "-p", fresh["head"], "-m", "Competing checkout of valid old releases")
            tracked.GIT(git, "update-ref", "refs/heads/competitor", competitor)
            assert tracked.GIT(git, "rev-parse", f"{competitor}^") == fresh["head"]
            assert tracked.GIT(git, "rev-parse", f"{competitor}^{{tree}}") == old["tree"]
            tracked.GIT(git, "checkout", "--detach", "-q", old["head"])
            rows = []
            for route_index, route in enumerate(ROUTES):
                for case_index, case in enumerate(sync.CASES):
                    reverse = (route_index + case_index + (number == 91)) % 2 == 1
                    stores = STORES[::-1] if reverse else STORES
                    strategies = sync.STRATEGIES[::-1] if reverse else sync.STRATEGIES
                    for store in stores:
                        for strategy in strategies:
                            with TemporaryDirectory(prefix="cell-", dir=sample) as scratch:
                                rows.append(await cell(tracked, sync, server, Path(scratch),
                                                       (bodies, releases, git, old, fresh, competitor),
                                                       route, store, strategy, case))
            output[number] = {"exact_old": old, "exact_fresh": fresh, "competing_commit": competitor, "cells": rows}
    return output


def main():
    """Run the named joint matrix with exact fixture, worker and server identity pins."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    tracked, sync, pins = load(args.checkout.resolve())
    assert tracked.prior.digest(args.server) == tracked.PROTOCOL["server_sha256"]
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    with TemporaryDirectory(prefix="rt19-joint-sync-") as scratch:
        collected = asyncio.run(all_cases(tracked, sync, args.server.resolve(), Path(scratch)))
    print(json.dumps({"baseline": BASE, "pins": pins, "fixtures": collected, "mcp_sdk": importlib.metadata.version("mcp"),
                      "git": tracked.GIT(args.checkout, "--version"), "python": platform.python_version(),
                      "kernel": platform.release(), "server_sha256": tracked.prior.digest(args.server),
                      "cpu": cpu}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
