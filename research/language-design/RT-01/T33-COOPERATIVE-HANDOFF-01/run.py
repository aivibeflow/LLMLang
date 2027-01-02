"""Check protected cooperative cleanup across one physical native worker handoff."""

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
RUNTIME_REVISION = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
FIXTURE_REVISION = "588d62b995bda94fdef2f74e5b04bea874a1e6c8"
RUNTIME = "draft/src/server/native_local_tasks.rs"
PREVIOUS = "research/language-design/RT-01/T33-COOPERATIVE-CLEANUP-01"
GRID = tuple(product((0, 1), (1, 2, 4), (0, 1, 4), (1, 4)))
CONTROLS = {
    "raw-cancel": ["control raw_cancel lost_selected_result_on_destination"],
    "wrong-registration": ["control early_signal destination_registration_replaced",
                           "control refreshed_registration completed_on_destination"],
}


def digest(raw):
    """Identify the exact input, tool or transcript bytes."""
    return sha256(raw).hexdigest()


def archived(revision, path):
    """Read a named file at an immutable Git revision."""
    return subprocess.check_output(("git", "-C", str(ROOT), "show", f"{revision}:{path}"), timeout=30)


def source(work, original):
    """Apply the narrow handoff extension to the exact archived earlier native fixture."""
    probe = work / "probe.rs"
    probe.write_bytes(original)
    args = ("git", "apply", "--no-index")
    patch = HERE / "probe.patch"
    subprocess.run([*args, "--check", patch], cwd=work, check=True, timeout=20)
    subprocess.run([*args, patch], cwd=work, check=True, timeout=20)
    return probe


def replay(compiler, original, raw, generated):
    """Compile the derived fixture against the exact runtime at both optimization levels."""
    outputs, controls = {}, {}
    with TemporaryDirectory(prefix="llmlang-t33-cooperative-handoff-") as temporary:
        work = Path(temporary)
        probe = source(work, original)
        derived = probe.read_bytes()
        if generated is not None:
            generated.write_bytes(derived)
        runtime = work / "runtime.rs"
        runtime.write_bytes(raw)
        for opt in (0, 3):
            binary = work / f"probe-{opt}"
            subprocess.run([compiler, "--edition=2021", "-Awarnings", "-C", f"opt-level={opt}",
                            probe, "-o", binary],
                           env=os.environ | {"LLMLANG_T33_RUNTIME": str(runtime)}, check=True, timeout=90)
            outputs[opt] = subprocess.check_output([binary], timeout=60)
            actual = {name: subprocess.check_output([binary, "--" + name], timeout=15, text=True).splitlines()
                      for name in CONTROLS}
            assert actual == CONTROLS
            controls[opt] = actual
    assert outputs[0] == outputs[3]
    return outputs[0], controls, digest(derived)


def inspect(raw, previous):
    """Use an independent phase expectation and compare the projected old and new observations."""
    counts, histories = Counter(), []
    for line, settings, original in zip(raw.decode().splitlines(), GRID, previous, strict=True):
        *measured, worker = line.split()
        *params, body, selected, handoff, cleanup, finished, destructor, result, terminal = map(int, measured)
        assert tuple(params) == settings and worker == "moved"
        cancel, requests, old, current = settings
        choice = -1 if cancel else 7
        assert (body, selected, handoff, cleanup, finished, destructor, result, terminal) == (
            cancel, choice, 0, 0, 1, 0, choice, 0)
        subject = {
            "body_cancelled": bool(cancel), "requesters_per_group": requests,
            "old_signals": old, "signals_per_ready_group": current,
            "accepted": {"body": body, "cleanup": cleanup, "destructor": destructor, "terminal": terminal},
            "selected": selected, "finished_cleanup": bool(finished), "published": result,
        }
        assert subject == original, settings
        histories.append(subject | {"handoff_accepted": handoff, "distinct_cleanup_worker": True})
        counts.update({
            "histories": 1, "moved_to_distinct_worker": 1, "same_projected_receipt": 1,
            "handoff_requests_refused": requests - handoff, "destination_cleanup_requests_refused": requests - cleanup,
            "accepted_body_requests": body, "published_cancelled": result == -1, "published_completed": result == 7,
            "histories_with_source_wakes_after_handoff": old > 0, "source_wakes_after_handoff": old,
        })
    assert counts == {
        "histories": 36, "moved_to_distinct_worker": 36, "same_projected_receipt": 36,
        "handoff_requests_refused": 84, "destination_cleanup_requests_refused": 84,
        "accepted_body_requests": 18, "published_cancelled": 18, "published_completed": 18,
        "histories_with_source_wakes_after_handoff": 24, "source_wakes_after_handoff": 60,
    }
    return counts, histories


def main():
    """Replay the handoff extension and archive exact source and observation identities."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rustc", type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    raw = archived(RUNTIME_REVISION, RUNTIME)
    assert raw == (ROOT / RUNTIME).read_bytes()
    original = archived(FIXTURE_REVISION, f"{PREVIOUS}/probe.rs")
    previous_raw = archived(FIXTURE_REVISION, f"{PREVIOUS}/evidence.json")
    previous = json.loads(previous_raw)
    assert digest(original) == previous["sources_sha256"][f"{PREVIOUS}/probe.rs"]
    assert digest(raw) == previous["runtime_sha256"]
    assert digest(args.rustc.read_bytes()) == previous["rustc_sha256"]
    output, controls, derived = replay(args.rustc, original, raw, args.generated)
    counts, histories = inspect(output, previous["histories"])
    paths = (Path(__file__), HERE / "probe.patch")
    print(json.dumps({
        "runtime_revision": RUNTIME_REVISION, "runtime_sha256": digest(raw),
        "base_fixture_revision": FIXTURE_REVISION, "base_probe_sha256": digest(original),
        "base_evidence_sha256": digest(previous_raw), "derived_probe_sha256": derived,
        "python": platform.python_version(), "machine": platform.machine(), "rustc": previous["rustc"],
        "rustc_sha256": previous["rustc_sha256"],
        "git": subprocess.check_output(["git", "--version"], text=True).strip(),
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in paths},
        "output_sha256": digest(output), "controls_by_optimization": controls,
        "counts_per_optimization": counts, "histories": histories,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
