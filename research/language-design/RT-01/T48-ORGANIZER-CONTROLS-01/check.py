"""Replay ten public T48 controls against exact native sequential and chunked paths."""

import argparse
import ctypes as c
from hashlib import sha256
from itertools import accumulate, chain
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
SOURCE = HERE.parent / "T48-CHUNK-EQUIVALENCE-01"
PIN = "cc71bab4c92a0581cee4d6363a93199c356ef8ee"
U32 = (1 << 32) - 1


def rows():
    """Bind the public development rows to their exact pinned text identities."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    result = {row.split(b" | ")[0][2:].decode(): sha256(row).hexdigest()
              for row in raw.splitlines() if re.match(rb"^\| T48\.\d{2} \|", row)}
    assert list(result) == [f"T48.{i:02}" for i in range(1, 11)]
    return result


def helpers(library):
    """Bind the exact original native arithmetic, sequential and chunked entry points."""
    a, b = c.POINTER(c.c_int64), c.POINTER(c.c_uint64)
    sequential, chunked = library.llmlang_c_process, library.llmlang_c_chunked
    summarize, merge = library.llmlang_c_summarize, library.llmlang_c_merge
    sequential.argtypes = [a, c.c_uint64, c.c_uint64, c.c_int64, c.c_int64, a]
    chunked.argtypes = [a, b, c.c_uint64, c.c_int64, c.c_int64, a]
    summarize.argtypes = [a, c.c_uint64, c.c_uint64, b, b, b, b]
    merge.argtypes = [c.c_uint64] * 8 + [b]
    sequential.restype = chunked.restype = c.c_int64
    summarize.restype = merge.restype = c.c_int32
    return sequential, chunked, summarize, merge


def mathematical(opening, capacity, commands):
    """Use unbounded integer sums and remember the first failing command's event."""
    records = []
    balance = opening
    for index, value in enumerate(accumulate(commands, initial=opening)):
        if index == 0:
            continue
        if not 0 <= value <= capacity:
            return balance, records + [(1 if value < 0 else 2, index - 1, balance)]
        balance = value
        records.append((0, index - 1, balance))
    return balance, records


def run(fixture, routines, opening, capacity, chunks):
    """Observe both real entry points and the separate native chunk summaries."""
    sequential, chunked, summarize, _ = routines
    commands = tuple(chain.from_iterable(chunks))
    data = (c.c_int64 * len(commands))(*commands)
    lengths = (c.c_uint64 * len(chunks))(*map(len, chunks))
    first = fixture["observed"](sequential, (data, 0, len(commands), opening, capacity), len(commands))
    second = fixture["observed"](chunked, (data, lengths, len(chunks), opening, capacity), len(commands))
    summaries = []
    offset = 0
    for part in chunks:
        fields = [c.c_uint64() for _ in range(4)]
        assert summarize(data, offset, offset + len(part), *(c.byref(value) for value in fields)) == 0
        credits, debits, deficit, surplus = (value.value for value in fields)
        prefix = list(accumulate(part, initial=0))
        math = (sum(part), min(prefix), max(prefix))
        assert (credits - debits, -deficit, surplus) == math
        summaries.append(math)
        offset += len(part)
    assert tuple(data) == commands and tuple(lengths) == tuple(map(len, chunks))
    return first, second, summaries


def controls(fixture, libraries):
    """Check the named fixtures and the actual order, net and shared-error faults."""
    reference = libraries["reference"]
    cases = {
        "T48.01": (0, 0, ((), (0, 0), ())),
        "T48.02": (2, 7, ((-3, 3),)),
        "T48.03": (3, 7, ((4, -7), (), (3, 5, -5))),
        "T48.04": (1, 4, ((1, -3, 7),)),
        "T48.05": (U32, U32, ((-U32, U32), (1,))),
        "T48.06": (4, 9, ((-4, 1), (7, -8))),
        "T48.07": (1, 2, ((1, -1),)),
        "T48.08": (0, U32, ((U32, U32),)),
        "T48.09": (7, 10, ((), (2,), (-1, 2), (-10,), ())),
        "T48.10": (1, 5, ((-1,), (-1, 1))),
    }
    seen = {}
    for key, (initial, cap, slices) in cases.items():
        one, two, summaries = run(fixture, reference, initial, cap, slices)
        assert one == two == mathematical(initial, cap, chain.from_iterable(slices))
        seen[key] = {"outcome": one, "chunk_summaries": summaries}
    assert seen["T48.01"]["chunk_summaries"] == [(0, 0, 0)] * 3
    assert seen["T48.02"]["outcome"] == (2, [(1, 0, 2)])
    _, bypass, _ = run(fixture, libraries["net_only"], *cases["T48.02"])
    assert bypass[0] == 2 and bypass != seen["T48.02"]["outcome"]
    seen["T48.02"]["net_only"] = bypass
    assert seen["T48.03"]["chunk_summaries"][-1][2] == 8
    left, right, _ = run(fixture, reference, 1, 4, ((1,), (-3,), (), (7,)))
    assert left == right == seen["T48.04"]["outcome"] == (2, [(0, 0, 2), (1, 1, 2)])
    assert seen["T48.05"]["outcome"] == (U32, [(0, 0, 0), (0, 1, U32), (2, 2, U32)])
    merged = fixture["combined"](reference[3], (1, 4, 4, 0), (7, 8, 1, 7))
    assert (merged[0] - merged[1], -merged[2], merged[3]) == (-4, -4, 4)
    seen["T48.06"]["combined_summary"] = (-4, -4, 4)
    _, reversed_, _ = run(fixture, libraries["reordered"], *cases["T48.07"])
    normal = seen["T48.07"]["outcome"]
    assert reversed_ == (normal[0], normal[1][::-1]) and reversed_ != normal
    seen["T48.07"]["reordered_control"] = reversed_

    repeats = 2147483649
    earlier = U32 * (repeats - 1)
    symbolic = fixture["combined"](reference[3], (earlier, 0, 0, earlier), (U32, 0, 0, U32))
    assert symbolic == (9223372039002259455, 0, 0, 9223372039002259455)
    assert seen["T48.08"]["outcome"] == (U32, [(0, 0, U32), (2, 1, U32)])
    seen["T48.08"]["native_symbolic_summary"] = symbolic
    seen["T48.08"]["symbolic_repetitions"] = repeats
    _, extra, _ = run(fixture, reference, 7, 10, ((0,), (2,), (-1, 2), (-10,), ()))
    assert extra[0] == 0 and len(extra[1]) == len(seen["T48.09"]["outcome"][1]) + 1
    seen["T48.09"]["empty_as_command_control"] = extra
    left, right, _ = run(fixture, libraries["shared_omission"], *cases["T48.10"])
    assert left == right == (0, [(0, 0, 0)]) and seen["T48.10"]["outcome"] == (0, [(0, 0, 0), (1, 1, 0)])
    seen["T48.10"]["both_faulty"] = left
    return seen


def shared_omission(fixture, variant):
    """Remove only the two rejection emissions from the shared fallback routine."""
    bodies = fixture["authored"](variant)
    if variant == "shared_omission":
        process = bodies["process"]
        changed, edits = re.subn(r"^ *t48_chunks::emit\(out, index, [12]i64, balance\);\n", "", process, flags=re.M)
        assert edits == 2
        bodies["process"] = changed
    return bodies


def main():
    """Verify the archived subjects and evaluate both native optimization routes."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    tools = parser.parse_args()
    prior = json.loads((SOURCE / "evidence.json").read_bytes())
    fixture = runpy.run_path(str(SOURCE / "run.py"))
    profiles = {"O0": {}, "O3": {}}
    with TemporaryDirectory(prefix="llmlang-t48-organizer-") as folder:
        work = Path(folder)
        exact = {}
        with patch.dict(environ, {"RUSTC": str(tools.rustc)}):
            for variant in ("reference", "net_only", "reordered", "shared_omission"):
                try:
                    with fixture["server"](tools.server, work / variant) as client:
                        with patch.dict(fixture["publish"].__globals__, {"authored": lambda name: shared_omission(fixture, name)}):
                            published, exact[variant] = fixture["publish"](client, variant)
                        if variant in prior["variants"]:
                            assert exact[variant] == prior["variants"][variant]["subjects"]
                        for level in (0, 3):
                            built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                                  "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                                  "optimize": level == 3})
                            profiles[f"O{level}"][variant] = helpers(c.CDLL(built["artifact"]))
                finally:
                    fixture["shutdown_suite_daemons"]()
        results = {level: controls(fixture, libraries) for level, libraries in profiles.items()}
    keys = rows()
    assert results["O0"] == results["O3"] and results["O0"].keys() == keys.keys()
    paths = (Path(__file__), SOURCE / "run.py", SOURCE / "evidence.json", *sorted(SOURCE.glob("*.body.json")))
    print(json.dumps({
        "baseline": PIN, "python": platform.python_version(), "key_row_sha256": keys, "builds": results,
        "shared_omission": exact["shared_omission"]["subjects"]["process"],
        "source_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest() for path in paths},
        "tools_sha256": {name: sha256(getattr(tools, name).read_bytes()).hexdigest() for name in ("server", "rustc")},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
