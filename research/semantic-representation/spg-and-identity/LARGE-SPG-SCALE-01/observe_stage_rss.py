#!/usr/bin/env python3
"""Record Linux RSS read brackets. Stage attribution belongs to the checker."""

import argparse
from collections import deque
from contextlib import ExitStack
from dataclasses import asdict
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import subprocess
import time

from proc_stat_discovery import AMENDMENT, CAPS, Discovery, Process

PROC = Path("/proc")
MIB = 1024 * 1024
MARKER_ENV = "LLMLANG_LARGE_SPG_MARKERS"
PROTOCOL = "d8022779e8649387e1790dddb062dd1e2df56d93"
RSS = re.compile(rb"^VmRSS:\s+(\d+) kB$", re.MULTILINE)


def now():
    return time.clock_gettime_ns(time.CLOCK_MONOTONIC)


def process(pid):
    raw = (PROC / str(pid) / "stat").read_bytes()
    fields = raw[raw.rindex(b")") + 2:].split()
    return Process(pid, int(fields[1]), int(fields[19]))


def file_identity(status):
    return status.st_dev, status.st_ino


def fingerprint(command):
    path = shutil.which(command)
    return fingerprint_file(Path(path).resolve(strict=True)) if path else None


def fingerprint_file(path):
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        before = os.fstat(handle.fileno())
        for block in iter(lambda: handle.read(MIB), b""):
            digest.update(block)
        after = os.fstat(handle.fileno())
    if (before.st_size, before.st_mtime_ns) != (after.st_size, after.st_mtime_ns):
        raise RuntimeError(f"executable changed while reading {path}")
    if file_identity(path.stat()) != file_identity(after):
        raise RuntimeError(f"executable replaced while reading {path}")
    return {"path": str(path), "sha256": digest.hexdigest(), "file_identity": file_identity(after)}


class Tools:
    def __init__(self, dotnet, target):
        self.spec = {
            "boogie": fingerprint(os.environ.get("BOOGIE", "boogie")),
            "z3": fingerprint(os.environ.get("Z3", "z3")),
            "dotnet": fingerprint(dotnet) if dotnet else None,
            "boogie_target": target,
        }

    def identify(self, pid):
        return self.identify_directory(PROC / str(pid))

    def identify_held(self, descriptor):
        role = self.identify_directory(Path("/proc/self/fd") / str(descriptor))
        if role is None:
            return None
        name, method, executable = role
        evidence = {"role": name, "role_match": method, "exe": executable}
        if method == "dotnet-target":
            target = self.spec["boogie_target"]
            evidence["target"] = {"path": target["path"], "file_identity": target["file_identity"]}
        return evidence

    def identify_directory(self, directory):
        exe = file_identity((directory / "exe").stat())
        matches = [(role, "executable") for role in ("boogie", "z3")
                   if self.spec[role] and exe == self.spec[role]["file_identity"]]
        host = self.spec["dotnet"]
        target = self.spec["boogie_target"]
        if host and exe == host["file_identity"]:
            args = (directory / "cmdline").read_bytes().rstrip(b"\0").split(b"\0")
            # The host accepts both "dotnet FILE" and "dotnet exec FILE".
            index = 2 if args[1:2] == [b"exec"] else 1
            if len(args) > index:
                candidate = Path(os.fsdecode(args[index]))
                if not candidate.is_absolute():
                    candidate = directory / "cwd" / candidate
                if candidate.resolve(strict=False) == Path(target["path"]):
                    if file_identity(candidate.stat()) != target["file_identity"]:
                        raise ValueError("managed target identity changed")
                    matches.append(("boogie", "dotnet-target"))
        if len(matches) > 1:
            raise ValueError("ambiguous role")
        return (*matches[0], exe) if matches else None


def unavailable(emit, pid, category, reason, role=None):
    emit({"kind": "unavailable", "at_ns": now(), "pid": pid,
          "category": category, "reason": reason, "role": role})


def sample(chain, role, emit, identify=None):
    """Read one sample, checking full identity and ancestry on both sides."""
    leaf = chain[0]
    try:
        if [process(item.pid) for item in chain] != chain:
            raise ValueError("identity or ancestry changed before read")
        if identify and identify(leaf.pid) != role:
            raise ValueError("role changed before read")
        before = now()
        raw = (PROC / str(leaf.pid) / "status").read_bytes()
        after = now()
        match = RSS.search(raw)
        if match is None:
            raise ValueError("VmRSS missing")
        if [process(item.pid) for item in chain] != chain:
            raise ValueError("identity or ancestry changed during read")
        if identify and identify(leaf.pid) != role:
            raise ValueError("role changed during read")
    except OSError as error:
        unavailable(emit, leaf.pid, "reading", f"proc errno {error.errno}", role[0])
        return False
    except ValueError as error:
        unavailable(emit, leaf.pid, "reading", str(error), role[0])
        return False
    emit({"kind": "reading", "role": role[0], "role_match": role[1], "exe": role[2],
          "process": asdict(leaf), "ancestry": [asdict(item) for item in chain[1:]],
          "before_ns": before, "after_ns": after, "rss_kib": int(match[1])})
    return True


def descendants(root, emit):
    """Yield leaf-to-root chains discovered through every task's children."""
    queue = deque([[root]])
    seen = {root.pid}
    while queue:
        chain = queue.popleft()
        parent = chain[0]
        try:
            tasks = sorted((PROC / str(parent.pid) / "task").iterdir())
        except OSError as error:
            unavailable(emit, parent.pid, "ancestry", f"task list errno {error.errno}")
            continue
        for task in tasks:
            try:
                children = (task / "children").read_bytes().split()
            except OSError as error:
                unavailable(emit, parent.pid, "ancestry", f"children list errno {error.errno}")
                continue
            for raw in children:
                pid = int(raw)
                if pid in seen:
                    continue
                try:
                    child = process(pid)
                    if child.parent_pid != parent.pid or process(parent.pid) != parent:
                        raise ValueError("observed task ancestry changed")
                except OSError as error:
                    unavailable(emit, pid, "ancestry", f"child stat errno {error.errno}")
                    continue
                except ValueError as error:
                    unavailable(emit, pid, "ancestry", str(error))
                    continue
                seen.add(pid)
                proposed = [child, *chain]
                queue.append(proposed)
                yield proposed


def helpers(root, tools, emit, observed):
    for chain in descendants(root, emit):
        pid = chain[0].pid
        try:
            role = tools.identify(pid)
        except OSError as error:
            unavailable(emit, pid, "role", f"tool identity errno {error.errno}")
            continue
        except ValueError as error:
            unavailable(emit, pid, "role", str(error))
            continue
        if role and sample(chain, role, emit, tools.identify):
            observed.add(role[0])


def enforce_disk(directory):
    if shutil.disk_usage(directory).free < 256 * MIB:
        raise RuntimeError("free disk below 256 MiB")
    blocks = 0
    for item in directory.rglob("*"):
        try:
            blocks += item.lstat().st_blocks
        except FileNotFoundError:
            continue
    if blocks * 512 > 128 * MIB:
        raise RuntimeError("attempt storage exceeds 128 MiB")


def next_deadline(due, period, kind, emit):
    finished = now()
    missed = max(0, (finished - due) // period)
    if missed:
        emit({"kind": "gap", "schedule": kind, "due_ns": due,
              "finished_ns": finished, "missed_deadlines": missed})
    return due + (missed + 1) * period


def terminate(child, root):
    if child.poll() is not None:
        return
    # Verifier subprocesses use their own groups. Use pidfds for descendants.
    if root:
        for chain in reversed(list(descendants(root, lambda _: None))):
            item = chain[0]
            try:
                descriptor = os.pidfd_open(item.pid)
                try:
                    if process(item.pid) == item:
                        signal.pidfd_send_signal(descriptor, signal.SIGTERM)
                finally:
                    os.close(descriptor)
            except (FileNotFoundError, ProcessLookupError):
                continue
    child.terminate()
    try:
        child.wait(timeout=3)
    except subprocess.TimeoutExpired:
        child.kill()
        child.wait()


def observe(args, emit, tools, executable):
    env = os.environ.copy()
    env[MARKER_ENV] = str(args.markers.resolve())
    enforce_disk(args.work_dir)
    child = subprocess.Popen(args.command, env=env)
    observed = set()
    root = None
    stopped = None
    stack = ExitStack()
    try:
        root = process(child.pid)
        parent_period = args.parent_period_ms * 1_000_000
        helper_period = args.helper_period_ms * 1_000_000
        run = {"kind": "run", "protocol": PROTOCOL, "process": asdict(root),
               "command": args.command, "executable": executable,
               "tools": tools.spec if tools else None, "parent_period_ns": parent_period,
               "helper_period_ns": helper_period if tools else None}
        discovery = None
        if args.helper_discovery == "proc-stat":
            run["helper_discovery"] = {"mode": "proc-stat", "revision": AMENDMENT, "caps": CAPS}
            discovery = stack.enter_context(Discovery(PROC, root, now))
        emit(run)
        def identify_test(pid):
            identity = file_identity((PROC / str(pid) / "exe").stat())
            return "test", "direct-child", identity

        parent_due = helper_due = disk_due = now()
        while child.poll() is None:
            clock = now()
            if clock >= parent_due:
                sample([root], ("test", "direct-child", executable["file_identity"]), emit, identify_test)
                parent_due = next_deadline(parent_due, parent_period, "test", emit)
            if tools and clock >= helper_due:
                if discovery is None:
                    helpers(root, tools, emit, observed)
                else:
                    sweep, readings = discovery.scan(tools.identify_held)
                    emit(sweep)
                    for reading in readings:
                        emit(reading)
                        observed.add(reading["role"])
                helper_due = next_deadline(helper_due, helper_period, "helpers", emit)
            if clock >= disk_due:
                enforce_disk(args.work_dir)
                disk_due = clock + 100_000_000
            due = min(parent_due, helper_due, disk_due) if tools else min(parent_due, disk_due)
            time.sleep(max(0, due - now()) / 1_000_000_000)
    except (KeyboardInterrupt, OSError, RuntimeError, ValueError) as error:
        stopped = str(error) or "interrupted"
        terminate(child, root)
    finally:
        stack.close()
    if tools:
        for role in sorted({"boogie", "z3"} - observed):
            unavailable(emit, None, "unseen", "no attributable sample", role)
    emit({"kind": "done", "at_ns": now(), "exit_status": child.returncode, "stopped": stopped})
    return 1 if stopped else child.returncode



def positive(raw):
    number = int(raw)
    if number <= 0:
        raise argparse.ArgumentTypeError("period must be positive")
    return number


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--parent-period-ms", type=positive, default=2)
    parser.add_argument("--helper-period-ms", type=positive, default=0)
    parser.add_argument("--helper-discovery", choices=("task-children", "proc-stat"),
                        default="task-children")
    parser.add_argument("--dotnet")
    parser.add_argument("--boogie-target", type=Path)
    parser.add_argument("--work-dir", type=Path)
    parser.add_argument("--markers", type=Path, required=True)
    parser.add_argument("--samples", type=Path, required=True)
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.command[:1] == ["--"]:
        args.command.pop(0)
    if not args.command:
        parser.error("supply the test command after --")
    if bool(args.dotnet) != bool(args.boogie_target):
        parser.error("--dotnet and --boogie-target require each other")
    if args.helper_discovery == "proc-stat" and (args.helper_period_ms, args.parent_period_ms) != (10, 2):
        parser.error("proc-stat requires the registered helper and parent periods of 10 and 2 ms")
    if args.dotnet and not args.helper_period_ms:
        parser.error("managed tool matching requires --helper-period-ms")
    if args.markers.resolve() == args.samples.resolve() or args.markers.exists():
        parser.error("use fresh, distinct journal paths")
    target = fingerprint_file(args.boogie_target.resolve(strict=True)) if args.boogie_target else None
    args.work_dir = args.work_dir or args.samples.parent
    tools = Tools(args.dotnet, target) if args.helper_period_ms else None
    if args.dotnet and not tools.spec["dotnet"]:
        parser.error("could not resolve the supplied .NET host")
    executable = fingerprint(args.command[0])
    if not executable:
        parser.error("could not resolve the test executable")

    def interrupt(signum, _frame):
        raise KeyboardInterrupt(signal.Signals(signum).name)

    signal.signal(signal.SIGTERM, interrupt)
    with args.samples.open("x", encoding="utf-8", buffering=1) as stream:
        def emit(record):
            stream.write(json.dumps(record, separators=(",", ":")) + "\n")

        status = observe(args, emit, tools, executable)
    return 128 - status if status < 0 else status


if __name__ == "__main__":
    raise SystemExit(main())
