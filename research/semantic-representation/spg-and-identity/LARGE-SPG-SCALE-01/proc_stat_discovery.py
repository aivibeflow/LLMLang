"""Read-only, bounded discovery of a launched process's verifier descendants."""

from collections import Counter
from contextlib import ExitStack, contextmanager
from dataclasses import asdict, dataclass
import os
import re

AMENDMENT = "47367616e4207f134737f23616bcd06d8aefc708"
CAPS = {"entries": 1024, "pids": 768, "edges": 16, "candidates": 16, "elapsed_ns": 12_000_000}
DIRECTORY_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_CLOEXEC | os.O_NOFOLLOW
RSS = re.compile(rb"^VmRSS:[ \t]+(\d+) kB$", re.MULTILINE)


@dataclass(frozen=True)
class Process:
    pid: int
    parent_pid: int
    start_ticks: int


@contextmanager
def open_directory(name, parent=None):
    fd = os.open(name, DIRECTORY_FLAGS, dir_fd=parent)
    try:
        yield fd
    finally:
        os.close(fd)


def read_at(directory, name, count=-1):
    fd = os.open(name, os.O_RDONLY | os.O_CLOEXEC | os.O_NOFOLLOW, dir_fd=directory)
    with os.fdopen(fd, "rb") as stream:
        return stream.read(count)


def identity_at(directory, expected_pid):
    return parse_identity(read_at(directory, "stat", 4096), expected_pid)


def index_identity(directory, name):
    # This stat-only lookup proposes an identity. Observation opens and
    # retains the candidate and every ancestor individually.
    fd = os.open(name + "/stat", os.O_RDONLY | os.O_CLOEXEC | os.O_NOFOLLOW, dir_fd=directory)
    try:
        return parse_identity(os.read(fd, 4096), int(name))
    finally:
        os.close(fd)


def parse_identity(row, expected_pid):
    beginning = row.index(b" (")
    end = row.rindex(b") ")
    pid = int(row[:beginning])
    if pid != expected_pid or beginning >= end:
        raise ValueError("unexpected stat PID or process field")
    fields = row[end + 2:].split()
    if len(fields) < 20:
        raise ValueError("incomplete process identity")
    identity = Process(pid, int(fields[1]), int(fields[19]))
    if identity.parent_pid < 0 or identity.start_ticks < 0:
        raise ValueError("invalid stat identity")
    return identity


def proposed_chain(index, pid, root):
    """Return the full leaf-to-root chain, or an aggregate failure category."""
    chain = []
    seen = set()
    while pid > 0:
        if pid in seen:
            return None, "cycle"
        if pid not in index:
            return None, "missing_ancestor"
        if len(chain) > CAPS["edges"]:
            return None, "depth_limit"
        item = index[pid]
        chain.append(item)
        if pid == root.pid:
            return (chain, None) if item == root else (None, "root_mismatch")
        seen.add(pid)
        pid = item.parent_pid
    return None, None


class Discovery:
    """Hold the test process directory and use transient stat-only snapshots."""

    def __init__(self, proc, root, clock):
        self.proc = proc
        self.root = root
        self.clock = clock
        self.stack = ExitStack()

    def __enter__(self):
        try:
            self.directory = self.stack.enter_context(open_directory(self.proc))
            self.root_fd = self.stack.enter_context(open_directory(str(self.root.pid), self.directory))
            if identity_at(self.root_fd, self.root.pid) != self.root:
                raise ValueError("test process identity changed before discovery")
        except BaseException:
            self.stack.close()
            raise
        return self

    def __exit__(self, *args):
        self.stack.close()

    def snapshot(self, deadline):
        index = {}
        counts = Counter()
        reason = None
        with os.scandir(self.directory) as entries:
            for entry in entries:
                if self.clock() >= deadline:
                    reason = "enumeration_time"
                    break
                if counts["entries"] >= CAPS["entries"]:
                    reason = "entry_limit"
                    break
                counts["entries"] += 1
                if not entry.name.isascii() or not entry.name.isdecimal():
                    continue
                if counts["pids"] >= CAPS["pids"]:
                    reason = "pid_limit"
                    break
                counts["pids"] += 1
                pid = int(entry.name)
                if pid in index:
                    reason = "duplicate_pid"
                    break
                try:
                    index[pid] = index_identity(self.directory, entry.name)
                except (OSError, ValueError):
                    counts["unreadable_stat"] += 1
        if self.clock() >= deadline and reason is None:
            reason = "enumeration_time"
        return index, counts, reason

    def read_candidate(self, chain, identify, started, deadline):
        with ExitStack() as stack:
            directories = [stack.enter_context(open_directory(str(item.pid), self.directory))
                           for item in chain[:-1]]
            directories.append(self.root_fd)

            def read_chain():
                return [identity_at(directory, item.pid)
                        for directory, item in zip(directories, chain)]

            pre_start = self.clock()
            before_chain = read_chain()
            if before_chain != chain:
                return None, "changed_ancestry"
            role = identify(directories[0])
            pre_end = self.clock()
            if pre_end >= deadline:
                return None, "candidate_time"
            if role is None:
                return None, None
            before = self.clock()
            status = read_at(directories[0], "status")
            after = self.clock()
            post_start = self.clock()
            after_chain = read_chain()
            after_role = identify(directories[0]) if after_chain == chain else None
            post_end = self.clock()
            if post_end > deadline:
                return None, "candidate_time"
            if after_chain != chain:
                return None, "changed_ancestry"
            if after_role != role:
                return None, "changed_role"
            rss = RSS.search(status)
            if rss is None:
                return None, "missing_rss"
            return {
                "kind": "reading", **{key: role[key] for key in ("role", "role_match", "exe")},
                "process": asdict(chain[0]), "ancestry": [asdict(item) for item in chain[1:]],
                "before_ns": before, "after_ns": after, "rss_kib": int(rss[1]),
                "discovery": {
                    "sweep_start_ns": started,
                    "before": {"start_ns": pre_start, "end_ns": pre_end, "role": role,
                               "chain": [asdict(item) for item in before_chain]},
                    "after": {"start_ns": post_start, "end_ns": post_end, "role": after_role,
                              "chain": [asdict(item) for item in after_chain]},
                },
            }, None

    def scan(self, identify):
        start = self.clock()
        deadline = start + CAPS["elapsed_ns"]
        records = []
        try:
            index, counts, limited = self.snapshot(deadline)
        except OSError:
            index, counts, limited = {}, Counter(), "namespace_unreadable"
        omissions = Counter()
        if counts["unreadable_stat"]:
            omissions["unreadable_stat"] = counts["unreadable_stat"]
        if not limited and index.get(self.root.pid) != self.root:
            limited = "root_mismatch"
        if not limited:
            for pid in sorted(index):
                if pid == self.root.pid:
                    continue
                if self.clock() >= deadline:
                    limited = "candidate_time"
                    break
                chain, reason = proposed_chain(index, pid, self.root)
                if reason:
                    omissions[reason] += 1
                if chain is None:
                    continue
                if counts["candidates"] >= CAPS["candidates"]:
                    limited = "candidate_limit"
                    break
                counts["candidates"] += 1
                try:
                    reading, reason = self.read_candidate(chain, identify, start, deadline)
                except (OSError, ValueError):
                    reading, reason = None, "unavailable_candidate"
                if reason == "candidate_time":
                    limited = reason
                    break
                if reason:
                    omissions[reason] += 1
                if reading:
                    records.append(reading)
        return {
            "kind": "discovery_sweep", "start_ns": start, "end_ns": self.clock(),
            "entries": counts["entries"], "pids": counts["pids"], "indexed": len(index),
            "candidates": counts["candidates"], "reads": len(records),
            "limited": limited, "omissions": dict(omissions),
        }, records
