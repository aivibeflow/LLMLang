"""Measure the optional two-grant pinned probe, without Cargo or timing assertions.

Run python3 draft/build/server/tests/measure_pinned_heavy.py --opt 3.
Set RUSTC to a real rustc executable if it is not on PATH. Each invocation
builds once and reports one fixed-work run for uniform and fair-share. The
interval CPU samples are the dispatcher charge, including terminal slices.
Overrun is the amount above the configured quantum. Foreground service
includes the work-start notifications. Its wall delay starts at admission
and includes worker startup. These are observations of this workload and
host, with no threshold or inference about weighted throughput.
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
    args = parser.parse_args()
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
        subprocess.run([
            binary, "--ignored", "--nocapture", "--exact",
            "native_local_tasks::__llmlang_local_tasks::pinned_fiber::measure_two_pinned_heavy_grants",
        ], check=True, timeout=30)


if __name__ == "__main__":
    main()
