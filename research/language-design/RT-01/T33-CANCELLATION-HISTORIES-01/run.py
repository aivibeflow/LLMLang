"""Record and independently linearize a bounded native cancellation/selection history."""

import argparse
from collections import Counter
from dataclasses import dataclass, replace
from functools import cache
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RUNTIME_REVISION = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
PROBE_REVISION = "588d62b995bda94fdef2f74e5b04bea874a1e6c8"
RUNTIME = "draft/src/server/native_local_tasks.rs"
BASE = "research/language-design/RT-01/T33-COOPERATIVE-CLEANUP-01"
SETTINGS = (
    *(("race", requesters, trial) for requesters in (1, 2, 4) for trial in range(12)),
    *((mode, 1, trial) for mode in ("cancel_first", "select_first") for trial in range(4)),
)


@dataclass(frozen=True)
class Operation:
    """One invocation/completion interval in the native trace."""

    name: str
    start: int
    end: int
    result: int


def digest(content):
    """Pin exact bytes without storing launcher paths."""
    return sha256(content).hexdigest()


def read(revision, path):
    """Read an exact source from immutable Git history."""
    return subprocess.check_output(("git", "-C", str(ROOT), "show", f"{revision}:{path}"), timeout=30)


def pinned_tools():
    """Read the runtime and baseline probe and verify earlier publication digests."""
    runtime = read(RUNTIME_REVISION, RUNTIME)
    probe = read(PROBE_REVISION, f"{BASE}/probe.rs")
    base = json.loads(read(PROBE_REVISION, f"{BASE}/evidence.json"))
    assert digest(runtime) == base["runtime_sha256"]
    assert digest(probe) == base["sources_sha256"][f"{BASE}/probe.rs"]
    return runtime, probe, base


def replay(compiler, repeat_count, generated):
    """Compile both native optimizations and retain each nondeterministic stream separately."""
    runtime, old_probe, base = pinned_tools()
    assert digest(compiler.read_bytes()) == base["rustc_sha256"]
    output = {}
    with TemporaryDirectory(prefix="llmlang-t33-history-") as scratch_dir:
        scratch = Path(scratch_dir)
        runtime_source = scratch / "runtime.rs"
        runtime_source.write_bytes(runtime)
        probe = scratch / "probe.rs"
        probe.write_bytes(old_probe)
        subprocess.run(["git", "apply", "--no-index", HERE / "probe.patch"], cwd=scratch,
                       check=True, timeout=30)
        derived = probe.read_bytes()
        if generated is not None:
            generated.write_bytes(derived)
        for opt in (0, 3):
            binary = scratch / f"probe-{opt}"
            subprocess.run([compiler, "--edition=2021", "-Awarnings", "-C", f"opt-level={opt}", probe,
                            "-o", binary], env=os.environ | {"LLMLANG_T33_RUNTIME": str(runtime_source)},
                           timeout=90, check=True)
            output[str(opt)] = [subprocess.check_output([binary], text=True, timeout=70)
                                for _ in range(repeat_count)]
    return {
        "runtime_revision": RUNTIME_REVISION,
        "runtime_sha256": digest(runtime), "probe_revision": PROBE_REVISION, "base_probe_sha256": digest(old_probe),
        "derived_probe_sha256": digest(derived), "compiler": base["rustc"], "compiler_sha256": base["rustc_sha256"],
        "python": platform.python_version(), "machine": platform.machine(),
        "sources_sha256": {path.name: digest(path.read_bytes()) for path in (Path(__file__), HERE / "probe.patch")},
        "streams": output,
    }


def parse(raw, requesters):
    """Check that each declared operation has one matched invocation and response."""
    starts, records = {}, {}
    for index, token in enumerate(raw.split(",")):
        name, phase, *return_value = token.split(":")
        if phase == "start":
            assert name not in starts and not return_value
            starts[name] = index
        else:
            assert phase == "end" and len(return_value) == 1 and name in starts and name not in records
            records[name] = Operation(name, starts[name], index, int(return_value[0]))
    assert set(starts) == set(records) == {"ready", "select", "late", *(f"cancel{i}" for i in range(requesters))}
    return tuple(records[name] for name in sorted(records))


def step(operation, state):
    """Sequential observation model of the cooperative selection boundary."""
    requested, ready, selected = state
    if operation.name == "ready":
        return (requested, True, selected) if operation.result == 0 else None
    if operation.name == "select":
        if selected is not None or not (requested or ready):
            return None
        outcome = -1 if requested else 7
        return (requested, ready, outcome) if operation.result == outcome else None
    accepted = not requested and selected is None
    return (requested or accepted, ready, selected) if operation.result == int(accepted) else None


def linearize(operations):
    """Find a legal sequential witness that preserves completed-before-invoked order."""
    full = (1 << len(operations)) - 1
    constraints = [
        sum(1 << prior for prior, other in enumerate(operations) if other.end < operation.start)
        for operation in operations
    ]

    @cache
    def seek(mask, state):
        """Explore enabled operation choices and cache equivalent remaining searches."""
        if mask == full:
            return ()
        for index, operation in enumerate(operations):
            slot = 1 << index
            if mask & slot or constraints[index] & ~mask:
                continue
            after = step(operation, state)
            if after is not None:
                tail = seek(mask | slot, after)
                if tail is not None:
                    return (operation.name, *tail)
        return None

    return seek(0, (False, False, None))


def negative_controls(operations):
    """Check two falsified variants without changing their observed real-time constraints."""
    flipped = tuple(replace(op, result=7 if op.result == -1 else -1) if op.name == "select" else op
                    for op in operations)
    late_accepted = tuple(replace(op, result=1) if op.name == "late" else op for op in operations)
    assert linearize(flipped) is None
    assert linearize(late_accepted) is None


def inspect(stream):
    """Check every native interval and preserve ordered events, witnesses and totals."""
    counts = Counter()
    rows = []
    for raw, expected in zip(stream.splitlines(), SETTINGS, strict=True):
        mode, actors, repeat, selected, timeline = raw.split()
        assert (mode, int(actors), int(repeat)) == expected
        operations = parse(timeline, int(actors))
        indexed = {op.name: op for op in operations}
        selection = indexed["select"]
        assert selection.result == int(selected)
        witness = linearize(operations)
        assert witness is not None, raw
        active = [op for op in operations if op.name.startswith("cancel")]
        overlap = sum(cancel.start < selection.end and selection.start < cancel.end for cancel in active)
        if mode != "race":
            assert overlap == 1
            assert selection.result == (-1 if mode == "cancel_first" else 7)
            negative_controls(operations)
        counts.update({"histories": 1, f"{mode}_histories": 1,
                       "completed": selection.result == 7, "cancelled": selection.result == -1,
                       "cancel_selection_overlap": overlap > 0,
                       "forged_controls_rejected": 2 if mode != "race" else 0})
        rows.append({"mode": mode, "requesters": int(actors), "repeat": int(repeat), "published": int(selected),
                     "events": timeline.split(","), "cancel_selection_overlap": overlap,
                     "linearization_witness": list(witness)})
    assert counts["histories"] == 44 and counts["forged_controls_rejected"] == 16
    return {"counts": dict(counts), "histories": rows, "stdout_sha256": digest(stream.encode())}


def check_evidence(raw):
    """Re-adjudicate the archived event streams without invoking the scheduler."""
    assert set(raw["streams"]) == {"0", "3"}
    assert len(raw["streams"]["0"]) == len(raw["streams"]["3"]) > 0
    return {opt: [inspect(stream) for stream in streams] for opt, streams in raw["streams"].items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("rustc", type=lambda path: Path(path).resolve(strict=True), nargs="?")
    parser.add_argument("--repeats", type=int, default=2)
    parser.add_argument("--generated", type=Path)
    parser.add_argument("--check", type=Path)
    args = parser.parse_args()
    if args.check:
        assert args.rustc is None and args.generated is None
        acquired = json.loads(args.check.read_bytes())
        assert check_evidence(acquired) == acquired["judgments"]
        print(json.dumps({opt: [run["counts"] for run in records]
                          for opt, records in acquired["judgments"].items()}, sort_keys=True, indent=2))
    else:
        assert args.rustc is not None and args.repeats > 0
        acquired = replay(args.rustc, args.repeats, args.generated)
        print(json.dumps(acquired | {"judgments": check_evidence(acquired)}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
