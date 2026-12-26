"""Exercise live ADR-054 inputs beyond eight slots, recording Linux CPU and RSS."""
import argparse
from collections import defaultdict
from contextlib import ExitStack
import json
from pathlib import Path
import subprocess
import time
from unittest.mock import patch

from maintained_parameter_search_e2e import CATALOG, LINUX, enumerate_rows, exact, query, session, sort_key
from maintained_parameter_timing import daemon_cpu
from maintained_parameter_repin_e2e import (CLIENT, DRAFT, FILTER, OPS, TRIPLE, apply, create,
                                            pin, public_function, publish, refusal, verify)
from unified_parameter_discovery import PLAIN, TOOL


def memory(pid):
    status = Path(f"/proc/{pid}/status").read_text().splitlines()
    return {line.split(":")[0]: int(line.split()[1]) for line in status
            if line.startswith(("VmRSS:", "VmHWM:"))}


def selections(graph):
    for name in graph:
        groups = defaultdict(list)
        for args, row in enumerate_rows(name, graph, LINUX):
            groups[tuple(sorted(t for t, _ in args))].append(row)
        kinds = max(sorted(groups), key=lambda k: len(groups[k]))
        yield name, [exact(json.loads(t)) for t in kinds], sorted(groups[kinds], key=sort_key)


def churn(c, graph, pid):
    queries = list(selections(graph))
    assert len(queries) == 10
    # A hot root amidst a working set larger than the retained scan count.
    hot = next(q for q in queries if q[0] == "stdlib")
    sequence = [q for item in queries if item != hot for q in (item, hot)]
    saved = {}
    for iteration in range(4):
        calls = 0
        start, wall = daemon_cpu(pid), time.monotonic()
        for name, params, want in sequence:
            scope = dict(package_name=name)
            selectors = params[::-1] if iteration % 2 else params
            if name in saved:
                cursor, offset = saved[name]
                page = query(c, scope, selectors, cursor=cursor, limit=2)
                assert page["matches"] == want[offset:offset + 2]
                calls += 1
            limit = 1 + iteration % 3
            page = query(c, scope, selectors, limit=limit)
            assert page["matches"] == want[:limit]
            calls += 1
            if len(want) > limit:
                cursor = page["next_cursor"]
                saved[name] = cursor, limit
                invalid = c.call(TOOL, dict(scope=scope, parameters=selectors, target="linux-i686",
                                            cursor=cursor), succeeds=False)
                assert invalid["code"] == "InvalidArguments" and "cursor" in invalid["message"], invalid
                calls += 1
            else:
                assert "next_cursor" not in page
        print(iteration, calls, round(daemon_cpu(pid) - start, 2), round(time.monotonic() - wall, 3),
              memory(pid), flush=True)


def exercise(binary, root, store):
    profile = "linux-examples"
    state = root / profile / store / "state"
    assert state.is_dir()
    launch = subprocess.Popen
    pids = []

    def observe(command, *args, **kwargs):
        proc = launch(command, *args, **kwargs)
        if command[0] == binary and "--daemon" in command:
            pids.append(proc.pid)
        return proc

    with ExitStack() as stack:
        with patch.object(subprocess, "Popen", observe):
            c = stack.enter_context(session(binary, state, store))
        pid, = pids
        graph = {}
        for path in CATALOG["profiles"][profile]:
            name = Path(path).name
            graph[name] = c.call("inspect_spg", dict(package_name=name, mode="raw"))
            assert graph[name]["version_hash"] == CATALOG["pins"][path]
        print(store, "initial", memory(pid), flush=True)
        churn(c, graph, pid)
        for name in graph:
            assert c.call("inspect_spg", dict(package_name=name, mode="raw")) == graph[name]
        print(store, "unchanged", flush=True)


def versions(binary, work, store):
    """Extend a private copy of the shipped ops package, keeping its three calls fixed."""
    state = work / store
    state.mkdir(parents=True)
    source = "packages/profiles/linux-syscall-examples/" + OPS
    arg = [exact("I32")]
    with session(binary, state, store) as c:
        provider = c.call("import_package", dict(path=str(DRAFT / source)))
        version = provider["version_hash"]
        assert version == CATALOG["pins"][source]
        client = apply(c, create(c, "client"), "start", [
            pin(OPS, version), PLAIN, *public_function("client", "identity", "(n: I32) -> I32", "{ return n; }")])
        verify(c, client)
        root = publish(c, client)["version_hash"]
        selected = query(c, CLIENT, TRIPLE, **FILTER)["matches"]
        assert len(selected) == 3
        identities = [(r["interface_hash"], r["impl_hash"]) for r in selected]
        cursors, seen = [], {version}
        for step in range(9):
            page = query(c, CLIENT, TRIPLE, limit=1, **FILTER)
            assert page["matches"] == selected[:1]
            cursors.append(page["next_cursor"])
            name = f"private_test_{step}"
            draft = apply(c, c.call("open_workspace", dict(package_name=OPS)), name, [
                PLAIN, *public_function(OPS, name, "(n: I32) -> I32", "{ return " + str(step) + "i32; }")])
            verify(c, draft)
            version = publish(c, draft)["version_hash"]
            assert version not in seen
            seen.add(version)
            assert refusal(c, CLIENT, TRIPLE, **FILTER)["code"] == "MissingDependency"
            draft = apply(c, c.call("open_workspace", CLIENT), name, [pin(OPS, version)])
            verify(c, draft)
            assert publish(c, draft)["version_hash"] == root
            selected = query(c, CLIENT, TRIPLE, **FILTER)["matches"]
            assert [(r["interface_hash"], r["impl_hash"]) for r in selected] == identities
            assert all(r["binding_version"] == version and r["version_hash"] == version for r in selected)
            imported = [r for r in query(c, CLIENT, arg)["matches"] if r["package_name"] == OPS]
            assert len(imported) == step + 1 and all(r["binding_version"] == version for r in imported)
            for token in cursors:
                error = refusal(c, CLIENT, TRIPLE, cursor=token, **FILTER)
                assert error["code"] == "InvalidArguments" and "cursor" in error["message"], error
            print(store, step, version, flush=True)
    with session(binary, state, store) as c:
        assert query(c, CLIENT, TRIPLE, **FILTER)["matches"] == selected
        for token in cursors:
            assert refusal(c, CLIENT, TRIPLE, cursor=token, **FILTER)["code"] == "InvalidArguments"
        print(store, "recovered", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    parser.add_argument("--versions", action="store_true", help="use a fresh work directory for replacement stress")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    run = versions if args.versions else exercise
    run(args.server.resolve(), args.work.resolve(), args.store)
