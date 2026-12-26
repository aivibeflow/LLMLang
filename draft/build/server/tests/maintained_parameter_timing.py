"""Linux daemon CPU and client wall times for the ADR-054 inventory on restored states."""
import argparse
from contextlib import ExitStack
import os
from pathlib import Path
import subprocess
import time
from unittest.mock import patch

from maintained_parameter_search_e2e import CATALOG, LINUX, check_inventory, search, session


def daemon_cpu(pid):
    # The name field is parenthesized and can contain spaces. User and
    # system ticks are fields 14 and 15, starting the split at field 3.
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return sum(map(int, fields[11:13])) / os.sysconf("SC_CLK_TCK")


def benchmark(server, work, profile, store):
    state = work / profile / store / "state"
    assert state.is_dir(), "restore the maintained inventory first"
    target = "macos-aarch64" if profile == "darwin" else LINUX
    processes = []
    launch = subprocess.Popen

    def observe(command, *args, **kwargs):
        child = launch(command, *args, **kwargs)
        if command[0] == server and "--daemon" in command:
            processes.append(child.pid)
        return child

    with ExitStack() as stack:
        # Observe only the test harness launch. All requests use ordinary MCP.
        with patch.object(subprocess, "Popen", observe):
            c = stack.enter_context(session(server, state, store))
        pid, = processes
        graph = {}
        for path in CATALOG["profiles"][profile]:
            name = Path(path).name
            graph[name] = c.call("inspect_spg", dict(package_name=name, mode="raw"))
            assert graph[name]["version_hash"] == CATALOG["pins"][path]
        report = {}
        for name in graph:
            cpu, wall = daemon_cpu(pid), time.monotonic()
            report[name] = search(c, name, graph, target)
            print(profile, store, name, report[name]["pages"], round(daemon_cpu(pid) - cpu, 3),
                  round(time.monotonic() - wall, 3), flush=True)
            assert c.call("inspect_spg", dict(package_name=name, mode="raw")) == graph[name]
        check_inventory(profile, report)
        print(profile, store, "matched", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--store", choices=("file", "sqlite"))
    parser.add_argument("--profile", choices=CATALOG["profiles"], action="append")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    for profile in args.profile or CATALOG["profiles"]:
        for store in [args.store] if args.store else ("file", "sqlite"):
            benchmark(args.server.resolve(), args.work.resolve(), profile, store)
