#!/usr/bin/env python3
"""Replay the RT-25 bounded producer/consumer fixture with macOS libmalloc."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import random
import statistics
import subprocess
from tempfile import TemporaryDirectory

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
PROBE = "research/runtime-and-systems/RT-25/ALLOCATOR-CONCURRENT-01/probe.rs"
BINDINGS = "research/runtime-and-systems/PROTOTYPES/ALLOCATOR-COMPAT-01/probe.rs"
SIZES = (24, 96, 300, 1024, 4096, 32768, 65536)
PROVIDER = "/usr/lib/system/libsystem_malloc.dylib"


def read(path):
    return subprocess.check_output(["git", "show", f"{BASELINE}:{path}"])


def darwin_source(source):
    # Retain the producer/consumer code and timed interval. Linux-specific
    # occupancy, affinity and process pressure are outside this replay.
    imports = source.split("mod bindings {", 1)[0]
    imports = imports.replace("use std::path::Path;\n", "").replace(
        "use std::time::{Duration, Instant};", "use std::time::Instant;"
    )
    limits = source[source.index("const SIZES:"):source.index("const CHUNK:")]
    workload = source[source.index("fn size("):source.index('    let peak = resident("VmHWM");')]
    return imports + """
mod bindings {
    #![allow(dead_code)]
    include!("bindings.rs");

    pub fn check(expected: &str) {
        for symbol in [
            malloc as *const c_void, calloc as *const c_void, realloc as *const c_void,
            free as *const c_void, posix_memalign as *const c_void,
        ] {
            assert_eq!(provider(symbol), expected);
        }
    }
}
""" + limits + workload + r'''
    println!(
        "{{\"count\":{count},\"payload_bytes\":{byte_count},\"checksum\":{checksum},\"elapsed_ns\":{elapsed}}}"
    );
}

fn main() {
    let mut args = std::env::args().skip(1);
    let expected = args.next().unwrap();
    let producers = args.next().unwrap().parse().unwrap();
    assert!(matches!(producers, 1 | 4));
    bindings::check(&expected);
    churn(producers);
}
'''


def expected(workers):
    lengths = []
    terms = []
    for position in range(1024 * workers):
        worker, ticket = divmod(position, 1024)
        size = SIZES[(worker + ticket) % len(SIZES)]
        byte = (31 * worker + 13 * ticket) % 256
        lengths.append(size)
        terms.append((position + 1) * (1 + size + byte))
    return {"count": len(lengths), "payload_bytes": sum(lengths), "checksum": sum(terms)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rustc", default="rustc")
    parser.add_argument("--seed", type=int, default=251218)
    parser.add_argument("--trials", type=int, default=9)
    args = parser.parse_args()
    if platform.system() != "Darwin" or args.trials < 2:
        parser.error("requires macOS and at least two fresh processes per cell")
    environment = {key: value for key, value in os.environ.items()
                   if not key.startswith(("DYLD_", "Malloc", "MALLOC_"))}
    fixture, binding = read(PROBE), read(BINDINGS)
    adapted = darwin_source(fixture.decode()).encode()
    with TemporaryDirectory(prefix="rt25-darwin-") as directory:
        root = Path(directory)
        (root / "probe.rs").write_bytes(adapted)
        (root / "bindings.rs").write_bytes(binding)
        executable = root / "probe"
        flags = ["--edition", "2021", "-O", "-D", "warnings"]
        subprocess.run([args.rustc, *flags, str(root / "probe.rs"), "-o", str(executable)],
                       env=environment, check=True, timeout=90)
        negative = subprocess.run([executable, "wrong-provider.dylib", "1"],
                                  env=environment, capture_output=True, text=True, timeout=30)
        assert negative.returncode != 0 and PROVIDER in negative.stderr
        rows = []
        generator = random.Random(args.seed)
        for block in range(args.trials):
            order = [1, 4]
            generator.shuffle(order)
            for position, workers in enumerate(order):
                output = subprocess.check_output([executable, PROVIDER, str(workers)],
                                                 env=environment, text=True, timeout=45)
                result = json.loads(output)
                assert {field: result[field] for field in expected(workers)} == expected(workers)
                assert result["elapsed_ns"] > 0
                rows.append({"block": block, "position": position, "producers": workers, **result})
    summaries = {}
    for number in (1, 4):
        rates = [row["count"] * 1000 / row["elapsed_ns"] for row in rows
                 if row["producers"] == number]
        summaries[number] = {"n": len(rates), "median_million_per_second": statistics.median(rates),
                             "min_million_per_second": min(rates), "max_million_per_second": max(rates)}
    print(json.dumps({
        "baseline": BASELINE,
        "sha256": {path: hashlib.sha256(data).hexdigest()
                   for path, data in [(PROBE, fixture), (BINDINGS, binding), ("adapted_probe.rs", adapted)]},
        "platform": platform.platform(), "python": platform.python_version(),
        "cpu": subprocess.check_output(["sysctl", "-n", "machdep.cpu.brand_string"], text=True).strip(),
        "rustc": subprocess.check_output([args.rustc, "-vV"], env=environment, text=True).strip(),
        "rustc_flags": flags, "seed": args.seed, "trials": args.trials,
        "provider": PROVIDER, "negative_status": negative.returncode,
        "negative_stderr": negative.stderr, "samples": rows, "summary": summaries,
    }, indent=2))


if __name__ == "__main__":
    main()
