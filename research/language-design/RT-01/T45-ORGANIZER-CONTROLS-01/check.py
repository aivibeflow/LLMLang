"""Check T45 public control rows with the exact native reversal and named faults."""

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
SOURCE = HERE.parent / "T45-LIST-REVERSAL-01"
PIN = "a328691c0d8a920400fc698924d2ac96a83b1875"


def key_rows():
    """Record the immutable identities of the ten public organizer cases."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    result = {row.split(b" | ")[0][2:].decode(): sha256(row).hexdigest()
              for row in raw.splitlines() if re.match(rb"^\| T45\.\d{2} \|", row)}
    assert list(result) == [f"T45.{index:02}" for index in range(1, 11)]
    return result


def extended(source):
    """Retain all original bodies and seed three independently selectable controls."""
    variants = source["sources"]()
    ordinary, monitored = (variants[name] for name in ("ordinary", "monitored"))
    advance = "            node = next;"
    begin_log, release = "            *out = node;", "            *c_offset(links, slot + 1i64) = previous;"
    assert ordinary.count(advance) == monitored.count(release) == monitored.count(begin_log) == 1
    variants["new_successor"] = monitored.replace(advance, "            node = *c_offset(links, slot + 1i64);")
    # Move the recorded second link value to the instant before the second store.
    assert monitored.count("*c_offset(out, 4i64) = previous;") == 1
    half = monitored.replace(release + "\n", "").replace("*c_offset(out, 4i64) = previous;",
                                                         "*c_offset(out, 4i64) = *c_offset(links, slot + 1i64);")
    variants["half_link"] = half.replace(advance, release + "\n" + advance)
    variants["identity"] = "{ unsafe { return; } }"
    return variants


def chain(order):
    """Construct the exact predecessor and successor pairs of one declared chain."""
    return {node: (previous, following) for previous, node, following in
            zip((0, *order)[:-1], order, (*order, 0)[1:], strict=True)}


def invoke(source, library, order, unrelated, payloads, label):
    """Call the named native body and record both traversals and instrumented visits."""
    capacity = 31
    admitted = set(order)
    original = {node: (0, 0) for node in range(1, capacity + 1)} | chain(order) | chain(unrelated)
    payload_map = {node: node for node in original} | payloads
    payload = (c.c_int64 * capacity)(*(payload_map[node] for node in original))
    before = tuple(value for node in original for value in original[node])
    buffer = (c.c_uint64 * (2 * capacity + 2))(23, *before, 31)
    links = c.cast(c.byref(buffer, 8), c.POINTER(c.c_uint64))
    ends = (c.c_uint64 * 2)(order[0], order[-1]) if order else (c.c_uint64 * 2)(0, 0)
    call = getattr(library, f"llmlang_c_{label}_observe")
    call.argtypes = [c.POINTER(c.c_uint64)] * (2 if label == "ordinary" else 3)
    call.restype = c.c_int32
    marker = source["TRACE_END"]
    monitor = (c.c_uint64 * (5 * len(order) + 1))(*([marker] * (5 * len(order) + 1)))
    extra = () if label == "ordinary" else (monitor,)
    assert call(ends, links, *extra) == 0
    raw = list(monitor)
    unused = raw.index(marker)
    assert unused % 5 == 0 and raw[unused:] == [marker] * (len(raw) - unused)
    events = [raw[i:i + 5] for i in range(0, unused, 5)]
    after = {node: (buffer[2 * node - 1], buffer[2 * node]) for node in original}
    assert (buffer[0], buffer[-1]) == (23, 31) and tuple(payload) == tuple(payload_map.values())
    assert all(after[node] == original[node] for node in original.keys() - admitted)
    forward = source["walk"](after, ends[0], 1, len(order), admitted)
    backward = source["walk"](after, ends[1], 0, len(order), admitted)
    result = {"endpoints": list(ends), "forward": forward, "backward": backward, "visits": events,
              "selected_links": {node: after[node] for node in order}, "payloads": payloads,
              "unrelated_unchanged": True}
    if label == "identity":
        assert call(ends, links, *extra) == 0 and tuple(buffer)[1:-1] == before
        result["second_application_restores_input"] = True
    return result


def controls(source, library):
    """Compare exact reference behaviors and distinguish partial, transient and identity faults."""
    cases = (
        ((), (4,), {}), ((31,), (), {31: -7}), ((9, 2), (), {9: 11, 2: 11}),
        ((7, 1, 8, 3), (5, 2), {}), ((12, 4, 20), (), {12: 3, 4: -2, 20: 3}),
    )
    checked = {}
    for index, (order, unrelated, payloads) in enumerate(cases, 1):
        traced = invoke(source, library, order, unrelated, payloads, "monitored")
        ordinary = invoke(source, library, order, unrelated, payloads, "ordinary")
        assert ordinary | {"visits": traced["visits"]} == traced
        assert traced["forward"] == ("end", list(reversed(order))) and traced["backward"] == ("end", list(order))
        assert [event[0] for event in traced["visits"]] == list(order)
        assert traced["selected_links"] == chain(order[::-1])
        checked[f"T45.{index:02}"] = traced
    faulty = invoke(source, library, (3, 6, 8), (), {}, "forward_only")
    assert faulty["forward"] == ("end", [8, 6, 3]) and faulty["backward"] == ("end", [3])
    checked["T45.06"] = faulty
    early = invoke(source, library, (5, 3, 2), (), {}, "new_successor")
    assert [event[0] for event in early["visits"]] == [5]
    assert early["forward"] != ("end", [2, 3, 5])
    checked["T45.07"] = early
    transient = invoke(source, library, (1, 6, 9), (), {}, "half_link")
    row, = (item for item in transient["visits"] if item[0] == 6)
    assert row == [6, 1, 9, 9, 9] and transient["selected_links"] == chain((9, 6, 1))
    checked["T45.08"] = transient | {"intermediate_frame_accepted": False}
    changed, required = (10, 12, 8), (10, 2, 8)
    assert [10, 2, 8] == [2 if node == 12 else node for node in changed]
    assert set(changed) != set(required)
    checked["T45.09"] = {"synthetic_allocation_and_replacement": 12, "original_node_missing": 2,
                         "matching_payloads": True, "identity_accepted": False}
    unchanged = invoke(source, library, (6, 3, 7), (), {}, "identity")
    assert unchanged["forward"] == ("end", [6, 3, 7]) and unchanged["second_application_restores_input"]
    checked["T45.10"] = unchanged | {"reversal_accepted": False}
    return checked


def main():
    """Bind native builds, original proof output and public control dispositions."""
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("server", "rustc", "lean"):
        parser.add_argument(tool, type=lambda value: Path(value).resolve(strict=True))
    tools = parser.parse_args()
    source = runpy.run_path(str(SOURCE / "run.py"))
    archived = json.loads((SOURCE / "evidence.json").read_bytes())
    proof = subprocess.check_output([str(tools.lean), "-DwarningAsError=true", str(source["PROOF"])],
                                     text=True, timeout=45).splitlines()
    assert proof == archived["axioms"]
    with TemporaryDirectory(prefix="llmlang-t45-organizer-") as folder:
        work = Path(folder)
        bodies = extended(source)
        builds = {}
        try:
            with patch.dict(environ, {"RUSTC": str(tools.rustc)}):
                with source["server"](tools.server, work / "catalog") as client:
                    with patch.dict(source["author"].__globals__, {"sources": lambda: bodies}):
                        published, observed = source["author"](client)
                    for label, subject in archived["source"]["subjects"].items():
                        assert subject == observed["subjects"][label]
                    for level in (0, 3):
                        built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                             "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                             "optimize": level == 3})
                        builds[f"O{level}"] = controls(source, c.CDLL(built["artifact"]))
        finally:
            source["shutdown_suite_daemons"]()
    rows = key_rows()
    assert builds["O0"] == builds["O3"] and builds["O0"].keys() == rows.keys()
    files = (Path(__file__), SOURCE / "run.py", SOURCE / "evidence.json", source["TEMPLATE"], source["PROOF"])
    print(json.dumps({
        "baseline": PIN, "python": platform.python_version(), "key_row_sha256": rows, "builds": builds, "axioms": proof,
        "subjects": {name: subject["implementation"] for name, subject in observed["subjects"].items()},
        "sources_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest() for path in files},
        "tools_sha256": {name: sha256(getattr(tools, name).read_bytes()).hexdigest()
                         for name in ("server", "rustc", "lean")},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
