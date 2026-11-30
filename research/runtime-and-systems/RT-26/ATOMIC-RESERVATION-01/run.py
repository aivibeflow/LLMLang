"""Build and run the RT-26 probe, retaining individual process observations."""

import argparse
import hashlib
import json
import os
import platform
import random
import subprocess
import tempfile
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE = ("mutex", "packed")
WORKERS = (1, 2, 4, 8)
REPETITIONS = 11
ATTEMPTS = 1_000_000
SPEND_ATTEMPTS = 1_000
ORDER_SEED = 26
FLAGS = ["-std=c11", "-O3", "-Wall", "-Wextra", "-Werror", "-pthread"]


def output(*command, timeout=60):
    return subprocess.check_output(command, text=True, timeout=timeout).strip()


def read_optional(path):
    file = Path(path)
    return file.read_text().strip() if file.is_file() else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cc", default="cc")
    parser.add_argument("--output", type=Path, default=HERE / "observations.json")
    args = parser.parse_args()
    cpu = Path("/proc/cpuinfo").read_text().splitlines()
    evidence = {
        "started_utc": datetime.now(timezone.utc).isoformat(),
        "base_commit": output("git", "-C", str(HERE), "rev-parse", "HEAD"),
        "source_sha256": {
            name: hashlib.sha256((HERE / name).read_bytes()).hexdigest()
            for name in ("probe.c", "run.py", "plot.py")
        },
        "environment": {
            "kernel": platform.release(),
            "architecture": platform.machine(),
            "cpu_model": next(line.split(":", 1)[1].strip()
                              for line in cpu if line.startswith("model name")),
            "allowed_cpus": sorted(os.sched_getaffinity(0)),
            "cpu_max": read_optional("/sys/fs/cgroup/cpu.max"),
            "cpu_stat_before": read_optional("/sys/fs/cgroup/cpu.stat"),
            "libc": platform.libc_ver(),
            "python": platform.python_version(),
            "compiler": output(args.cc, "--version").splitlines()[0],
        },
        "build_command": [args.cc, *FLAGS, "probe.c", "-o", "<tmp>/probe", "-latomic"],
        "parameters": {
            "limits_root_group_nested_direct": [5, 4, 4, 4],
            "workers": WORKERS,
            "repetitions": REPETITIONS,
            "attempts_per_worker": ATTEMPTS,
            "spend_attempts_per_worker": SPEND_ATTEMPTS,
            "order_seed": ORDER_SEED,
            "process_timeout_seconds": 60,
        },
        "checks": {"partial": {}, "serial_orders": {}, "spend": []},
        "warmups": [],
        "samples": [],
    }
    with tempfile.TemporaryDirectory(prefix="rt26-atomic-") as temp:
        binary = str(Path(temp) / "probe")
        subprocess.run([args.cc, *FLAGS, "probe.c", "-o", binary, "-latomic"],
                       cwd=HERE, check=True, timeout=60)

        def probe(*params):
            return json.loads(output(binary, *map(str, params)))

        evidence["capability"] = probe("capability")
        modes = BASE if evidence["capability"]["uint64_lock_free"] else ("mutex",)
        evidence["checks"]["per_node"] = probe("per-node")

        def group_run(mode, workload, workers, attempts):
            result = probe(mode, workload, workers, attempts)
            return {"mode": mode, "workers": workers, "attempts": workers * attempts,
                    **result}

        for mode in modes:
            evidence["checks"]["partial"][mode] = probe(mode, "partial")
            evidence["checks"]["serial_orders"][mode] = probe(mode, "serial-orders")
            for workers in WORKERS:
                evidence["checks"]["spend"].append(
                    group_run(mode, "spend", workers, SPEND_ATTEMPTS))
                evidence["warmups"].append(group_run(mode, "cycle", workers, ATTEMPTS))

        order = random.Random(ORDER_SEED)
        cases = [(mode, workers) for mode in modes for workers in WORKERS]
        for repetition in range(1, REPETITIONS + 1):
            order.shuffle(cases)
            for mode, workers in cases:
                result = group_run(mode, "cycle", workers, ATTEMPTS)
                evidence["samples"].append({"repetition": repetition, **result})

    evidence["environment"]["cpu_stat_after"] = read_optional("/sys/fs/cgroup/cpu.stat")
    evidence["finished_utc"] = datetime.now(timezone.utc).isoformat()
    args.output.write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    main()
