"""Check a phase-aware cooperative cancellation prototype on the pinned native executor."""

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
GRID = tuple(product((0, 1), (1, 2, 4), (0, 1, 4), (1, 4)))
CONTROLS = {
    "raw-cancel": ["control raw_cancel lost_selected_result"],
    "wrong-registration": ["control early_signal refreshed_registration_required",
                           "control refreshed_registration completed_selected_result"],
}


def digest(raw):
    """Identify exact source, compiler or transcript bytes."""
    return sha256(raw).hexdigest()


def replay(compiler, raw):
    """Build identical pinned runtime sources and run the positive grid and control cases."""
    outputs, controls = {}, {}
    with TemporaryDirectory(prefix="llmlang-t33-cooperative-cleanup-") as temporary:
        directory = Path(temporary)
        runtime = directory / "runtime.rs"
        runtime.write_bytes(raw)
        for opt in (0, 3):
            binary = directory / f"probe-{opt}"
            subprocess.run([compiler, "--edition=2021", "-Awarnings", "-C", f"opt-level={opt}",
                            HERE / "probe.rs", "-o", binary],
                           env=os.environ | {"LLMLANG_T33_RUNTIME": str(runtime)}, check=True, timeout=90)
            outputs[opt] = subprocess.check_output([binary], timeout=60)
            actual = {name: subprocess.check_output([binary, "--" + name], timeout=15, text=True).splitlines()
                      for name in CONTROLS}
            assert actual == CONTROLS
            controls[opt] = actual
    assert outputs[0] == outputs[3]
    return outputs[0], controls


def expected(settings):
    """Project the T33 requirements for a parked body and one protected cleanup wait."""
    body_cancel, _, _, _ = settings
    selected = -1 if body_cancel else 7
    return (body_cancel, selected, 0, 1, 0, selected, 0)


def inspect(raw):
    """Check the native grid with a separately written expected boundary and exact counts."""
    counts, histories = Counter(), []
    for line, settings in zip(raw.decode().splitlines(), GRID, strict=True):
        *params, body, selected, cleanup, finished, destructor, result, terminal = map(int, line.split())
        assert tuple(params) == settings
        assert (body, selected, cleanup, finished, destructor, result, terminal) == expected(settings)
        body_cancel, requesters, obsolete, ready = settings
        counts.update({
            "histories": 1,
            "cancelled_after_cleanup": result == -1,
            "completed_after_cleanup": result == 7,
            "accepted_parked_body_requests": body,
            "duplicate_body_requests_refused": (requesters - body) if body_cancel else 0,
            "cleanup_requests_refused": requesters - cleanup,
            "destructor_requests_refused": requesters - destructor,
            "terminal_requests_refused": requesters - terminal,
            "obsolete_wake_deliveries": obsolete,
            "histories_with_obsolete_wake": obsolete > 0,
            "matching_ready_deliveries": ready if body_cancel else 2 * ready,
        })
        histories.append({
            "body_cancelled": bool(body_cancel), "requesters_per_group": requesters,
            "old_signals": obsolete, "signals_per_ready_group": ready,
            "accepted": {"body": body, "cleanup": cleanup, "destructor": destructor, "terminal": terminal},
            "selected": selected, "finished_cleanup": bool(finished), "published": result,
        })
    assert counts == {
        "histories": 36, "cancelled_after_cleanup": 18, "completed_after_cleanup": 18,
        "accepted_parked_body_requests": 18, "duplicate_body_requests_refused": 24,
        "cleanup_requests_refused": 84, "destructor_requests_refused": 84,
        "terminal_requests_refused": 84, "obsolete_wake_deliveries": 60,
        "histories_with_obsolete_wake": 24, "matching_ready_deliveries": 135,
    }
    return counts, histories


def main():
    """Capture source provenance, reproducible native outcomes and two mechanism controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rustc", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    raw = subprocess.check_output(("git", "-C", str(ROOT), "show", f"{PIN}:{RUNTIME}"), timeout=30)
    assert raw == (ROOT / RUNTIME).read_bytes()
    output, controls = replay(args.rustc, raw)
    counts, history = inspect(output)
    sources = [Path(__file__), HERE / "probe.rs", ROOT / ASSIGNMENT]
    print(json.dumps({
        "runtime_revision": PIN, "runtime_sha256": digest(raw), "python": platform.python_version(),
        "machine": platform.machine(), "rustc_sha256": digest(args.rustc.read_bytes()),
        "rustc": subprocess.check_output([args.rustc, "--version"], text=True).strip(),
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in sources},
        "raw_output_sha256": digest(output), "controls_by_optimization": controls,
        "counts_per_optimization": counts, "histories": history,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
