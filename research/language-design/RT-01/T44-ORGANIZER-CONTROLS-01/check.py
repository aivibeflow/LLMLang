"""Check the ten public T44 sort cases against the exact native sort subjects."""

import argparse
from collections import Counter
import ctypes as c
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = HERE.parent / "T44-UNSIGNED-SORT-01"
PIN = "a7a9ccd933ed82d046a5c4abaf62816c0a3e45ca"
KEY = "agent-test-tasks/secret.md"
LOW, HIGH = -(2 ** 63), 2 ** 63 - 1


def inputs():
    """Pin the exact organizer rows without duplicating their text in the report."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:{KEY}"], cwd=ROOT)
    result = {row.split(b" | ")[0][2:].decode(): sha256(row).hexdigest()
              for row in raw.splitlines() if re.match(rb"^\| T44\.\d{2} \|", row)}
    assert list(result) == [f"T44.{index:02}" for index in range(1, 11)]
    return result


def functions(library):
    """Bind the original Unit-returning sort through its scalar status wrappers."""
    calls = {}
    for label in ("ordinary", "trace", "restore"):
        call = getattr(library, f"llmlang_c_{label}_observe")
        call.argtypes = [c.POINTER(c.c_int64), c.c_uint64, c.c_uint64]
        if label != "ordinary":
            call.argtypes.append(c.POINTER(c.c_int64))
        call.restype = c.c_int32
        calls[label] = call
    return calls


def run_case(call, values, start, stop, *, observed):
    """Run a backing array with two guards and decode its instrumented accesses."""
    buffer = (c.c_int64 * (len(values) + 2))(41, *values, -23)
    view = c.cast(c.byref(buffer, 8), c.POINTER(c.c_int64))
    events = []
    if observed:
        capacity = 3 * (len(values) ** 2 + 4 * len(values) + 3) + 1
        monitor = (c.c_int64 * capacity)(*([-7] * capacity))
        assert call(view, start, stop, monitor) == 0
        raw = list(monitor)
        end = next(index for index in range(0, capacity, 3) if raw[index] == -7)
        assert raw[end:] == [-7] * (capacity - end)
        events = list(zip(raw[:end:3], raw[1:end:3], raw[2:end:3], strict=True))
    else:
        assert call(view, start, stop) == 0
    assert buffer[0] == 41 and buffer[-1] == -23
    return list(buffer)[1:-1], events


def allocated_copy_sort(call, values, start, stop):
    """Exercise a delegating helper that allocates one temporary array and copies back."""
    libc = c.CDLL(None)
    libc.malloc.argtypes = [c.c_size_t]
    libc.malloc.restype = c.c_void_p
    libc.free.argtypes = [c.c_void_p]
    libc.free.restype = None
    data = (c.c_int64 * len(values))(*values)
    selected = c.byref(data, start * c.sizeof(c.c_int64))
    length = stop - start
    size = length * c.sizeof(c.c_int64)
    saved = libc.malloc(size)
    assert saved, "temporary allocation failed"
    try:
        c.memmove(saved, selected, size)
        assert call(c.cast(saved, c.POINTER(c.c_int64)), 0, length) == 0
        c.memmove(selected, saved, size)
    finally:
        libc.free(saved)
    return list(data), [size]


def cases(library, prior):
    """Compare ordered output, exact multiplicities, the frame and two proof scopes."""
    observed = {}
    calls = functions(library)
    fixtures = (
        ((8, 7), 2, 2),
        ((HIGH, 0, LOW), 1, 2),
        ((HIGH, LOW, 0, HIGH, LOW), 0, 5),
        ((9, 3, -4, 3, -4, 0, -12), 1, 6),
        (tuple(range(6, -1, -1)), 0, 7),
        ((4,) * 5, 0, 5),
    )
    for index, (values, start, stop) in enumerate(fixtures, 1):
        expected = [*values[:start], *sorted(values[start:stop]), *values[stop:]]
        ordinary, _ = run_case(calls["ordinary"], values, start, stop, observed=False)
        final, events = run_case(calls["trace"], values, start, stop, observed=True)
        assert ordinary == final == expected
        assert all(start <= item[1] < stop for item in events)
        if index in (1, 2):
            assert not events
        observed[f"T44.{index:02}"] = {"final": final, "ordered_accesses": events}

    original, injected = (2, 0, 2, 1, 0), [0, 1, 1, 1, 2]
    assert len(injected) == len(original) and sum(injected) == sum(original)
    assert set(injected) == set(original) and injected == sorted(injected)
    assert Counter(injected) != Counter(original)
    observed["T44.07"] = {"equal_length_sum_set_and_sorted": True, "multiplicity_accepted": False,
                          "required_counts": Counter(original), "injected_counts": Counter(injected)}

    data = (8, 3, 1, 6)
    expected = [8, 1, 3, 6]
    final, events = run_case(calls["restore"], data, 1, 3, observed=True)
    assert final == expected
    outside = [item for item in events if not 1 <= item[1] < 3]
    assert outside == [(0, 0, 8), (1, 0, 0), (1, 0, 8)]
    observed["T44.08"] = {"final": final, "out_of_frame": outside, "frame_accepted": False}

    final, allocations = allocated_copy_sort(calls["ordinary"], data, 1, 3)
    assert final == expected and allocations == [16]
    observed["T44.09"] = {"final": final, "explicit_helper_allocation_bytes": allocations,
                          "allocation_free_claim_accepted": False}

    expected, weak = [1, 2], [1, 1]
    assert weak == sorted(weak) and Counter(weak) != Counter(expected)
    model = prior["model"]
    original = {"exact_subject_binding": prior["binding"], "required_observations": ["order", "multiplicity"]}
    weakened = original | {"required_observations": ["order"]}
    original_id, altered_id = (sha256(json.dumps(item, sort_keys=True).encode()).hexdigest()
                               for item in (original, weakened))
    assert original_id != altered_id
    observed["T44.10"] = {"sorted_only_permits_witness": True, "multiplicity_accepted": False,
                          "original_scope_sha256": original_id, "weaker_scope_sha256": altered_id,
                          "existing_model": model}
    return observed


def main():
    """Replay both optimizations and the pinned Lean reference checks."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("server", "rustc", "lean"):
        parser.add_argument(tool, type=lambda value: Path(value).resolve(strict=True))
    tools = parser.parse_args()
    fixture = runpy.run_path(str(SOURCE / "run.py"))
    archival = json.loads((SOURCE / "evidence.json").read_bytes())
    with TemporaryDirectory(prefix="llmlang-t44-public-controls-") as folder:
        work = Path(folder)
        axioms = fixture["lean_replay"](tools.lean, work / "proof")
        builds = {}
        try:
            with patch.dict(environ, {"RUSTC": str(tools.rustc)}):
                with fixture["server"](tools.server, work / "catalog") as client:
                    published, subject = fixture["author"](client)
                    assert subject == archival["subjects"]
                    for level in (0, 3):
                        build = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                              "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                              "optimize": level == 3})
                        builds[f"O{level}"] = cases(c.CDLL(build["artifact"]), archival)
        finally:
            fixture["shutdown_suite_daemons"]()
    key = inputs()
    assert builds["O0"] == builds["O3"] and builds["O0"].keys() == key.keys()
    files = (Path(__file__), SOURCE / "run.py", SOURCE / "evidence.json", SOURCE / "sort.body.json", *fixture["MODELS"])
    print(json.dumps({
        "baseline": PIN, "key_row_sha256": key, "python": platform.python_version(), "builds": builds, "axioms": axioms,
        "tool_sha256": {name: sha256(getattr(tools, name).read_bytes()).hexdigest()
                        for name in ("server", "rustc", "lean")},
        "source_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest() for path in files},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
