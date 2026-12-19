"""Replay the public T47 controls using native wide arithmetic and exact fractions."""

import argparse
import ctypes as c
from fractions import Fraction
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import subprocess
import runpy
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = HERE.parent / "T47-WIDE-ALLOCATION-01"
PIN = "b5d03bed29ea884b5e0a51577f1134faa1539120"
LOW, HIGH, U32 = -(1 << 63), (1 << 63) - 1, (1 << 32) - 1


def rows():
    """Record all ten public organizer row identities at the immutable pin."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    result = {row.split(b" | ")[0][2:].decode(): sha256(row).hexdigest()
              for row in raw.splitlines() if re.match(rb"^\| T47\.\d{2} \|", row)}
    assert list(result) == [f"T47.{index:02}" for index in range(1, 11)]
    return result


def allocate(quotas, receivers, amount):
    """Use exact remainder ranking and preserve the original receiver order."""
    floors = [int(value) for value in quotas]
    candidates = sorted(range(len(receivers)), key=lambda i: (floors[i] - quotas[i], receivers[i][0]))
    extras = set(candidates[:amount - sum(floors)])
    assert 0 <= amount - sum(floors) <= len(receivers)
    return [value + int(index in extras) for index, value in enumerate(floors)]


def oracle(amount, numerator, denominator, receivers):
    """Round the signed rate first, then allocate the resulting integer magnitudes."""
    exact = Fraction(amount * numerator, denominator)
    total = round(exact)
    if not LOW <= total <= HIGH:
        return None
    magnitude = abs(total)
    weight_sum = sum(item[1] for item in receivers)
    quotas = [Fraction(magnitude * weight, weight_sum) for _, weight in receivers]
    parts = allocate(quotas, receivers, magnitude)
    assert sum(parts) == magnitude and all(not parts[i] for i, (_, weight) in enumerate(receivers) if not weight)
    return total, [-part if total < 0 else part for part in parts]


def native(path):
    """Bind the exact native scalar and wide allocation entry."""
    routine = c.CDLL(str(path)).llmlang_c_allocate
    routine.argtypes = [c.c_int64, c.c_uint64, c.c_uint64, c.POINTER(c.c_uint64), c.POINTER(c.c_uint64),
                        c.c_uint64, c.POINTER(c.c_int64)]
    routine.restype = c.c_int32
    return routine


def matrix(fixture, reference, changed):
    """Compare every published public outcome and the distinct rounding-order controls."""
    ranked = tuple((entry, 1) for entry in range(64, 0, -1))
    rosters = (
        (9, 1, 2, ((9, 1), (3, 1), (5, 1)), (4, [1, 2, 1])),
        (-11, 1, 2, ((4, 0), (1, 3), (7, 1), (2, 4)), (-6, [0, -2, -1, -3])),
        (LOW, 1, 1, ((2, 1), (1, 1), (9, 1)),
         (LOW, [-3074457345618258603, -3074457345618258603, -3074457345618258602])),
        (HIGH, U32, U32, ((17, U32), (21, U32 - 1)), (HIGH, [4611686018964258816, 4611686017890516991])),
        (HIGH, U32, U32 - 1, ((3, 10),), None),
        (-4611686018427387904, 2, 1, ((100, 1),), (LOW, [LOW])),
        (149, 1, 100, ((9, 0), (15, 1), (6, 2)), (1, [0, 0, 1])),
        (3, 1, 2, ((2, 3), (10, 1)), (2, [2, 0])),
        (31, 1, 1, ranked, (31, [0] * 33 + [1] * 31)),
        (-5, 1, 2, ((1, 1), (2, 1)), (-2, [-1, -1])),
    )
    result = {}
    observe = fixture["observe"]
    for index, (*inputs, expected) in enumerate(rosters, 1):
        observed = observe(reference, *inputs)
        assert observed == expected == oracle(*inputs), (index, observed, expected)
        result[f"T47.{index:02}"] = {"reference": observed}
    assert round(Fraction(HIGH * U32, U32 - 1)) == 9223372039002259456
    result["T47.05"]["rounded_out_of_range"] = 9223372039002259456
    more = (151, 1, 100, rosters[6][3])
    assert observe(reference, *more) == oracle(*more) == (2, [0, 1, 1])
    result["T47.07"]["additional_amount"] = oracle(*more)
    early = allocate([Fraction(9, 8), Fraction(3, 8)], rosters[7][3], 2)
    assert early == [1, 1]
    result["T47.08"]["allocation_before_rounding_control"] = early
    ascending = observe(reference, 31, 1, 1, ranked[::-1])
    assert ascending == (31, [1] * 31 + [0] * 33)
    assert ascending[1] == result["T47.09"]["reference"][1][::-1]
    result["T47.09"]["ascending"] = ascending
    away = observe(changed, *rosters[-1][:-1])
    assert away == (-3, [-2, -1])
    result["T47.10"]["ties_away"] = away
    return result


def builds(fixture, tools, directory, *, altered):
    """Author and build the exact reference or an independently changed rounding helper."""
    source = SOURCE
    if altered:
        source = directory / "modified"
        source.mkdir()
        for name in fixture["SIGNATURES"]:
            path = SOURCE / f"{name}.body.json"
            body = json.loads(path.read_bytes())["canonicalBody"]
            if name == "round":
                original = "remainder * 2u64 > rate_d || (remainder * 2u64 == rate_d && q % 2u64 == 1u64)"
                assert body.count(original) == 1
                body = body.replace(original, "remainder * 2u64 >= rate_d")
            (source / path.name).write_text(json.dumps({"canonicalBody": body}, indent=2) + "\n")
    output = {}
    try:
        with fixture["server"](tools.server, directory / "catalog") as client:
            with patch.dict(fixture["author"].__globals__, {"HERE": source}):
                published, exact = fixture["author"](client, "reference")
            for level in (0, 3):
                built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                                      "target": "linux-x86_64", "artifact_kind": "c_shared",
                                                      "optimize": level == 3})
                output[f"O{level}"] = Path(built["artifact"])
    finally:
        fixture["shutdown_suite_daemons"]()
    return exact, output


def main():
    """Check all case outcomes, exact helper dependency changes and tool inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    tools = parser.parse_args()
    prior = json.loads((SOURCE / "evidence.json").read_bytes())
    fixture = runpy.run_path(str(SOURCE / "run.py"))
    with TemporaryDirectory(prefix="llmlang-t47-organizer-") as folder:
        work = Path(folder)
        for name in ("reference", "control"):
            (work / name).mkdir()
        with patch.dict(environ, {"RUSTC": str(tools.rustc)}):
            genuine, baseline = builds(fixture, tools, work / "reference", altered=False)
            mutant, altered = builds(fixture, tools, work / "control", altered=True)
        assert genuine == prior["variants"]["reference"]["objects"]
        before, after = (one["subject"] for one in (genuine, mutant))
        assert before["round"]["identity"] != after["round"]["identity"]
        assert before["allocate"]["source"] == after["allocate"]["source"]
        assert before["allocate"]["callee"] != after["allocate"]["callee"]
        result = {level: matrix(fixture, native(baseline[level]), native(altered[level])) for level in baseline}
    keys = rows()
    assert result["O0"] == result["O3"] and result["O0"].keys() == keys.keys()
    sources = (Path(__file__), SOURCE / "run.py", SOURCE / "evidence.json", *sorted(SOURCE.glob("*.body.json")))
    print(json.dumps({
        "baseline": PIN, "python": platform.python_version(), "key_row_sha256": keys, "builds": result,
        "rounding_implementations": {"reference": before["round"], "ties_away": after["round"]},
        "previous_helper_binding_matches": False,
        "sources_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest() for path in sources},
        "tools_sha256": {name: sha256(getattr(tools, name).read_bytes()).hexdigest() for name in ("server", "rustc")},
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
