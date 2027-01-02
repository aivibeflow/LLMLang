"""Compare exact Linux allocator providers under bounded allocation churn."""

import argparse
from datetime import datetime, timezone
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
from random import Random
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROVIDERS = ("glibc", "jemalloc", "gperftools", "google")
SIZES = {"small": (16, 32, 64, 128, 256, 512),
         "mixed": (64, 256, 1024, 4096, 8192, 16384)}
WORKERS = (1, 2, 4, 8)
BATCH, ROUNDS, WARM, TOUCH_STRIDE, PAUSE_MS = 4096, 64, 4, 4096, 50
TIMEOUT = 60
TRIM_TUNABLE = "glibc.malloc.trim_threshold=-1"
FLAGS = ["-std=c11", "-O3", "-fno-builtin-malloc", "-fno-builtin-free",
         "-Wall", "-Wextra", "-Werror", "-pthread"]


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def run(*argv, **kwargs):
    result = subprocess.run(argv, check=True, capture_output=True, text=True,
                            timeout=TIMEOUT, **kwargs)
    if result.stderr:
        raise RuntimeError(result.stderr)
    return result.stdout.strip()


def optional(path):
    try:
        return Path(path).read_text().strip()
    except FileNotFoundError:
        return None


def measure(args, scratch):
    paths = {name: getattr(args, name).resolve(strict=True) for name in PROVIDERS}
    clean = {key: value for key, value in os.environ.items()
             if key not in ("LD_PRELOAD", "LD_AUDIT", "LD_LIBRARY_PATH")
             and not key.startswith(("TCMALLOC_", "GPERFTOOLS_", "MALLOC_", "GLIBC_TUNABLES"))}
    clean["LC_ALL"] = "C"
    binary = scratch / "churn"
    run(args.cc, *FLAGS, HERE / "churn.c", "-o", binary, "-ldl", env=clean)
    cases = [(provider, profile, ownership, workers)
             for provider, profile, ownership, workers
             in product(PROVIDERS, SIZES, ("local", "handoff"), WORKERS)
             if ownership != "handoff" or workers != 1]
    payloads = {(profile, workers): sum(sizes[(index + owner) % len(sizes)]
                for owner in range(workers) for index in range(BATCH))
                for profile, sizes in SIZES.items() for workers in WORKERS}

    evidence = {
        "base_commit": run("git", "-C", HERE, "rev-parse", "HEAD", env=clean),
        "started_utc": datetime.now(timezone.utc).isoformat(),
        "sources_sha256": {name: digest(HERE / name) for name in ("churn.c", "run.py")},
        "executable_sha256": digest(binary),
        "build_command": [args.cc, *FLAGS, "churn.c", "-o", "<scratch>/churn", "-ldl"],
        "environment": {
            "kernel": platform.release(),
            "architecture": platform.machine(),
            "cpu_model": next(line.partition(":")[2].strip()
                              for line in Path("/proc/cpuinfo").read_text().splitlines()
                              if line.startswith("model name")),
            "worker_cpus": args.cpus,
            "allowed_cpus": sorted(os.sched_getaffinity(0)),
            "cpu_max": optional("/sys/fs/cgroup/cpu.max"),
            "memory_max": optional("/sys/fs/cgroup/memory.max"),
            "cpu_stat_before": optional("/sys/fs/cgroup/cpu.stat"),
            "compiler": run(args.cc, "--version", env=clean).splitlines()[0],
            "libc": run("getconf", "GNU_LIBC_VERSION", env=clean),
            "python": platform.python_version(),
        },
        "providers": {name: {"filename": path.name, "sha256": digest(path),
                             "bytes": path.stat().st_size}
                      for name, path in paths.items()},
        "parameters": {"trials": args.trials, "order_seed": args.seed, "workers": WORKERS,
                       "size_classes_bytes": SIZES, "batch_per_worker": BATCH,
                       "warmup_rounds": WARM, "timed_rounds": ROUNDS,
                       "touch_stride_bytes": TOUCH_STRIDE, "post_free_pause_ms": PAUSE_MS,
                       "child_timeout_seconds": TIMEOUT, "glibc_diagnostic_tunable": TRIM_TUNABLE},
        "samples": [],
        "glibc_trim_diagnostic": [],
    }

    def sample_case(provider, profile, ownership, workers, env):
        pins = [str(args.cpus[i % len(args.cpus)]) for i in range(workers)]
        binding, raw = run(binary, profile, ownership, str(workers), *pins, env=env).splitlines()
        sample = json.loads(raw)
        if Path(binding).resolve() != paths[provider]:
            raise ValueError((provider, binding))
        if (sample["ops"] != workers * BATCH * ROUNDS
                or sample["live_payload_bytes"] != payloads[profile, workers]
                or not 0 < sample["alloc_touch_ns"] <= workers * sample["elapsed_ns"]
                or any(value <= 0 for key, value in sample.items() if key.endswith("_rss_kib"))
                or min(sample["minor_faults"], sample["major_faults"]) < 0
                or sample["per_cpu_caches"] not in ((0, 1) if provider == "google" else (-1,))):
            raise ValueError((provider, profile, ownership, workers, sample))
        return {"provider": provider, "profile": profile, "ownership": ownership,
                "workers": workers, **sample}

    order = Random(args.seed)
    for trial in range(1, args.trials + 1):
        order.shuffle(cases)
        for provider, profile, ownership, workers in cases:
            env = clean if provider == "glibc" else {**clean, "LD_PRELOAD": str(paths[provider])}
            sample = sample_case(provider, profile, ownership, workers, env)
            evidence["samples"].append({"trial": trial, **sample})

    for trial in range(1, args.trials + 1):
        for trim in order.sample(("default", "disabled"), 2):
            env = clean if trim == "default" else {**clean, "GLIBC_TUNABLES": TRIM_TUNABLE}
            sample = sample_case("glibc", "mixed", "local", 2, env)
            evidence["glibc_trim_diagnostic"].append({"trial": trial, "trim": trim, **sample})

    evidence["environment"]["cpu_stat_after"] = optional("/sys/fs/cgroup/cpu.stat")
    evidence["finished_utc"] = datetime.now(timezone.utc).isoformat()
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in PROVIDERS:
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--cc", default="cc")
    parser.add_argument("--cpus", type=int, nargs=2, required=True)
    parser.add_argument("--trials", type=int, default=7)
    parser.add_argument("--seed", type=int, default=2530)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if len(set(args.cpus)) != 2 or not set(args.cpus) <= os.sched_getaffinity(0):
        parser.error("select two distinct allowed logical CPUs")
    if args.trials < 1:
        parser.error("trials must be positive")
    with TemporaryDirectory(prefix="rt25-churn-") as scratch:
        result = measure(args, Path(scratch))
    args.output.write_text(json.dumps(result, indent=2) + "\n")


if __name__ == "__main__":
    main()
