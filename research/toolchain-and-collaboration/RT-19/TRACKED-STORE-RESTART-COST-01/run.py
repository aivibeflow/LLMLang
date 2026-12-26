"""Measure paired JSON and SQLite catalogs on the same ordinary tracked import histories."""

import argparse
import asyncio
from contextlib import asynccontextmanager
from hashlib import sha256
import importlib.metadata
import importlib.util
import json
import os
from pathlib import Path
import platform
import secrets
from shutil import copytree
import sqlite3
import stat
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns

BASE = "1a8ac7405b947119760204c0754011e14e1f59dd"
ROOT = Path("research/toolchain-and-collaboration/RT-19")
TRACKED = ROOT / "TRACKED-IMPORT-RESTART-01"
ROUTES = ("http", "mcp-stdio")
STORES = ("json", "sqlite")
FIXTURES = (37, 91)


def canonical(value):
    """Encode the observable semantic projection independently of catalog format."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def load(checkout):
    """Bind ordinary server and maintained prior research inputs to the named source."""
    def archive(path):
        return subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])

    protocol = json.loads(archive(TRACKED / "protocol.json"))
    server_source = protocol["server_build_revision"]
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", server_source, BASE, "--",
                                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    paths = [
        TRACKED / name for name in ("run.py", "bodies.json", "protocol.json", "evidence-37.json", "evidence-91.json", "audit.json")
    ]
    paths.extend(ROOT / name for name in (
        "PERSISTENT-MCP-WORKSPACE-RECOVERY-01/run.py", "PERSISTENT-STORE-BENCHMARK-01/evidence.json",
        "TRACKED-PACKAGE-SYNC-COST-01/evidence.json", "RT-19-TRACKED-IMPORT-RESTART.md",
        "RT-19-PERSISTENT-STORE-BENCHMARK.md", "RT-19-TRACKED-PACKAGE-SYNC-COST.md",
    ))
    paths.extend(Path(name) for name in (
        "draft/build/server/mcp_client.py", "draft/build/server/tests/mcp_e2e.py", "draft/src/server/state_storage.rs",
        "research/research-management/registry/stage-7.json", "draft/adr/015-toolchain-server-semantic-api.md",
    ))
    inputs = {}
    for path in paths:
        data = archive(path)
        if path.name != "stage-7.json":
            assert (checkout / path).read_bytes() == data, path
        inputs[str(path)] = sha256(data).hexdigest()
    spec = importlib.util.spec_from_file_location("tracked_rt19", checkout / TRACKED / "run.py")
    tracked = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(tracked)
    assert importlib.metadata.version("mcp") == protocol["mcp_sdk"]
    return tracked, inputs


class TimedEndpoint:
    """Measure maintained frontend calls without changing request or reply content."""

    def __init__(self, endpoint, ledger):
        self.endpoint = endpoint
        self.ledger = ledger

    async def call(self, method, data, *, succeeds=True):
        start = perf_counter_ns()
        result = await self.endpoint.call(method, data, succeeds=succeeds)
        self.ledger.append({"method": method, "ns": perf_counter_ns() - start,
                            "code": result.get("code"), "snapshot_id": result.get("snapshot_id")})
        return result

    async def object(self, uri):
        return await self.endpoint.object(uri)


@asynccontextmanager
async def timed_client(tracked, route, address, token, times, key):
    """Include the selected frontend's normal initialization in a separate span."""
    calls = []
    start = perf_counter_ns()
    async with tracked.endpoint(route, address, token) as endpoint:
        times[key + "_open_ns"] = perf_counter_ns() - start
        times[key + "_calls"] = calls
        yield TimedEndpoint(endpoint, calls)


def deny(tracked, url, credential):
    """Measure ordinary missing or invalid bearer denial without storing credentials."""
    headers = {"Content-Type": "application/json", "Accept": "application/json"}
    if credential:
        headers["Authorization"] = f"Bearer {credential}"
    start = perf_counter_ns()
    status, _, _ = tracked.prior.http_post(url, headers, {
        "jsonrpc": "2.0", "id": 1, "method": "tools/list",
    })
    elapsed = perf_counter_ns() - start
    assert status == 401
    return {"status": status, "elapsed_ns": elapsed}


def endpoint_mode(state):
    """Check endpoint metadata as a local filesystem property."""
    mode = f"{stat.S_IMODE((state / 'endpoint').stat().st_mode):04o}"
    assert mode == "0600"
    return mode


def catalog(tracked, state_dir, store):
    """Read the serialized record and durable store file without mutating state."""
    state = tracked.prior.read_catalog(state_dir, store, "state")
    pending = tracked.prior.read_catalog(state_dir, store, "pending")
    assert state is not None and pending is None
    path = state_dir / ("state.json" if store == "json" else "state.sqlite3")
    if store == "sqlite":
        connection = sqlite3.connect(path.as_uri() + "?mode=ro", uri=True)
        try:
            assert connection.execute("PRAGMA quick_check").fetchone() == ("ok",)
        finally:
            connection.close()
    return state, {"snapshots": len(state["snapshots"]), "workspaces": len(state["workspaces"]),
                   "canonical_state_sha256": sha256(canonical(state)).hexdigest(), "file_bytes": path.stat().st_size,
                   "file_mode": f"{stat.S_IMODE(path.stat().st_mode):04o}", "pending": False}


async def observe_both(tracked, client, edited, sibling, new_ids, imported, bodies):
    """Use the original independent semantic projections for the two competing workspaces."""
    return {
        "edited": await tracked.workspace(client, edited, new_ids, bodies["local_edit"]["canonicalBody"], 1, "3.0.0"),
        "sibling": await tracked.workspace(client, sibling, imported["consumer"]["spg"]["ids"],
                                            bodies["consumer_old"]["canonicalBody"], 0, "1.0.0"),
    }


async def run_cell(tracked, server, scratch, shared_repo, expectations, releases, bodies, route, store):
    """Measure one fresh persistent cell and its own separate clean comparison."""
    state = scratch / "persistent"
    repo = scratch / "tracked"
    copytree(shared_repo, repo)
    old_git, new_git = expectations
    assert tracked.git_files(repo) == old_git
    old_token, recovery_token, clean_token, unrelated = [secrets.token_urlsafe(32) for _ in range(4)]
    times, authorization, modes, processes = {}, {}, {}, []
    start = perf_counter_ns()
    with tracked.prior.daemon(server, state, store, old_token) as (proc, address):
        times["initial_ready_ns"] = perf_counter_ns() - start
        processes.append(proc.pid)
        modes["initial"] = endpoint_mode(state)
        authorization["initial"] = {"missing": deny(tracked, address, None),
                                    "unrelated": deny(tracked, address, unrelated)}
        async with timed_client(tracked, route, address, old_token, times, "initial") as client:
            imported, edited, sibling, new_ids, request = await tracked.phase_before(client, repo, releases, bodies)
            initial = await observe_both(tracked, client, edited, sibling, new_ids, imported, bodies)
            before_repeat = len(times["initial_calls"])
            warm = await tracked.snapshots(client, repo, releases["old"], "old", bodies)
            assert warm == imported
            times["warm_initial_calls"] = times["initial_calls"][before_repeat:]
            del times["initial_calls"][before_repeat:]
            assert await observe_both(tracked, client, edited, sibling, new_ids, imported, bodies) == initial
    assert tracked.git_files(repo) == old_git
    before, state_before = catalog(tracked, state, store)
    assert (state_before["snapshots"], state_before["workspaces"]) == (2, 2)
    start = perf_counter_ns()
    tracked.GIT(repo, "checkout", "--detach", "-q", new_git["head"])
    times["external_checkout_ns"] = perf_counter_ns() - start
    assert tracked.git_files(repo) == new_git
    start = perf_counter_ns()
    with tracked.prior.daemon(server, state, store, recovery_token) as (proc, address):
        times["restart_ready_ns"] = perf_counter_ns() - start
        processes.append(proc.pid)
        modes["restarted"] = endpoint_mode(state)
        immediate, state_immediate = catalog(tracked, state, store)
        assert immediate == before
        authorization["restarted"] = {"missing": deny(tracked, address, None),
                                      "retired": deny(tracked, address, old_token)}
        async with timed_client(tracked, route, address, recovery_token, times, "recovered") as client:
            start = perf_counter_ns()
            assert await observe_both(tracked, client, edited, sibling, new_ids, imported, bodies) == initial
            times["recover_both_workspaces_ns"] = perf_counter_ns() - start
            old, refreshed, retained, refusal, inventory = await tracked.phase_after(
                client, repo, releases, bodies, imported, edited, sibling, new_ids, request)
    assert retained == initial and tracked.git_files(repo) == new_git
    after, state_after = catalog(tracked, state, store)
    assert (state_after["snapshots"], state_after["workspaces"]) == (4, 2)
    assert after["workspaces"] == before["workspaces"]

    clean_state = scratch / "clean"
    start = perf_counter_ns()
    with tracked.prior.daemon(server, clean_state, store, clean_token) as (proc, address):
        times["clean_ready_ns"] = perf_counter_ns() - start
        processes.append(proc.pid)
        modes["clean"] = endpoint_mode(clean_state)
        authorization["clean"] = {"missing": deny(tracked, address, None),
                                  "different_daemon": deny(tracked, address, recovery_token)}
        async with timed_client(tracked, route, address, clean_token, times, "clean") as client:
            clean = await tracked.snapshots(client, repo, releases["fresh"], "fresh", bodies)
            assert clean == refreshed
            assert {row["snapshot_id"] for row in (await client.call("inspect_spg", {}))["packages"]} == {
                row["git_source"]["snapshot"] for row in refreshed.values()}
            absent_snapshot = await client.call("inspect_spg", {"snapshot_id": edited["base_snapshot"]}, succeeds=False)
            absent_workspace = await client.call("inspect_workspace", {"workspace_id": edited["workspace_id"]}, succeeds=False)
            assert absent_snapshot["code"] == absent_workspace["code"] == "MissingReference"
    assert len(set(processes)) == 3 and tracked.git_files(repo) == new_git
    _, state_clean = catalog(tracked, clean_state, store)
    assert (state_clean["snapshots"], state_clean["workspaces"]) == (2, 0)
    return {
        "clocks": times, "endpoint_modes": modes, "authorization": authorization,
        "store_snapshots": {"before": state_before, "on_restart": state_immediate, "after": state_after, "clean": state_clean},
        "semantic": {"initial": imported, "warm": warm, "old_after_restart": old,
                     "refreshed": refreshed, "workspaces_before": initial, "workspaces_after": retained,
                     "stale": refusal, "inventory": inventory, "clean_fresh": clean,
                     "clean_absent": [absent_snapshot["code"], absent_workspace["code"]],
                     "git_before": {key: old_git[key] for key in ("head", "tree")},
                     "git_after": {key: new_git[key] for key in ("head", "tree")}},
        "three_distinct_daemon_processes": True,
    }


async def run(tracked, server, root):
    """Publish each source fixture once and balance which persistent store runs first."""
    all_fixtures = {}
    for fixture in FIXTURES:
        with TemporaryDirectory(prefix=f"fixture-{fixture}-", dir=root) as name:
            sample = Path(name)
            bodies = tracked.BODIES[str(fixture)]
            token = secrets.token_urlsafe(32)
            releases = {}
            with tracked.prior.daemon(server, sample / "publisher", "sqlite", token) as (_, endpoint):
                async with tracked.endpoint("http", endpoint, token) as author:
                    for phase, version in tracked.VERSIONS.items():
                        releases[phase] = {
                            "dependency": await tracked.publish(author, "dependency", phase, bodies[f"dependency_{phase}"]),
                            "consumer": await tracked.publish(author, "consumer", phase, bodies[f"consumer_{phase}"], version),
                        }
            repo = sample / "shared_git"
            commits = tracked.create_git(repo, releases)
            old = tracked.git_files(repo)
            tracked.GIT(repo, "checkout", "--detach", "-q", commits["fresh"])
            new = tracked.git_files(repo)
            tracked.GIT(repo, "checkout", "--detach", "-q", commits["old"])
            assert old["status"] == new["status"] == "" and old["files"].keys() == new["files"].keys()
            pairs = []
            reference = None
            for route_index, route in enumerate(ROUTES):
                for repeat in range(2):
                    order = STORES if (route_index + repeat + (fixture == 91)) % 2 == 0 else STORES[::-1]
                    observed = {}
                    for store in order:
                        with TemporaryDirectory(prefix=f"{route}-{store}-", dir=sample) as cell:
                            result = await run_cell(tracked, server, Path(cell), repo, (old, new), releases, bodies, route, store)
                            if reference is None:
                                reference = result["semantic"]
                            assert result["semantic"] == reference
                            observed[store] = {key: value for key, value in result.items() if key != "semantic"}
                    pairs.append({"route": route, "repeat": repeat + 1, "order": order, "cells": observed})
            all_fixtures[fixture] = {"git_old": old, "git_fresh": new, "shared_semantic_oracle": reference, "pairs": pairs}
    return all_fixtures


def main():
    """Bind input and tool provenance and run the ordinary matched benchmark."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    tracked, inputs = load(args.checkout.resolve())
    server = args.server.resolve()
    assert tracked.prior.digest(server) == tracked.PROTOCOL["server_sha256"]
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    with TemporaryDirectory(prefix="rt19-tracked-store-") as name:
        observed = asyncio.run(run(tracked, server, Path(name)))
    print(json.dumps({"baseline": BASE, "prior_protocol_source": tracked.PROTOCOL["baseline"],
                      "server_binary_sha256": tracked.prior.digest(server), "pins": inputs,
                      "python": platform.python_version(), "git": tracked.GIT(args.checkout, "--version"),
                      "sdk": importlib.metadata.version("mcp"), "affinity_logical_cpu": cpu, "fixtures": observed},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
