"""Audit every pinned RT-28 report through independent retained and fresh oracles."""

import argparse
from collections import Counter
import csv
from functools import cache
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
from shutil import which
import subprocess
import tempfile
from urllib.parse import quote

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "preregister.json").read_text())
PIN = PROTOCOL["baseline"]
ROOT = "research/compiler-and-translation/RT-28"
BASE_URL = f"https://github.com/aivibeflow/LLMLang/blob/{PIN}"
MIXED = "MIXED-SETTLEMENT-01"
HANDOFF = "NATIVE-BUILD-HANDOFF-01"
BINDING = "SOURCE-BINDING-01"
ZLIB = "ZLIB-RELEASE-MIRROR-01"
CUTOVER = "CONTRIBUTION-AND-CUTOVER-01"
MINIMUM, MAXIMUM = -(2**31), 2**31 - 1
UNTOUCHED = 123456789


def git(*args, payload=None):
    return subprocess.run(["git", *args], input=payload, capture_output=True, check=True).stdout


@cache
def blob(path):
    return git("show", f"{PIN}:{path}")


def rt(folder, basename):
    return f"{ROOT}/{folder}/{basename}"


def archived(folder):
    return json.loads(blob(rt(folder, "evidence.json")))


def digest(payload):
    return sha256(payload).hexdigest()


def shape_hash(rows):
    return digest(json.dumps(rows, separators=(",", ":"), sort_keys=True).encode())


@cache
def bind(path):
    payload = blob(path)
    identity = git("rev-parse", f"{PIN}:{path}").decode().strip()
    assert identity == git("hash-object", "--stdin", payload=payload).decode().strip()
    return {"path": path, "revision": PIN, "blob": identity, "sha256": digest(payload),
            "url": f"{BASE_URL}/{quote(path)}"}


def predicted_affine(value, factor, offset):
    if factor not in range(-8, 9):
        return 2, UNTOUCHED
    result = value * factor + offset
    if MINIMUM <= result <= MAXIMUM:
        return 0, result
    return 1, UNTOUCHED


def execute(*args, data=None):
    return subprocess.run(args, input=data, capture_output=True, timeout=40, check=True).stdout


def mixed(cc, out):
    original = archived(MIXED)
    values = (MINIMUM, MINIMUM + 1, -(2**30), -100, -1, 0, 1, 100, 2**30, MAXIMUM - 1, MAXIMUM)
    factors = (-9, -8, -7, -2, -1, 0, 1, 2, 7, 8, 9)
    offsets = (MINIMUM, MINIMUM + 1, -100, -1, 0, 1, 100, MAXIMUM - 1, MAXIMUM)
    cases = list(product(values, factors, offsets))
    expected = [predicted_affine(*case) for case in cases]
    counts = Counter(str(tag) for tag, _ in expected)
    assert counts == original["contract_outcomes"] and len(cases) == original["cases_per_profile"]
    for profile in original["profiles"]:
        assert profile["baseline"] == {"matched": len(cases)}
        assert profile["injected_divergences"] == {
            "adapter": counts["0"], "mirror": counts["1"], "source": counts["1"],
        }
        for fault, row in profile["first_divergences"].items():
            expected_point = predicted_affine(*row["input"])
            assert list(expected_point) == row["expected"]
            distinct = [k for k in ("native", "adapter", "mirror") if row[k] != row["expected"]]
            assert distinct == {"adapter": ["adapter"], "source": ["native", "adapter"], "mirror": ["mirror"]}[fault]
    for path, sha in original["sources_sha256"].items():
        assert bind(rt(MIXED, path))["sha256"] == sha
    inputs = "".join("{} {} {}\n".format(*case) for case in cases).encode()
    with tempfile.TemporaryDirectory(prefix="rt28-audit-") as directory:
        src = Path(directory) / "unit.c"
        src.write_bytes(blob(rt(MIXED, "unit.c")))
        outputs = {}
        for level in ("0", "3"):
            binary = Path(directory) / f"observe-{level}"
            execute(cc, "-std=c11", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                    HERE / "observe.c", src, "-o", binary)
            raw = execute(binary, data=inputs)
            observations = [tuple(map(int, line.split(b","))) for line in raw.splitlines()]
            assert observations == expected
            outputs[level] = digest(raw)
    assert outputs["0"] == outputs["3"]
    csv_rows = ["value,factor,offset,tag,output"]
    csv_rows.extend(",".join(str(value) for value in (*case, *result))
                    for case, result in zip(cases, observations, strict=True))
    (out / "fresh-affine.csv").write_text("\n".join(csv_rows) + "\n")
    return {"original_profiles": len(original["profiles"]), "original_profile_rows": len(cases) * len(original["profiles"]),
            "fresh_rows_per_level": len(cases), "fresh_total_native_observations": 2 * len(cases),
            "fresh_native_stdout_sha256": outputs, "counts_per_build": counts, "independent_driver_sha256":
                digest((HERE / "observe.c").read_bytes()), "cc": execute(cc, "--version").decode().splitlines()[0],
            "cc_sha256": digest(cc.read_bytes())}


def handoff():
    raw = archived(HANDOFF)
    expected_input = list(range(-8, 9))
    assert raw["inputs"] == expected_input
    artifact_ids, build_ids = set(), set()
    for label, scale, offset in (("baseline", 2, 1), ("after_header_rebuild", 3, 1), ("after_flag_change", 3, 2)):
        case = raw[label]
        assert case["observations"] == [x * scale + offset for x in expected_input]
        artifact_ids.add(case["artifact"])
        build_ids.add(case["build_key"])
    assert len(artifact_ids) == len(build_ids) == 3
    assert raw["controls"] == {
        "declared_build_option": "rebuilt", "same_time_header_change": "make-current-receipt-refused",
        "unrelated_file": "preserves-exact-build-key", "wrong_target": "refused",
    }
    assert all(bind(rt(HANDOFF, path))["sha256"] == sha for path, sha in raw["sources"].items())
    return {"archived_typed_values": 51, "distinct_build_keys": len(build_ids),
            "actual_issues": raw["controls"], "controls_reproduced_as": "archived producer observations"}


def binding():
    raw = archived(BINDING)
    baseline = raw["baseline_units"]
    assert set(baseline) == {"leaf", "root", "spare"}
    assert raw["source_sha256"] == bind(rt(BINDING, "check.py"))["sha256"]
    results = {}
    for name, row in raw["cases"].items():
        state = row["after_units"]
        if state is None:
            assert row["reason"] and not row["binding_revisions"]
            expected, impacted = "blocked", set(baseline)
        else:
            assert set(state) == set(baseline)
            assert all(state[k]["occurrence"] != baseline[k]["occurrence"] for k in state)
            rebinding = {k for k in state if state[k]["binding"] != baseline[k]["binding"]}
            changed = {k for k in state if state[k]["semantic"] != baseline[k]["semantic"]} | rebinding
            impacted = set(changed)
            pending = list(changed)
            while pending:
                target = pending.pop()
                parents = {k for k in state if target in baseline[k]["dependencies"] or target in state[k]["dependencies"]}
                next_steps = parents - impacted
                impacted.update(next_steps)
                pending.extend(next_steps)
            assert rebinding == set(row["binding_revisions"])
            expected = "affected" if impacted else "trivia"
        assert expected == row["disposition"] and impacted == set(row["impacted"])
        results[name] = {"classification": expected, "impacted_units": sorted(impacted)}
    assert Counter(outcome["classification"] for outcome in results.values()) == raw["summary"]
    assert len({row["commit"] for row in raw["cases"].values()}) == len(results) == 14
    renamed = raw["cases"]["rename"]["after_units"]["leaf"]
    assert renamed["semantic"] == baseline["leaf"]["semantic"]
    assert renamed["binding"] != baseline["leaf"]["binding"]
    return {"selected_tree_cases": results, "summary": raw["summary"]}


def adler(seed, payload, modulus):
    # Conform to the non-cryptographic checksum API's two 16-bit lanes.
    # On an empty slice the caller's accumulator is returned unchanged.
    a, b = seed & 65535, seed >> 16
    for byte in payload:
        a += byte
        b += a
    if payload:
        a %= modulus
        b %= modulus
    return (b << 16) | a


def zlib():
    raw = archived(ZLIB)
    lengths = (0, 1, 2, 15, 16, 17, 31, 255, 1024, 5551, 5552, 5553, 12000)
    seeds = (0, 1, 0x00120042, 0xfff0fff0)
    salts = (0, 11, 127, 255)
    modes = {}
    for modulus in (65521, 65519):
        observations = []
        for seed, size, salt in product(seeds, lengths, salts):
            payload = bytes((73 * i + salt) & 255 for i in range(size))
            continuation = seed
            bounds = (0, size // 3, size // 2, size)
            for i, j in zip(bounds[:-1], bounds[1:], strict=True):
                continuation = adler(continuation, payload[i:j], modulus)
            observations.append([adler(seed, payload, modulus), continuation])
        observations.extend([[1, None] for _ in seeds])
        modes[modulus] = observations
    normal, alternate = modes.values()
    assert len(normal) == raw["cases_per_provider"] == 212
    assert sum(a != b for a, b in zip(normal, alternate, strict=True)) == raw["mirror"]["alternate_modulus"]["mismatches"] == 124
    expected_digest = shape_hash(normal)
    assert expected_digest == raw["mirror"]["preserving"]["trace_sha256"]
    assert shape_hash(alternate) == raw["mirror"]["alternate_modulus"]["trace_sha256"]
    assert all(row["trace_sha256"] == expected_digest for row in raw["upstream"].values())
    assert len({row["typed_source"]["body_semantic_projection"] for row in raw["upstream"].values()}) == 1
    assert [row["typed_source"]["syntax"] for row in raw["upstream"].values()] == ["K&R", "prototype", "prototype"]
    assert all(raw["bindings"][release]["upstream_material"] == shape_hash(row["transitive_release_inputs"])
               for release, row in raw["upstream"].items())
    initial, middle = [raw["bindings"][version] for version in ("1.2.13", "1.3.1")]
    assert initial["native_provider"] == middle["native_provider"]
    assert initial["upstream_material"] != middle["upstream_material"]
    assert raw["binding_controls"]["middle_with_old_receipt"] == "stale-receipt"
    assert raw["binding_controls"]["latest_without_native_observations"] == "unknown"
    assert all(bind(rt(ZLIB, path))["sha256"] == sha for path, sha in raw["fixture_sha256"].items())
    return {"rows_per_provider": len(normal), "preserving_provider_case_rows": 4 * len(normal),
            "nonnull_checksum_columns_all_providers": 4 * sum(value is not None for row in normal for value in row),
            "paired_results_per_provider": sum(row[1] is not None for row in normal),
            "alternate_modulus_mismatches": 124, "normal_trace_sha256": expected_digest}


def cutover():
    raw = archived(CUTOVER)
    expected = Counter()
    for disposition in ("accepted", "modified", "deferred", "rejected"):
        for provenance, schema, pending in product(("exact", "stale", "missing"), ("v1", "v2"), (False, True)):
            statuses = [disposition in ("accepted", "modified"), provenance == "exact", schema == "v1", not pending]
            suffix = "cutover-and-rollback" if all(statuses) else "held-original"
            expected[f"{disposition}/{suffix}"] += 1
    assert expected == raw["outcomes"] and sum(expected.values()) == 48
    for path, sha in raw["archive_sha256"].items():
        assert bind(f"{ROOT}/{path}")["sha256"] == sha
    assert bind(rt(CUTOVER, "check.py"))["sha256"] == raw["runner_sha256"]
    return {"outcomes": expected, "receipt_bound_source_substudies": len(raw["archive_sha256"]),
            "scope": "independent policy matrix and receipt identity; per-case live state from producer"}


ARTIFACTS = {
    "mixed": [rt(MIXED, name) for name in ("check.py", "evidence.json", "unit.c")],
    "handoff": [rt(HANDOFF, name) for name in ("check.py", "evidence.json", "Makefile.fixture", "provider.c")],
    "binding": [rt(BINDING, name) for name in ("check.py", "evidence.json")],
    "zlib": [rt(ZLIB, name) for name in ("run.py", "evidence.json", "mirror.rs")],
    "cutover": [rt(CUTOVER, name) for name in ("check.py", "evidence.json")],
}


def coordinates(raw, ranges, url):
    results = []
    for value in ranges.split(" and "):
        match = re.fullmatch(r"(\d+)(?:-(\d+))?", value)
        assert match
        start, stop = int(match[1]), int(match[2] or match[1])
        lines = raw.splitlines()
        assert 1 <= start <= stop <= len(lines)
        quote_text = "\n".join(lines[start - 1:stop])
        assert quote_text.strip() and not quote_text.startswith("#")
        suffix = f"L{start}" if start == stop else f"L{start}-L{stop}"
        results.append({"lines": [start, stop], "url": f"{url}#{suffix}", "text": quote_text})
    return results


def collect():
    quality_path = ".github/scripts/check_research_quality.py"
    quality = {"__name__": "pinned_quality"}
    exec(compile(blob(quality_path), quality_path, "exec"), quality)
    paths = [path for path in git("ls-tree", "--name-only", PIN, f"{ROOT}/").decode().splitlines()
             if path.endswith(".md")]
    assert len(paths) == 6
    refs = {path: bind(path) for group in ARTIFACTS.values() for path in group}
    reports = {}
    for path in paths:
        name = Path(path).stem.removeprefix("RT-28-")
        reports[name] = {**bind(path), "structural_warning_status": quality["inspect"](blob(path).decode()), "units": []}
    with (HERE / "claims.tsv").open(newline="") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            report = reports[row["report"]]
            sources = ARTIFACTS.get(row["test"], [report["path"]])
            assert len(sources) >= 1 and row["falsifier"] and row["limitations"]
            if row["test"] == "source":
                refs[report["path"]] = bind(report["path"])
            report["units"].append({
                "id": f"{row['report']}/{len(report['units']) + 1:02d}",
                "locations": coordinates(blob(report["path"]).decode(), row["lines"], report["url"]),
                "test": row["test"], "class": row["class"], "limitations": row["limitations"],
                "falsifier": row["falsifier"], "decision_scope": row["decision_scope"], "sources": sources,
            })
    assert all(value["units"] for value in reports.values())
    return {"pinned_revision": PIN, "reports": reports, "sources": refs, "quality_screen": bind(quality_path)}


def controls():
    try:
        coordinates("one line", "1-2", "example")
    except AssertionError:
        return {"invalid_coordinate_refused": True}
    raise RuntimeError("invalid coordinate accepted")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cc", type=Path, default=Path(which("gcc") or "gcc"))
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    result = collect()
    result["independent_checks"] = {
        "mixed": mixed(args.cc.resolve(strict=True), out), "binding": binding(),
        "handoff": handoff(), "zlib": zlib(), "cutover": cutover(),
    }
    result["negative_controls"] = controls()
    (out / "ledger.json").write_text(json.dumps(result, indent=2, sort_keys=True, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
