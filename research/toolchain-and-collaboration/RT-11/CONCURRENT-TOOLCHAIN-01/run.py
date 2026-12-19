"""Measure concurrent verification on independent workspaces in one SQLite Toolchain daemon."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import platform
from random import Random
from statistics import median
import sys
from tempfile import TemporaryDirectory
from threading import Barrier
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from mcp_e2e import (
    SUITE_DAEMONS, TestSession, apply_request, connect_http, constant, contract, create,
    first_operations, implementation, local, read_endpoint, scope, server, shutdown_suite_daemons,
)

SIZES = (4, 16, 64)
CLIENTS = (1, 2, 4)
WORKSPACES = 4


def author(client, size, index):
    """Build independent constants with exact postconditions and one static call."""
    workspace = create(client, f"generated_{index}")
    seed = (index + 1) * 1000
    operations = first_operations(result=seed, promised=seed)
    for offset in range(2, size):
        name = f"leaf_{offset}"
        promise = f"promise_{offset}"
        value = seed + offset
        operations.extend((contract(promise, value), implementation(name, constant(value), local(promise))))
    edit = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "initial", operations))
    identities = edit["identities"]
    calls = {(identities["main"], identities["add"], identities["contract"])}
    return scope(edit), size, calls


def check(result, size, expected_calls):
    """Check corpus coverage and call pins, then digest the lowered proof subjects."""
    summary = result["report"]
    report = summary["report"]
    assert summary["ok"] and report["status"] == "VERIFIED", report
    bodies = {(row["impl_hash"], row["provided_contract_hash"], row["body"], row["refinement"])
              for row in report["checks"]}
    calls = {(row["caller_impl_hash"], row["callee_impl_hash"], row["required_contract_hash"])
             for row in report["calls"]}
    assert len(bodies) == size and calls == expected_calls, (size, expected_calls, bodies, calls)
    stable = json.dumps([sorted(bodies), sorted(calls)]).encode()
    return result["cache_stats"], sha256(stable).hexdigest()


def one_batch(clients, inputs, cache):
    """Measure one batch with disjoint queues and already established HTTP sessions."""
    count = len(clients)
    ready = Barrier(count + 1, timeout=40)
    begin = Barrier(count + 1, timeout=40)

    def worker(index):
        ready.wait()
        begin.wait()
        responses = []
        for job in range(index, len(inputs), count):
            args, _, _ = inputs[job]
            start = perf_counter_ns()
            result = clients[index].call("verify_workspace", args)
            responses.append((job, perf_counter_ns() - start, result))
        return perf_counter_ns(), responses

    with ThreadPoolExecutor(max_workers=count) as executor:
        futures = [executor.submit(worker, index) for index in range(count)]
        ready.wait()
        start = perf_counter_ns()
        begin.wait()
        observations = [future.result() for future in futures]
    elapsed = max(end for end, _ in observations) - start
    rows = []
    for _, responses in observations:
        for job, latency, result in responses:
            stats, roster = check(result, *inputs[job][1:])
            verdicts = stats["verdicts"]
            if cache == "cold":
                assert verdicts["hits"] == 0 and verdicts["misses"] > 0, stats
            else:
                assert verdicts["hits"] > 0 and verdicts["misses"] == 0, stats
            rows.append({"job": job, "latency_ns": latency, "roster_sha256": roster, "cache_stats": stats})
    return elapsed, sorted(rows, key=lambda row: row["job"])


def peak_daemon_kib(pid):
    """Read Linux process-lifetime peak resident memory for the daemon alone."""
    status = Path(f"/proc/{pid}/status").read_text().splitlines()
    return int(next(line for line in status if line.startswith("VmHWM:")).split()[1])


def run_cell(binary, state, size, count, cache):
    """Start one SQLite daemon and give each worker its own loopback MCP session."""
    with server(binary, state, state_store="sqlite", timeout=180) as setup:
        inputs = [author(setup, size, index) for index in range(WORKSPACES)]
        if cache == "primed":
            for args, size, calls in inputs:
                check(setup.call("verify_workspace", args), size, calls)
        endpoint = read_endpoint(state)
        assert endpoint["store"] == "sqlite"
        with ExitStack() as stack:
            clients = [TestSession(stack.enter_context(connect_http(endpoint["url"], token=endpoint["token"], timeout=180)))
                       for _ in range(count)]
            elapsed, requests = one_batch(clients, inputs, cache)
        pid = SUITE_DAEMONS[str(state.resolve())]["pid"]
        return {"elapsed_ns": elapsed, "daemon_after_batch_peak_kib": peak_daemon_kib(pid), "requests": requests}


def percentile(values, q):
    """Return the nearest-rank value for a nonempty sample."""
    return sorted(values)[max(0, math.ceil(q * len(values)) - 1)]


def summaries(records, seed):
    """Bootstrap the median over whole batches inside each cell."""
    rng = Random(seed)
    result = []
    for size, count, cache in sorted({(r["functions"], r["clients"], r["cache"]) for r in records}):
        rows = [r for r in records if (r["functions"], r["clients"], r["cache"]) == (size, count, cache)]
        rates = [WORKSPACES * 1e9 / r["elapsed_ns"] for r in rows]
        band = [median(rng.choices(rates, k=len(rates))) for _ in range(5000)]
        latencies = [req["latency_ns"] / 1e6 for r in rows for req in r["requests"]]
        result.append({
            "functions": size, "clients": count, "cache": cache, "batches": len(rows),
            "requests_per_second_median": median(rates),
            "requests_per_second_bootstrap_95": [percentile(band, .025), percentile(band, .975)],
            "latency_ms_p10_p50_p90": [percentile(latencies, q) for q in (.1, .5, .9)],
            "daemon_peak_kib_max": max(r["daemon_after_batch_peak_kib"] for r in rows),
        })
    return result


def identity(path):
    """Hash a file used by this measurement."""
    return sha256(path.read_bytes()).hexdigest()


def main():
    """Execute fresh processes in seeded order, preserving all batch observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    parser.add_argument("--repetitions", type=int, default=5)
    parser.add_argument("--seed", type=int, default=332)
    parser.add_argument("--smoke", action="store_true")
    options = parser.parse_args()
    assert options.repetitions > 0
    cases = [(size, count, cache) for size in SIZES for count in CLIENTS for cache in ("cold", "primed")]
    if options.smoke:
        cases = [(4, 2, "cold"), (4, 2, "primed")]
    rng = Random(options.seed)
    records = []
    with TemporaryDirectory(prefix="llmlang-concurrent-toolchain-") as scratch:
        for trial in range(options.repetitions):
            rng.shuffle(cases)
            for size, count, cache in cases:
                try:
                    cell = run_cell(options.server, Path(scratch) / f"catalog-{len(records)}", size, count, cache)
                finally:
                    shutdown_suite_daemons()
                records.append({"trial": trial, "functions": size, "clients": count, "cache": cache, **cell})
                print(f"trial {trial + 1}: {size} functions, {count} clients, {cache}", file=sys.stderr, flush=True)
    cpu = next(line.split(":", 1)[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
               if line.startswith("model name"))
    cgroup = Path("/sys/fs/cgroup")
    limits = {key: (cgroup / key).read_text().strip() for key in ("cpu.max", "memory.max")}
    rosters = {}
    for batch in records:
        for request in batch["requests"]:
            key = (batch["functions"], request["job"])
            assert rosters.setdefault(key, request["roster_sha256"]) == request["roster_sha256"], key
    print(json.dumps({
        "parameters": vars(options) | {"server": options.server.name, "workspaces": WORKSPACES},
        "host": {"kernel": platform.release(), "cpu": cpu, "affinity": sorted(os.sched_getaffinity(0)), **limits},
        "python": platform.python_version(),
        "tools_sha256": {key: identity(path) for key, path in
                         (("server", options.server), *((tool, Path(os.environ[tool])) for tool in ("BOOGIE", "Z3")))},
        "source_sha256": {str(path.relative_to(ROOT)): identity(path) for path in
                          (Path(__file__), TESTS / "mcp_e2e.py", TESTS.parent / "mcp_client.py")},
        "records": records, "summary": summaries(records, options.seed),
    }, indent=2))


if __name__ == "__main__":
    main()
