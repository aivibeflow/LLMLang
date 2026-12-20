#!/usr/bin/env python3
"""Compare real threaded waker activity with a finite poll-order oracle."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
RUNTIME = "draft/src/server/native_local_tasks.rs"
ASSIGNMENT = "agent-test-tasks/examples/T33-scheduler-cancellation.md"
VARIANTS = tuple(product(range(2), (1, 2, 4), (0, 1, 2, 4), (1, 2, 4)))


def digest(data):
    """Return the SHA-256 of exact input or result bytes."""
    return sha256(data).hexdigest()


def expect(early):
    """Model each visible phase with one current ready event per interval."""
    first = "current1_before_return" if early else "current1_after_return"
    return ["poll1", first, "poll2", "old_while_second_waits",
            "current2_after_return", "poll3", "drop_before_ready",
            "ready_after_drop", "terminal_unchanged"]


def replay(compiler):
    """Compile the exact runtime at O0 and O3, with a falsifying wake control."""
    get = subprocess.check_output
    raw = get(["git", "show", f"{BASE}:{RUNTIME}"], cwd=ROOT, timeout=30)
    assert raw == (ROOT / RUNTIME).read_bytes()
    outputs = []
    controls = {}
    with TemporaryDirectory(prefix="llmlang-t33-threaded-wake-") as scratch:
        directory = Path(scratch)
        local = directory / "runtime.rs"
        local.write_bytes(raw)
        for level in (0, 3):
            binary = directory / f"probe-{level}"
            subprocess.run([str(compiler), "--edition=2021", "-Awarnings",
                            "-C", f"opt-level={level}", str(HERE / "probe.rs"), "-o", str(binary)],
                           env=os.environ | {"LLMLANG_T33_RUNTIME": str(local)},
                           check=True, timeout=90)
            outputs.append(get([str(binary)], timeout=40, text=True))
            fault = subprocess.run([str(binary), "--wrong-interval-control"], timeout=15,
                                   capture_output=True, text=True)
            assert fault.returncode != 0
            assert "stale wake resumed the second interval" in fault.stderr, fault.stderr
            controls[level] = {"wrong_current_interval_refused": True, "exit_status": fault.returncode}
    assert outputs[0] == outputs[1]
    return outputs[0], digest(raw), controls


def observed(output):
    """Check all complete visible transcripts against the independent finite oracle."""
    rows = []
    counts = Counter()
    for raw, inputs in zip(output.splitlines(), VARIANTS, strict=True):
        *settings, events = raw.split()
        assert tuple(map(int, settings)) == inputs
        early, first, old, second = inputs
        trace = events.split(",")
        assert trace == expect(early)
        counts["cases"] += 1
        counts["first_wake_before_return" if early else "first_wake_after_return"] += 1
        counts["old_unique_cases"] += old > 0
        counts["threaded_current_waker_invocations"] += first + second
        counts["threaded_old_invocations_while_parked"] += old
        counts["threaded_terminal_waker_invocations"] += old + second
        rows.append({"first_signal_before_return": bool(early), "first_signal_count": first,
                     "obsolete_signal_count": old, "second_signal_count": second, "trace": trace})
    return counts, rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rustc", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    output, runtime, controls = replay(args.rustc)
    counts, rows = observed(output)
    paths = [Path(__file__), HERE / "probe.rs", ROOT / ASSIGNMENT]
    print(json.dumps({"baseline": BASE, "runtime_sha256": runtime, "machine": platform.machine(),
                      "python": platform.python_version(),
                      "rustc": subprocess.check_output([str(args.rustc), "--version"], text=True).strip(),
                      "rustc_sha256": digest(args.rustc.read_bytes()),
                      "sources_sha256": {str(p.relative_to(ROOT)): digest(p.read_bytes()) for p in paths},
                      "counts_per_optimization": counts, "falsifying_control": controls,
                      "raw_transcript_sha256": digest(output.encode()), "histories": rows},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
