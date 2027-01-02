"""Compare a parked cleanup phase with actual movable-scope cancellation."""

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
PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
RUNTIME = "draft/src/server/native_local_tasks.rs"
ASSIGNMENT = "agent-test-tasks/examples/T33-scheduler-cancellation.md"
CASES = (("body_wait", 0, 0), *product(("none", "cleanup_wait", "destructor"), (1, 2, 4), (0, 1, 2, 4)))


def digest(raw):
    """Identify exact source, compiler or observation bytes."""
    return sha256(raw).hexdigest()


def expect(request_at):
    """Predict lifetime events from the phase where cancellation is delivered."""
    events = ["body_registered", "body_parked"]
    body_cancelled = request_at == "body_wait"
    cleanup_cancelled = request_at == "cleanup_wait"
    destructor_cancelled = request_at == "destructor"
    aborted = body_cancelled or cleanup_cancelled
    if body_cancelled:
        events += ["cancel_body_accepted_once"]
        drop_phase = "body_wait"
    else:
        events += ["body_signaled", "cleanup_registered_result_selected", "cleanup_parked",
                   "obsolete_group_done", "pending_after_obsolete"]
        if cleanup_cancelled:
            events += ["cancel_cleanup_accepted_once"]
            drop_phase = "cleanup_wait"
        else:
            events += ["cleanup_signaled"]
            drop_phase = "returned"
    events += [f"drop_start_{drop_phase}_{int(aborted)}"]
    if not body_cancelled:
        events += ["drop_selected_7"]
    events += ["result_pending_during_drop"]
    if destructor_cancelled:
        events += ["cancel_destructor_accepted_once"]
    events += [f"drop_end_{int(aborted or destructor_cancelled)}",
               "terminal_cancelled" if aborted else "terminal_completed",
               "second_take_refused", "late_request_refused"]
    return events


def replay(compiler, runtime_bytes):
    """Compile the exact runtime, capture both native profiles and challenge the old-wake check."""
    streams, falsifiers = {}, {}
    with TemporaryDirectory(prefix="llmlang-t33-cleanup-") as folder:
        directory = Path(folder)
        runtime = directory / "runtime.rs"
        runtime.write_bytes(runtime_bytes)
        for opt in (0, 3):
            binary = directory / f"probe-{opt}"
            subprocess.run([compiler, "--edition=2021", "-Awarnings", "-C", f"opt-level={opt}",
                            HERE / "probe.rs", "-o", binary],
                           env=os.environ | {"LLMLANG_T33_RUNTIME": str(runtime)}, check=True, timeout=90)
            streams[opt] = subprocess.check_output([binary], timeout=60)
            detector = subprocess.run([binary, "--wrong-interval-control"], timeout=20,
                                      capture_output=True, text=True)
            observed = "cleanup resumed before its matching ready signal"
            assert detector.returncode != 0 and observed in detector.stderr, detector.stderr
            falsifiers[opt] = {"exit": detector.returncode, "detected": observed}
    assert streams[0] == streams[3]
    assert falsifiers[0] == falsifiers[3]
    return streams[0], falsifiers


def inspect(raw):
    """Check full transcripts and the incompatibility with the assignment's frozen cleanup result."""
    counts, histories = Counter(), []
    for line, (request, current, obsolete) in zip(raw.decode().splitlines(), CASES, strict=True):
        applied, wakes, old, trace = line.split()
        assert (applied, int(wakes), int(old)) == (request, current, obsolete)
        events = trace.split(",")
        assert events == expect(request), (request, current, obsolete, events)
        # The assignment ignores additional cancellation once cleanup has started
        # and exposes a selected normal result after a matching cleanup wake and completion.
        finished_result = "terminal_cancelled" if "terminal_cancelled" in events else "terminal_completed"
        premature = "drop_start_cleanup_wait_1" in events and "cleanup_signaled" not in events
        wrong_outcome = premature and "drop_selected_7" in events and finished_result == "terminal_cancelled"
        counts["histories"] += 1
        counts[f"request_{request}"] += 1
        counts[finished_result] += 1
        counts["old_signals"] += obsolete
        counts["histories_with_old_signals"] += obsolete > 0
        counts["current_signals"] += current * (2 if finished_result == "terminal_completed" else 1)
        counts["pending_during_destructor"] += "result_pending_during_drop" in events
        counts["native_cleanup_cancelled_before_matching_wake"] += premature
        counts["wrong_frozen_outcome_under_t33_mapping"] += wrong_outcome
        histories.append({"request_at": request, "current_wake_count": current,
                          "obsolete_wake_count": obsolete, "trace": events})
    assert counts == {
        "histories": 37, "request_none": 12, "request_body_wait": 1, "request_cleanup_wait": 12,
        "request_destructor": 12, "terminal_completed": 24, "terminal_cancelled": 13,
        "old_signals": 63, "histories_with_old_signals": 27, "current_signals": 140,
        "pending_during_destructor": 37, "native_cleanup_cancelled_before_matching_wake": 12,
        "wrong_frozen_outcome_under_t33_mapping": 12,
    }
    return counts, histories


def main():
    """Capture the categorical histories, exact sources and scoped negative control."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rustc", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    raw = subprocess.check_output(("git", "-C", str(ROOT), "show", f"{PIN}:{RUNTIME}"), timeout=30)
    assert raw == (ROOT / RUNTIME).read_bytes()
    trace, falsifiers = replay(args.rustc, raw)
    counts, histories = inspect(trace)
    sources = (Path(__file__), HERE / "probe.rs", ROOT / ASSIGNMENT)
    print(json.dumps({
        "runtime_revision": PIN, "runtime_sha256": digest(raw), "python": platform.python_version(),
        "rustc": subprocess.check_output([args.rustc, "--version"], text=True).strip(),
        "rustc_sha256": digest(args.rustc.read_bytes()), "machine": platform.machine(),
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in sources},
        "counts_per_optimization": counts, "wrong_interval_controls": falsifiers,
        "raw_transcript_sha256": digest(trace), "histories": histories,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
