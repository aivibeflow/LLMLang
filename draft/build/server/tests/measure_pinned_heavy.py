"""Measure the optional two-grant pinned probe, without Cargo or timing assertions.

Run python3 draft/build/server/tests/measure_pinned_heavy.py --opt 3 --seed 7 --repeat 3.
Set RUSTC to a real rustc executable if it is not on PATH. Build once and
repeat the same seeded workload under uniform and fair-share. Four pinned
jobs share two permits, and the reserved foreground task starts with two
jobs queued. Each group has one short and one long job. The seed varies
their placement and iteration counts, not operating-system scheduling.

Group CPU service sums actual dispatcher interval charges, including terminal
slices. Overrun is CPU time above the configured quantum, including terminal
overrun. Foreground service includes work-start notifications. First-dispatch
wall delay starts at admission and includes thread startup. These measurements
carry no timing threshold or inference about weighted throughput.
"""

import argparse
import json
import os
from pathlib import Path
import platform
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--opt", choices=("0", "3"), default="3")
    parser.add_argument("--seed", type=int, default=0, help="unsigned 64-bit workload seed")
    parser.add_argument("--repeat", type=int, choices=range(1, 9), default=1)
    args = parser.parse_args()
    if not 0 <= args.seed < 2**64:
        parser.error("--seed must fit an unsigned 64-bit integer")
    if (platform.system(), platform.machine()) != ("Linux", "x86_64"):
        parser.error("the pinned measurement requires Linux x86-64")

    source = Path(__file__).resolve().parents[3] / "src/server"
    rustc = os.environ.get("RUSTC", "rustc")
    version = subprocess.check_output([rustc, "--version"], text=True, timeout=10).strip()
    print(f"optimization={args.opt} compiler={version}", flush=True)
    with tempfile.TemporaryDirectory(prefix="llmlang-heavy-clock-") as directory:
        root = Path(directory)
        harness = root / "measure.rs"
        harness.write_text("".join(
            f"#[path = {json.dumps(str(source / (module + '.rs')))}] mod {module};\n"
            for module in ("native_fiber_stack", "native_local_tasks", "heavy_policy")
        ), encoding="utf-8")
        binary = root / "measure"
        subprocess.run([
            rustc, "--edition=2021", "--test", "-A", "dead_code",
            "--cfg", "llmlang_stackful", "--cfg", "llmlang_heavy_policy_probe",
            "--cfg", "llmlang_heavy_clock_measure", "-C", f"opt-level={args.opt}",
            harness, "-o", binary,
        ], check=True, timeout=60)
        environment = {**os.environ, "LLMLANG_HEAVY_MEASURE_SEED": str(args.seed)}
        for repeat in range(1, args.repeat + 1):
            print(f"repeat={repeat} seed={args.seed}", flush=True)
            subprocess.run([
                binary, "--ignored", "--nocapture", "--exact",
                "native_local_tasks::__llmlang_local_tasks::pinned_fiber::measure_two_pinned_heavy_grants",
            ], check=True, timeout=30, env=environment)


if __name__ == "__main__":
    main()
