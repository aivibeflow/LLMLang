"""Check allocator transfer and pressure outcomes across a provider subset."""
import argparse
from hashlib import sha256
import json
from math import lcm
import os
from pathlib import Path
import platform
import random
import resource
import subprocess
import tempfile

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
ROOT = Path(__file__).resolve().parents[4]
PROBE = ROOT / "research/runtime-and-systems/RT-25/ALLOCATOR-CONCURRENT-01/probe.rs"
BINDINGS = ROOT / "research/runtime-and-systems/PROTOTYPES/ALLOCATOR-COMPAT-01/probe.rs"
PROVIDERS = ("glibc", "jemalloc", "mimalloc", "gperftools")
SIZES = (24, 96, 300, 1024, 4096, 32768, 65536)
COUNTS = (1, 4)
CAPS = (96, 192)
SEED = 2526
TRIALS = 3


def expected(producers):
    """Derive weighted totals by grouping tickets with the same size and tag."""
    packets, bytes_total, checksum = producers * 1024, 0, 0
    period = lcm(len(SIZES), 256)
    for producer in range(producers):
        for start in range(min(period, 1024)):
            count = 1 + (1023 - start) // period
            size = SIZES[(start + producer) % len(SIZES)]
            tag = (31 * producer + 13 * start) % 256
            weighted_positions = count * (producer * 1024 + start + 1)
            weighted_positions += period * count * (count - 1) // 2
            bytes_total += count * size
            checksum += weighted_positions * (1 + size + tag)
    return {"count": packets, "payload_bytes": bytes_total, "checksum": checksum}


def run(args, binary):
    env = {key: value for key, value in os.environ.items()
           if not key.startswith(("LD_PRELOAD", "MALLOC_", "MIMALLOC_", "TCMALLOC_", "GLIBC_TUNABLES"))}
    env |= {"LC_ALL": "C", "PYTHONHASHSEED": "1"}
    flags = ["--edition", "2021", "-O", "-D", "warnings"]
    subprocess.run([args.rustc, *flags, PROBE, "-o", binary], env=env, check=True, timeout=120)
    rustc = subprocess.check_output([args.rustc, "--version", "--verbose"], env=env, text=True).splitlines()
    if "commit-hash: 4eb161250e340c8f48f66e2b929ef4a5bed7c181" not in rustc:
        raise ValueError("expected the published Rust 1.85.1 pin")
    libraries = {name: getattr(args, name).resolve() for name in PROVIDERS}

    def invoke(provider, mode, value, preexec=None):
        library = libraries[provider]
        selected = env if provider == "glibc" else env | {"LD_PRELOAD": str(library)}
        result = subprocess.run([binary, library, mode, *value], env=selected, capture_output=True,
                                text=True, timeout=45, preexec_fn=preexec)
        if result.returncode or result.stderr:
            return {"exit": result.returncode, "stderr": result.stderr}
        return {"exit": 0, **json.loads(result.stdout)}

    order = random.Random(SEED)
    transfer = []
    for trial in range(TRIALS):
        cases = [(provider, count) for provider in PROVIDERS for count in COUNTS]
        order.shuffle(cases)
        for provider, count in cases:
            observed = invoke(provider, "churn", [str(count)])
            measures = {key: observed.get(key) for key in expected(count)}
            transfer.append({"trial": trial, "provider": provider, "producers": count,
                             "process_exit": observed["exit"], "stderr": observed.get("stderr"),
                             "observations": measures,
                             "matches": observed["exit"] == 0 and measures == expected(count)})

    pressure = []
    for provider in PROVIDERS:
        for cap in CAPS:
            def limit():
                resource.setrlimit(resource.RLIMIT_AS, (cap * 2**20, cap * 2**20))
                resource.setrlimit(resource.RLIMIT_CORE, (0, 0))

            pressure.append({"provider": provider, "cap_mib": cap,
                             "observation": invoke(provider, "address-limit", [], limit)})

    def digest(path):
        return sha256(path.read_bytes()).hexdigest()

    return {"baseline": BASELINE, "platform": platform.platform(), "python": platform.python_version(),
            "rustc": rustc, "available_cpu_affinity": sorted(os.sched_getaffinity(0)),
            "seed": SEED, "trials": TRIALS, "compiler_flags": flags,
            "probe_sha256": {path.name: digest(path) for path in (PROBE, BINDINGS)},
            "executable_sha256": digest(binary),
            "providers": {name: {"filename": path.name, "elf_sha256": digest(path)}
                          for name, path in libraries.items()},
            "expected_transfer": {count: expected(count) for count in COUNTS},
            "transfer": transfer, "pressure": pressure}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("output", "rustc", *PROVIDERS):
        parser.add_argument(f"--{option}", type=Path, required=True)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="allocator-", dir=args.output.resolve().parent) as temporary:
        ledger = run(args, Path(temporary) / "probe")
    args.output.write_text(json.dumps(ledger, indent=2) + "\n", encoding="utf-8")
    if not all(row["matches"] for row in ledger["transfer"]):
        raise SystemExit(1)
