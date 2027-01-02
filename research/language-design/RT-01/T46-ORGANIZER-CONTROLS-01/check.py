"""Replay the ten public T46 rows with exact native AVL and traversal subjects."""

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
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = HERE.parent / "T46-AVL-TREE-01"
PIN = "06dec79e39cf0f50f569fb8d732ebfd4c3b85297"
LOW, HIGH = -(1 << 31), (1 << 31) - 1


def leaf(key):
    """Construct one key with two empty children."""
    return key, None, None


def key_rows():
    """Bind every public control to its pinned source-row bytes."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    rows = {row.split(b" | ")[0][2:].decode(): sha256(row).hexdigest()
            for row in raw.splitlines() if re.match(rb"^\| T46\.\d{2} \|", row)}
    assert list(rows) == [f"T46.{i:02}" for i in range(1, 11)]
    return rows


def routes(library):
    """Bind the normal native insertion and in-order scanner."""
    ptr = c.POINTER(c.c_int64)
    insert, scan = library.llmlang_c_insert, library.llmlang_c_scan
    insert.argtypes, insert.restype = (ptr, ptr, c.c_int64, c.c_int32), c.c_int64
    scan.argtypes, scan.restype = (ptr, c.c_int64, ptr), c.c_uint64
    return insert, scan


def scan_result(scan, view, root, nodes):
    """Check the exact written sequence and untouched output suffix."""
    output = (c.c_int64 * (nodes + 2))(*([2147483648] * (nodes + 2)))
    visited = scan(view, root, output)
    assert 0 <= visited <= nodes and list(output[visited:]) == [2147483648] * (nodes + 2 - visited)
    return list(output[:visited]), visited


def inserted(source, insert, scan, tree, key, wanted):
    """Check exact shape, caches, owned cells and the separate count observation."""
    before = []
    root = source["pack"](tree, before)
    count = len(before) // 5
    buffer = (c.c_int64 * (5 * (count + 1) + 2))(71, *before, 0, 0, 0, 0, 0, -31)
    view = c.cast(c.byref(buffer, 8), c.POINTER(c.c_int64))
    used = c.c_int64(count)
    new = insert(view, c.byref(used), root, key)
    cells = list(buffer)[1:-1]
    actual, failures = source["unpack"](cells, used.value, new)
    assert actual == wanted and not any(failures.values())
    assert (buffer[0], buffer[-1]) == (71, -31)
    entered = key not in source["inorder"](tree)
    assert used.value == count + int(entered)
    if not entered:
        assert new == root and cells[:count * 5] == before
    snapshot = tuple(buffer)
    ordered, observed = scan_result(scan, view, new, used.value)
    assert ordered == sorted(set(source["inorder"](tree)) | {key})
    assert tuple(buffer) == snapshot and observed == used.value
    return {"shape": actual, "allocated": entered, "keys": ordered, "count": observed,
            "height": source["height"](actual), "cells": cells[:used.value * 5], "root": new}


def controls(source, library, subjects):
    """Replay rotations and distinguish stale caches, mechanical count and decreasing recursion."""
    insert, scan = routes(library)
    initial = (4, (2, leaf(1), leaf(3)), (6, leaf(5), None))
    rotated = (
        (None, LOW, leaf(LOW)),
        ((30, (20, leaf(10), leaf(25)), leaf(40)), 5, (20, (10, leaf(5), None), (30, leaf(25), leaf(40)))),
        ((20, leaf(10), (30, leaf(25), leaf(40))), 50, (30, (20, leaf(10), leaf(25)), (40, None, leaf(50)))),
        ((50, (20, leaf(10), leaf(30)), leaf(70)), 25, (30, (20, leaf(10), leaf(25)), (50, None, leaf(70)))),
        ((20, leaf(10), (50, leaf(30), leaf(70))), 35, (30, (20, leaf(10), None), (50, leaf(35), leaf(70)))),
        (initial, 7, (4, (2, leaf(1), leaf(3)), (6, leaf(5), leaf(7)))),
    )
    result = {f"T46.{i:02}": inserted(source, insert, scan, *row) for i, row in enumerate(rotated, 1)}
    assert scan_result(scan, None, -1, 0) == ([], 0)
    result["T46.01"]["empty_scan"] = [[], 0]
    six = result["T46.06"]
    assert six["height"] == source["height"](initial) == 3 and six["count"] == 7
    damaged = six["cells"].copy()
    damaged[six["root"] * 5 + 3] = source["size"](initial)
    try:
        source["unpack"](damaged, 7, six["root"])
    except AssertionError:
        six["stale_size_cache_rejected"] = True
    else:
        raise AssertionError("stale ancestor size was accepted")

    original_cells = []
    original_root = source["pack"](initial, original_cells)
    values, count = scan_result(scan, (c.c_int64 * len(original_cells))(*original_cells), original_root, 6)
    count_only = 2 * source["size"](initial[1]) + 1
    assert values == list(range(1, 7)) and count == 6 and count_only == 7
    result["T46.07"] = {"keys": values, "count": count, "wrong_count_for_same_sequence": count_only}
    duplicate = (5, (2, None, leaf(4)), leaf(9))
    result["T46.08"] = inserted(source, insert, scan, duplicate, 4, duplicate)
    assert not result["T46.08"]["allocated"]
    result["T46.09"] = inserted(source, insert, scan, (0, leaf(LOW), leaf(HIGH)), HIGH - 1,
                                (0, leaf(LOW), (HIGH, leaf(HIGH - 1), None)))

    narrow = (2, leaf(1), leaf(3))
    cells = []
    root = source["pack"](narrow, cells)
    values, count = scan_result(scan, (c.c_int64 * len(cells))(*cells), root, 3)
    old = subjects["objects"]["scan"]["body"]
    edge = "scan(cells, right,"
    assert old.count(edge) == 1
    changed = old.replace(edge, "scan(cells, root,")
    assert changed != old and values == [1, 2, 3] and count == 3
    rank = source["size"](narrow)
    result["T46.10"] = {"keys": values, "count": count, "same_node_rank_before_after": [rank, rank],
                        "strict_decrease": False, "original_scan_sha256": sha256(old.encode()).hexdigest(),
                        "changed_scan_sha256": sha256(changed.encode()).hexdigest()}
    return result


def main():
    """Retain exact reference identities and deterministic outcomes for both builds."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc"):
        cli.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    tools = cli.parse_args()
    source = runpy.run_path(str(SOURCE / "run.py"))
    prior = json.loads((SOURCE / "evidence.json").read_bytes())
    with TemporaryDirectory(prefix="llmlang-t46-organizer-") as directory:
        profiles = {}
        try:
            with patch.dict(environ, {"RUSTC": str(tools.rustc)}):
                with source["server"](tools.server, Path(directory) / "catalog") as client:
                    published, exact = source["publish"](client, "reference")
                    assert exact == prior["variants"]["reference"]["subject"]
                    for level in (0, 3):
                        built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                              "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                              "optimize": level == 3})
                        profiles[f"O{level}"] = controls(source, c.CDLL(built["artifact"]), exact)
        finally:
            source["shutdown_suite_daemons"]()
    rows = key_rows()
    assert profiles["O0"] == profiles["O3"] and profiles["O0"].keys() == rows.keys()
    files = (Path(__file__), SOURCE / "run.py", SOURCE / "evidence.json", *sorted(SOURCE.glob("*.body.json")))
    print(json.dumps({
        "baseline": PIN, "python": platform.python_version(), "key_row_sha256": rows, "builds": profiles,
        "sources_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest() for path in files},
        "tools_sha256": {name: sha256(getattr(tools, name).read_bytes()).hexdigest() for name in ("server", "rustc")},
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
