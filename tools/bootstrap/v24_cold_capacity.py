"""Check whether the one-shot cold v24 Cargo build can safely start."""

from pathlib import Path
import shutil

from bootstrap_conformance import require


GIB = 1024 ** 3
MIN_RAM = 5 * GIB
MIN_TARGET = 2 * GIB
COMPILERS = {"cargo", "rustc", "rust-lld", "cc1", "cc1plus", "ld.lld"}


def available_ram(proc, cgroup):
    for line in (proc / "meminfo").read_text().splitlines():
        if line.startswith("MemAvailable:"):
            _, amount, unit = line.split()
            require(unit == "kB" and int(amount) >= 0, "invalid available RAM metric")
            host = int(amount) * 1024
            break
    else:
        require(False, "available RAM is not reported")

    # The enclosing cgroup can impose a smaller budget than the host.
    membership = proc / "self/cgroup"
    groups = []
    if membership.exists():
        for line in membership.read_text().splitlines():
            if line.startswith("0::/"):
                path = cgroup / line[4:]
                if path.is_relative_to(cgroup):
                    groups = [path, *path.parents]
                break
    budget = host
    for group in groups:
        if not group.is_relative_to(cgroup):
            break
        limit = group / "memory.max"
        used = group / "memory.current"
        if limit.is_file() and used.is_file():
            value = limit.read_text().strip()
            if value != "max":
                budget = min(budget, max(0, int(value) - int(used.read_text().strip())))
    return host, budget


def competing_compilers(proc):
    active = []
    for process in proc.iterdir():
        if not process.name.isdecimal():
            continue
        try:
            name = (process / "comm").read_text().strip()
        except (FileNotFoundError, ProcessLookupError):
            continue
        if name in COMPILERS:
            active.append({"pid": int(process.name), "command": name})
    return sorted(active, key=lambda item: item["pid"])


def snapshot(output, *, proc=Path("/proc"), cgroup=Path("/sys/fs/cgroup")):
    host, ram = available_ram(proc, cgroup)
    parent = output.parent
    free = shutil.disk_usage(parent).free
    running = competing_compilers(proc)
    blocked = []
    if ram < MIN_RAM:
        blocked.append("available RAM below 5 GiB")
    if free < MIN_TARGET:
        blocked.append("target volume free space below 2 GiB")
    if running:
        blocked.append("another compiler or Cargo is running")
    return {"host_available_ram_bytes": host, "available_ram_bytes": ram, "minimum_ram_bytes": MIN_RAM,
            "target_volume": str(parent), "target_free_bytes": free, "minimum_target_free_bytes": MIN_TARGET,
            "competing_processes": running, "blocked_by": blocked, "capacity_ready": not blocked}
