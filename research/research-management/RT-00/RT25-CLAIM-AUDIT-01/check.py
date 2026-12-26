"""Inventory one pinned research direction and recompute its retained observations."""

from collections import Counter, defaultdict
import csv
from functools import cache
from hashlib import sha256
import io
import json
from pathlib import Path
import posixpath
import re
from statistics import median, quantiles
import subprocess
from urllib.parse import quote

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "preregister.json").read_text())
PIN = PROTOCOL["baseline"]
FOLDER = "research/runtime-and-systems/RT-25"
ORIGIN = "https://github.com/aivibeflow/LLMLang/blob"


def git(*args, payload=None):
    return subprocess.run(["git", *args], input=payload, capture_output=True, check=True).stdout


@cache
def blob(path):
    return git("show", f"{PIN}:{path}")


@cache
def identity(path):
    payload = blob(path)
    object_id = git("rev-parse", f"{PIN}:{path}").decode().strip()
    assert object_id == git("hash-object", "--stdin", payload=payload).decode().strip()
    return {"revision": PIN, "blob": object_id, "sha256": sha256(payload).hexdigest(),
            "url": f"{ORIGIN}/{PIN}/{quote(path)}"}


def evidence(name):
    return json.loads(blob(f"{FOLDER}/{name}"))


def group(rows, *keys):
    grouped = defaultdict(list)
    for row in rows:
        grouped[tuple(row[key] for key in keys)].append(row)
    return grouped


def packet_expected(producers):
    sizes = (24, 96, 300, 1024, 4096, 32768, 65536)
    count = producers * 1024
    payload, checksum = 0, 0
    for ordinal in range(count):
        worker, packet = divmod(ordinal, 1024)
        size = sizes[(worker + packet) % 7]
        tag = (31 * worker + 13 * packet) & 255
        payload += size
        checksum += (ordinal + 1) * (1 + size + tag)
    return count, payload, checksum


def check_packets(rows):
    for row in rows:
        assert (row["count"], row["payload_bytes"], row["checksum"]) == packet_expected(row["producers"])


def linux():
    early = evidence("ALLOCATOR-CONCURRENT-01/evidence.json")
    later = evidence("ALLOCATOR-HOST-LINK-REPLAY-01/concurrent.json")
    build = evidence("MODERN-TCMALLOC-01/build-evidence.json")
    assert early["libraries"] == later["libraries"]
    assert later["libraries"]["google"]["sha256"] == build["runtime_artifact_sha256"]
    result = {}
    pressure_results = []
    for label, run in (("archived", early), ("replay", later)):
        rows = run["samples"]
        assert len(rows) == 100
        check_packets(rows)
        per_profile = {}
        for (provider, producers), cohort in group(rows, "provider", "producers").items():
            assert len(cohort) == 10 and {row["block"] for row in cohort} == set(range(10))
            micros = [row["elapsed_ns"] / row["count"] / 1000 for row in cohort]
            deciles = quantiles(micros, n=10, method="inclusive")
            per_profile[f"{provider}/{producers}"] = {
                "median_us_per_packet": round(median(micros), 2),
                "p10_us_per_packet": deciles[0], "p90_us_per_packet": deciles[-1],
                "median_hwm_mib": round(median(row["peak_kib"] for row in cohort) / 1024, 2),
                "median_later_rss_mib": round(median(row["after_drop_kib"] for row in cohort) / 1024, 2),
            }
        for count in (1, 4):
            same_count = {key: row for key, row in per_profile.items() if key.endswith(f"/{count}")}
            assert len(same_count) == 5
            for field in ("median_hwm_mib", "median_later_rss_mib"):
                assert min(same_count, key=lambda key: same_count[key][field]) == f"glibc/{count}"
            if label == "archived":
                assert max(row["p10_us_per_packet"] for row in same_count.values()) < min(
                    row["p90_us_per_packet"] for row in same_count.values())
        controls = {}
        for provider, cases in run["pressure"].items():
            assert [row["cap_mib"] for row in cases] == [96, 192]
            assert all(row["retry_after_drop"] and row["outcome"] == "allocation-refused"
                       and row["bytes_per_chunk"] == 4 * 1024**2 for row in cases)
            controls[provider] = [row["retained_chunks"] for row in cases]
        assert len(controls) == 5
        pressure_results.append(controls)
        result[label] = {"host": run["cpu_model"], "processes": len(rows), "by_profile": per_profile,
                         "pressure": controls}
    assert pressure_results[0] == pressure_results[1]
    assert result["replay"]["by_profile"]["glibc/1"]["median_us_per_packet"] == 20.94
    return result


def darwin():
    run = evidence("DARWIN-CONCURRENT-01/observations.json")
    rows = run["samples"]
    assert len(rows) == 18 and run["negative_status"] == 101
    check_packets(rows)
    for cohort in group(rows, "block").values():
        assert {row["producers"] for row in cohort} == {1, 4}
    result = {}
    for (count,), cohort in group(rows, "producers").items():
        assert len(cohort) == 9
        rates = [1000 * row["count"] / row["elapsed_ns"] for row in cohort]
        result[str(count)] = [round(value, 4) for value in (min(rates), median(rates), max(rates))]
    assert result == {"1": [0.1396, 0.1399, 0.1434], "4": [0.1195, 0.1235, 0.1244]}
    return {"paired_fresh_processes": len(rows), "million_packets_s": result,
            "weighted_oracle": {n: packet_expected(n) for n in (1, 4)}}


def graph():
    paths = {"original": "../PROTOTYPES/ALLOCATOR-BENCH-01/results-linux-x86_64.json",
             "four_provider": "ALLOCATOR-REPLAY-01/evidence.json",
             "modern": "MODERN-TCMALLOC-01/evidence.json"}
    result = {}
    for name, relative in paths.items():
        full = posixpath.normpath(f"{FOLDER}/{relative}")
        rows = json.loads(blob(full))["samples"]
        assert {row["checksum"] for row in rows} == {"4c66d60dbdbdf118"}
        assert len(rows) == {"original": 16, "four_provider": 48, "modern": 24}[name]
        profiles = {}
        for (provider,), cohort in group(rows, "provider").items():
            assert len(cohort) == (8 if name == "original" else 12)
            profiles[provider] = {
                key: [min(vals), median(vals), max(vals)]
                for key in ("build_ns", "impact_ns", "live_kib", "peak_kib", "after_drop_kib")
                if (vals := [row[key] for row in cohort])
            }
        result[name] = profiles
    assert result["original"]["jemalloc"]["live_kib"][1] == 44366
    assert result["original"]["glibc"]["peak_kib"][1] == 49554
    assert min(result["four_provider"], key=lambda p: result["four_provider"][p]["live_kib"][1]) == "mimalloc"
    assert min(result["four_provider"], key=lambda p: result["four_provider"][p]["peak_kib"][1]) == "glibc"
    assert result["modern"]["glibc"]["after_drop_kib"][1] < result["modern"]["modern-google-tcmalloc"]["after_drop_kib"][1]
    return result


def pressure():
    rows = evidence("CONCURRENT-ALLOCATOR-PRESSURE-01/samples.json")["samples"]
    assert len(rows) == 280
    assert all(len(cohort) == 7 for cohort in group(rows, "provider", "workers", "cap_mib",
                                                   "cap_before_workers").values())
    excess = []
    for row in rows:
        for worker in row.get("per_thread", []):
            assert worker["held"] <= 16
        payload_mib = 4 * sum(worker["held"] for worker in row.get("per_thread", []))
        if payload_mib > row["cap_mib"]:
            assert not row["cap_before_workers"]
            assert row["virtual_kib_at_activation"] > row["cap_mib"] * 1024
            excess.append(row)
    assert len(excess) == 49
    return {"processes": len(rows), "startup_refusals": sum("startup_error" in row for row in rows),
            "post_warmup_payload_above_caps": len(excess),
            "by_provider": dict(Counter(row["provider"] for row in excess))}


def churn():
    run = evidence("TCMALLOC-CHURN-01/observations.json")
    rows = run["samples"]
    diagnostic = run["glibc_trim_diagnostic"]
    assert len(rows) == 392 and len(diagnostic) == 14
    assert all(row["ops"] == 4096 * 64 * row["workers"] for row in rows + diagnostic)
    assert sum(row["ops"] for row in rows) == 425721856
    assert all(row["major_faults"] == 0 for row in rows + diagnostic)
    cache_mode = [row["per_cpu_caches"] for row in rows if row["provider"] == "google"]
    assert cache_mode == [0] * 98

    def rate(row):
        return row["ops"] * 1000 / row["elapsed_ns"]

    ratios = {}
    less_small = 0
    for (profile, ownership, workers), cohort in group(rows, "profile", "ownership", "workers").items():
        providers = group(cohort, "provider")
        assert len(providers) == 4 and all(len(samples) == 7 for samples in providers.values())
        values = {name: median(map(rate, samples)) for (name,), samples in providers.items()}
        assert max(values, key=values.get) == "gperftools"
        if profile == "mixed":
            assert values["google"] > values["glibc"]
        else:
            less_small += values["google"] < values["glibc"]
        ratios[f"{profile}/{ownership}/{workers}"] = values
    assert len(ratios) == 14 and less_small == 6
    rss = {}
    for (name,), cohort in group([row for row in rows if (row["profile"], row["ownership"], row["workers"])
                                == ("mixed", "local", 2)], "provider").items():
        rss[name] = round(median(row["post_free_rss_kib"] for row in cohort) / 1024, 2)
    assert (rss["glibc"], rss["google"], rss["gperftools"]) == (8.04, 43.94, 45.06)
    trims = {}
    for (setting,), cohort in group(diagnostic, "trim").items():
        assert len(cohort) == 7
        trims[setting] = {"median_million_ops_s": round(median(map(rate, cohort)), 2),
                          "median_rss_mib": round(median(row["post_free_rss_kib"] for row in cohort) / 1024, 2)}
    assert sorted(row["median_million_ops_s"] for row in trims.values()) == [1.24, 17.89]
    return {"primary_processes": len(rows), "cycles": sum(r["ops"] for r in rows),
            "rank_cells": ratios, "mixed_local_two_workers_rss_mib": rss, "trim_controls": trims}


def ffi():
    raw = blob(f"{FOLDER}/FFI-OWNERSHIP-01/evidence.csv").decode()
    rows = list(csv.DictReader(io.StringIO(raw)))
    assert len(rows) == 64
    for row in rows:
        value = 0
        for index in range(int(row["bytes"])):
            value = (131 * value + ((193 * index + int(row["salt"])) % 256)) % (1 << 64)
        assert value == int(row["digest"], 16)
    assert len(group(rows, "bytes", "salt")) == 32
    for cohort in group(rows, "bytes", "salt").values():
        forward, reverse = cohort
        assert (forward["source"], forward["destination"]) == (reverse["destination"], reverse["source"])
        assert forward["digest"] == reverse["digest"]
    return {"checked_projection_rows": len(rows), "two_build_claim_has_one_saved_projection": True}


def llmlang():
    path = "LLMLANG-PARALLEL-PACKETS-01"
    first, second = (evidence(f"{path}/{name}.json") for name in ("evidence", "replay"))
    comparison = evidence(f"{path}/replay-comparison.json")
    for i, name in enumerate(("evidence", "replay")):
        assert comparison["receipts_sha256"][i] == sha256(blob(f"{FOLDER}/{path}/{name}.json")).hexdigest()
    a, b = (item["observations"] for item in (first, second))
    assert len(a) == len(b) == 50
    expected = [sum(((7 * i + salt) % 251) * (1 + i % 7) for i in range(n))
                for n, salt in ((15187, 13 + 41), (17021, 29 + 67))]
    assert expected == first["checksums"] == second["checksums"]
    order_differences = 0
    for left, right in zip(a, b, strict=True):
        for data in (left, right):
            events = data["events"]
            assert data["release_addresses_match"]
            assert len(data["bindings"]) == 5 and len(set(data["bindings"].values())) == 1
            action_roles = [(row["action"], row["bytes"], row["thread"]) for row in events]
            allocated = [("allocate", n, "caller") for n in (15187, 17021)]
            if data["mode"] == "refusal":
                assert action_roles == [allocated[0], ("refuse", 17021, "caller"), ("release", 15187, "caller")]
                assert data["result"] == -2 and data["distinct_workers"] == 0
            else:
                assert data["result"] == expected[0] * 100000000 + expected[1]
                assert action_roles[:2] == allocated
                parallel = data["mode"] == "parallel"
                assert data["distinct_workers"] == (2 if parallel else 0)
                assert sorted(action_roles[2:]) == [
                    ("release", n, f"worker-{n}" if parallel else "caller") for n in (15187, 17021)]
        assert {k: v for k, v in left.items() if k != "events"} == {k: v for k, v in right.items() if k != "events"}
        if left["events"] != right["events"]:
            assert left["mode"] == "parallel"
            order_differences += 1
    assert order_differences == 4
    assert dict(Counter(row["mode"] for row in a)) == {"parallel": 30, "serial": 10, "refusal": 10}
    assert all(entry["archive"] != other["archive"] and entry["driver"] != other["driver"]
               for entry, other in zip(first["builds"], second["builds"], strict=True))
    return {"packet_checksums": expected, "processes_per_replay": len(a),
            "changed_independent_release_orders": order_differences,
            "five_symbol_observations_per_replay": sum(len(row["bindings"]) for row in a)}


def static():
    profiles = [evidence(name) for name in ("STATIC-ALLOCATOR-SELECTION-01/evidence.json",
                                           "ALLOCATOR-HOST-LINK-REPLAY-01/static.json")]
    fields = ("rust_memory_mimalloc_region", "c_memory_mimalloc_region", "public_malloc_owned_by_executable")
    desired = {"named_rust_global": (True, False, False), "system_with_named_component": (False, False, False),
               "whole_process_override": (True, True, True)}
    for payload in profiles:
        actual = {name: tuple(row[field] for field in fields) for name, row in payload["profiles"].items()}
        assert actual == desired
        assert sum(row["checked_layouts"] for row in payload["profiles"].values()) == 108
        assert sum(row["wrong_component_releases_refused"] for row in payload["profiles"].values()) == 108
        assert payload["legacy_2_0_9"]["requested_alignment"] == 256
        assert "refused before access" in payload["legacy_2_0_9"]["outcome"]
    for name, row in profiles[0]["profiles"].items():
        assert row["ordered_output_sha256"] == profiles[1]["profiles"][name]["ordered_output_sha256"]
        assert row["elf_sha256"] != profiles[1]["profiles"][name]["elf_sha256"]
    return {"profiles": actual, "layout_controls_each_archive": 108, "legacy_alignment_refused": 256}


def component():
    raw = evidence("COMPONENT-ALLOCATOR-01/evidence.json")
    assert len(raw["profiles"]) == 4
    assert {(r["build"], r["system"]) for r in raw["profiles"]} == {
        (build, system) for build in ("debug", "optimized") for system in ("glibc", "jemalloc")}
    assert all(row["allocations"] == 3 * 3 * 6 * 5 and row["refused"] == 3 * 2 * 6 * 5
               for row in raw["profiles"])
    assert {row["checksum"] for row in raw["profiles"]} == {85046823}
    return {"profiles": 4, "cases": 4 * 270, "foreign_refusals": 4 * 180}


def rust():
    path = f"{FOLDER}/../PROTOTYPES/ALLOCATOR-COMPAT-01/probe.rs"
    code = blob(posixpath.normpath(path)).decode()
    assert "System" in code
    return {"reported_sequences_per_provider": 4 * 16 * 10 * 5,
            "original_individual_outcomes": "producer observation only"}


def build():
    raw = evidence("MODERN-TCMALLOC-01/build-evidence.json")
    assert raw["runtime_artifact_sha256"] == evidence("ALLOCATOR-HOST-LINK-REPLAY-01/concurrent.json")[
        "libraries"]["google"]["sha256"]
    assert raw["lock_sha256"] == sha256(blob(f"{FOLDER}/MODERN-TCMALLOC-01/MODULE.bazel.lock")).hexdigest()
    return {"attempts": raw["attempts"], "runtime_artifact_sha256": raw["runtime_artifact_sha256"],
            "upstream_revision": raw["upstream_revision"]}


def range_locations(row, lines, report_url):
    locations = []
    for expression in row["lines"].split(" and "):
        match = re.fullmatch(r"(\d+)(?:-(\d+))?", expression)
        assert match
        first = int(match[1])
        last = int(match[2] or match[1])
        assert 1 <= first <= last <= len(lines)
        excerpt = "\n".join(lines[first - 1:last])
        assert excerpt.strip() and not excerpt.startswith("#")
        fragment = f"L{first}" if last == first else f"L{first}-L{last}"
        locations.append({"lines": [first, last], "text": excerpt, "url": f"{report_url}#{fragment}"})
    return locations


def census(checks):
    quality_path = ".github/scripts/check_research_quality.py"
    namespace = {"__name__": "pinned_quality"}
    exec(compile(blob(quality_path), quality_path, "exec"), namespace)
    roster = [
        path for path in git("ls-tree", "--name-only", PIN, f"{FOLDER}/").decode().splitlines()
        if path.endswith(".md")
    ]
    assert len(roster) == 15
    reports = {}
    for path in roster:
        text = blob(path).decode()
        name = Path(path).stem.removeprefix("RT-25-")
        reports[name] = {"path": path, **identity(path), "structural_warnings": namespace["inspect"](text),
                         "claims": []}
    criteria = {}
    for stage in ("stage-0", "stage-7"):
        path = f"research/research-management/registry/{stage}.json"
        for study in json.loads(blob(path))["studies"]:
            if study["id"] in ("cross-platform-replays", "allocator-integration"):
                for row in study["criteria"]:
                    criteria[f"{study['id']}/{row['id']}"] = {
                        **identity(path), "path": path, "test": row["test"], "status": row["status"],
                    }
    sources = {}
    with (HERE / "claims.tsv").open(newline="") as stream:
        for row in csv.DictReader(stream, delimiter="\t"):
            report = reports[row["report"]]
            assert row["check"] in checks or row["check"] == "source"
            assert row["criterion"] in criteria
            references = []
            for relative in row["evidence"].split(";"):
                path = posixpath.normpath(f"{FOLDER}/{relative}")
                sources[path] = identity(path)
                references.append(path)
            assert row["outcome_limit"] and row["falsifier"]
            claim = {key: value for key, value in row.items() if key not in ("report", "lines", "evidence")}
            locations = range_locations(row, blob(report["path"]).decode().splitlines(), report["url"])
            index = len(report["claims"]) + 1
            exact = checks[row["check"]] if row["check"] != "source" else None
            kind = ("exact_source_reading_no_new_run" if exact is None else
                    "partial_recomputation_and_producer_scope" if row["check"] in ("ffi", "rust", "build") else
                    "independent_recalculation_of_retained_data")
            report["claims"].append({"id": f"{row['report']}/{index:02d}", **claim,
                                     "source_ranges": locations, "sources": references,
                                     "reproduction_class": kind})
    assert all(row["claims"] for row in reports.values())
    return {"revision": PIN, "quality_screen": identity(quality_path), "reports": reports,
            "supporting_sources": sources, "affected_registry_criteria": criteria,
            "independent_checks": checks}


def validate_controls():
    """Require distinct provenance and arithmetic falsifiers to trip."""
    controls = {}
    checks = {
        "out_of_bounds_report_coordinate": lambda: range_locations({"lines": "7"}, ["line"], "example"),
        "changed_packet_checksum": lambda: check_packets([
            {"producers": 1, "count": 1024, "payload_bytes": 15161344, "checksum": 7861725309},
        ]),
    }
    for name, check in checks.items():
        try:
            check()
        except AssertionError:
            controls[name] = True
        else:
            raise RuntimeError(f"invalid control survived: {name}")
    return controls


def main():
    checks = {function.__name__: function() for function in (
        linux, darwin, graph, pressure, churn, ffi, llmlang, static, component, rust, build,
    )}
    ledger = census(checks)
    ledger["negative_controls"] = validate_controls()
    print(json.dumps(ledger, indent=2, sort_keys=True, ensure_ascii=False))


if __name__ == "__main__":
    main()
