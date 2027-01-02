"""Replay T43 public controls with both admissible midpoint rules and targeted faults."""

import argparse
import ctypes as c
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = HERE.parent / "T43-UNSIGNED-SEARCH-01"
PIN = "b9efeb0a"
KEY = "agent-test-tasks/secret.md"
LOW, HIGH = -(1 << 63), (1 << 63) - 1


def identities():
    """Pin the existing public case rows without restating their key text in the receipt."""
    pin = subprocess.check_output(["git", "rev-parse", PIN], cwd=ROOT, text=True).strip()
    body = subprocess.check_output(["git", "show", f"{pin}:{KEY}"], cwd=ROOT)
    rows = re.findall(rb"^\| (T43\.\d\d) \| [^\n]+$", body, re.M)
    assert rows == [f"T43.{i:02}".encode() for i in range(1, 11)]
    return pin, {line.split(b" | ")[0][2:].decode(): sha256(line).hexdigest()
                 for line in body.splitlines() if line.startswith(b"| T43.")}


def publish_inputs(source):
    """Create one valid lower-midpoint control and one erroneous upper-bound update."""
    authored = source["sources"]()
    signature, body = authored["search"]
    midpoint = "lo + (hi - lo) / 2u64"
    upper = "hi = middle;"
    assert body.count(midpoint) == body.count(upper) == 1
    authored["lower_middle"] = signature, body.replace(midpoint, "lo + (hi - lo - 1u64) / 2u64")
    authored["discard_preceding"] = signature, body.replace(upper, "hi = middle - 1u64;")
    return authored


def observe(source, library, backing, start, length, key, expected):
    """Read a real subview and independently compare matching indices and the trace."""
    oracle = [i for i, value in enumerate(backing[start:start + length]) if value == key]
    assert expected in (oracle or [source["MISSING"]])
    assert all(a <= b for a, b in zip(backing[start:start + length], backing[start + 1:start + length]))
    data = (c.c_int64 * len(backing))(*backing)
    pointer = c.cast(c.byref(data, 8 * start), c.POINTER(c.c_int64))
    marker = source["MISSING"]
    output = (c.c_uint64 * (3 * length + 2))(*([marker] * (3 * length + 2)))
    plain = source["observation"](library, "search")(pointer, length, key)
    traced = source["observation"](library, "traced")(pointer, length, key, output)
    raw = list(output)
    first_unused = raw.index(marker)
    assert first_unused % 3 == 0 and raw[first_unused:] == [marker] * (len(raw) - first_unused)
    entries = list(zip(raw[:first_unused:3], raw[1:first_unused:3], raw[2:first_unused:3], strict=True))
    assert source["validate_trace"](entries, backing[start:start + length], key) == expected
    assert plain == traced == expected and tuple(data) == backing
    return {"result": None if plain == marker else plain, "probes": entries, "valid_indices": oracle}


def controls(source, library, artifact):
    """Replay the ten controls, including exact native faults and a separate interval witness."""
    missing = source["MISSING"]
    reference = {
        "T43.01": ((HIGH,), 0, 0, HIGH, missing),
        "T43.02": ((LOW,), 0, 1, LOW, 0),
        "T43.03": ((HIGH,), 0, 1, LOW, missing),
        "T43.04": ((LOW, -9, -9, 0, HIGH), 0, 5, HIGH, 4),
        "T43.05": ((-7, -1, 0, 0, 2, 9), 0, 6, 0, 3),
        "T43.06": ((-10, -9, 1, 4, 8, 17, 18), 2, 4, 8, 2),
        "T43.07": ((-2, -2, 1, 1, 6), 0, 5, 0, missing),
        "T43.08": ((4,), 0, 1, 5, missing),
        "T43.09": ((2, 4, 7), 0, 3, 2, 0),
        "T43.10": ((5, 5, 5), 0, 3, 5, 1),
    }
    cases = {name: observe(source, library, *case) for name, case in reference.items()}
    lower = source["observation"](library, "lower_middle")((c.c_int64 * 6)(-7, -1, 0, 0, 2, 9), 6, 0)
    assert lower == 2 and lower in cases["T43.05"]["valid_indices"]
    cases["T43.05"]["lower_middle_result"] = lower
    assert 2 + cases["T43.06"]["result"] == 4
    cases["T43.06"]["backing_index_for_comparison"] = reference["T43.06"][1] + cases["T43.06"]["result"]
    assert cases["T43.07"]["result"] is None and not cases["T43.07"]["valid_indices"]
    cases["T43.07"]["insertion_position_rejected"] = 2

    initial = (0, 1)
    middle = initial[0] + (initial[1] - initial[0]) // 2
    stalled_interval = (middle, initial[1])
    assert 4 < 5 and stalled_interval == initial
    try:
        subprocess.run([sys.executable, "-B", str(SOURCE / "run.py"), "--stall", str(artifact)],
                       check=True, capture_output=True, timeout=1.5)
    except subprocess.TimeoutExpired as error:
        assert error.stdout == b"entering native loop\n"
    else:
        raise AssertionError("the stalled native control returned")
    cases["T43.08"].update({"repeated_interval": stalled_interval, "native_control": "deadline expired"})

    faulty = source["observation"](library, "discard_preceding")((c.c_int64 * 3)(2, 4, 7), 3, 2)
    assert faulty == missing
    first_probe = cases["T43.09"]["probes"][0][2]
    assert first_probe == 1
    cases["T43.09"].update({"faulty_result": None, "faulty_upper_after_first_probe": first_probe - 1})
    duplicate_values = reference["T43.10"][0]
    strict = all(a < b for a, b in zip(duplicate_values, duplicate_values[1:]))
    assert not strict
    cases["T43.10"]["strict_increase_covers_fixture"] = strict
    return cases


def main():
    """Replay exact source identities, mathematical controls and both native optimizations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", "lean"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    tools = parser.parse_args()
    source = runpy.run_path(str(SOURCE / "run.py"))
    prior = json.loads((SOURCE / "evidence.json").read_bytes())
    pin, rows = identities()
    with TemporaryDirectory(prefix="llmlang-t43-organizer-") as folder:
        directory = Path(folder)
        axioms = source["check_lean"](tools.lean, directory / "proof")
        builds = {}
        try:
            with patch.dict(environ, {"RUSTC": str(tools.rustc)}):
                with source["server"](tools.server, directory / "catalog") as client:
                    published, subjects = source["publish"](client, publish_inputs(source))
                    for name, original in prior["subjects"]["functions"].items():
                        assert subjects["functions"][name] == original
                    for level in (0, 3):
                        built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                             "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                             "optimize": level == 3})
                        artifact = Path(built["artifact"])
                        builds[f"O{level}"] = controls(source, c.CDLL(str(artifact)), artifact)
        finally:
            source["shutdown_suite_daemons"]()
    assert builds["O0"] == builds["O3"] and builds["O0"].keys() == rows.keys()
    files = (Path(__file__), SOURCE / "run.py", SOURCE / "evidence.json", SOURCE / "search.body.json",
             SOURCE / "Unsigned.lean", source["P02"])
    print(json.dumps({
        "python": platform.python_version(), "baseline": pin, "public_key_rows_sha256": rows,
        "axioms": axioms, "subjects": {name: row["implementation"] for name, row in subjects["functions"].items()},
        "builds": builds, "sources_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest()
                                             for path in files},
        "tools_sha256": {name: sha256(getattr(tools, name).read_bytes()).hexdigest()
                         for name in ("server", "rustc", "lean")},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
