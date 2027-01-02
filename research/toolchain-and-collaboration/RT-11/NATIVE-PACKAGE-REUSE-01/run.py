"""Benchmark conservative local artifact reuse around the real native Toolchain action."""

import argparse
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
import json
import os
from pathlib import Path
import platform
from random import Random
import shutil
from statistics import median
from tempfile import TemporaryDirectory
from time import perf_counter_ns
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASELINE = "4f88ed653e52dad0ceab27c158ab0ee7cd7af7f9"
SOURCE = HERE.parent / "SHIPPED-EDIT-REPLAY-01/run.py"
LOADER = spec_from_file_location("shipped_edits", SOURCE)
shipped = module_from_spec(LOADER)
LOADER.loader.exec_module(shipped)
CASES = ("unchanged", "greeting", "unused-dependency-member")
SEED = 319


def exact_key(subject):
    """Resolve an action only within the pinned fixture environment."""
    return sha256(json.dumps(subject, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def artifact(path, expected):
    """Read retained executable bytes and check the digest registered on insertion."""
    body = path.read_bytes()
    return body if sha256(body).hexdigest() == expected else None


def build(client, journal, subject):
    """Run the normal Toolchain request and collect output and instrumented compiler events."""
    return shipped.stage(client.call, journal, "build_package", shipped.build_args(subject["snapshot_id"]))


def run_case(binary, root, case, tools, order):
    """Compare full builds with an exact-key cache primed in the same catalog."""
    journal = root.with_suffix(".jsonl")
    journal.touch()
    with patch.dict(os.environ, {"LLMLANG_TIMING_JOURNAL": str(journal)}):
        with shipped.server(binary, root) as client:
            builtin, syscalls, app = (client.call("import_package", {"path": str(p)}) for p in (
                shipped.BUILTIN, shipped.PROVIDER, shipped.EXAMPLE,
            ))
            baseline = {"snapshot_id": app["snapshot_id"], "providers": [builtin["snapshot_id"], syscalls["snapshot_id"]],
                        "tools": tools, "target": "linux-x86_64", "optimize": False, "artifact_kind": "process"}
            output, _ = build(client, journal, baseline)
            initial = Path(output["artifact"])
            prime_bytes = initial.read_bytes()
            retained = root / "cached-program"
            retained.write_bytes(prime_bytes)
            retained.chmod(0o700)
            primed_digest = sha256(prime_bytes).hexdigest()
            key = exact_key(baseline)
            current = baseline
            if case != "unchanged":
                workspace = client.call("open_workspace", {"snapshot_id": app["snapshot_id"]})
                changed, depot = shipped.edit(client, workspace, case)
                verified = client.call("verify_workspace", shipped.scope(changed))["report"]
                assert verified["ok"]
                publication = client.call("commit_workspace", shipped.scope(changed))
                current = baseline | {"snapshot_id": publication["snapshot_id"]}
                if depot:
                    current["providers"] = [builtin["snapshot_id"], depot["snapshot_id"]]
            greeting = b"Hello, LLMLang!\n" if case == "greeting" else b"Hello, world!\n"
            rows = {}
            for route in order:
                start = perf_counter_ns()
                hit = route == "incremental" and exact_key(current) == key and artifact(retained, primed_digest) is not None
                if hit:
                    path = retained
                    stages = {"server": [], "ns": 0, "counters": None}
                else:
                    result, stages = build(client, journal, current)
                    path = Path(result["artifact"])
                until = perf_counter_ns() - start
                compiler = [event["elapsed_ns"] for event in stages["server"] if event["category"] == "compiler"]
                rows[route] = {"route_ns": until, "server": stages, "result": shipped.observe(path, greeting),
                               "compiler_events": len(compiler), "compiler_ns": sum(compiler),
                               "cache_hit": hit, "artifact_sha256": shipped.digest(path)}
            assert rows["full"]["result"] == rows["incremental"]["result"]
            assert rows["incremental"]["cache_hit"] == (case == "unchanged")
            retained.write_bytes(prime_bytes + b"fixture-control")
            assert artifact(retained, primed_digest) is None
            assert all(exact_key(baseline | change) != key for change in (
                {"tools": tools | {"renderer_policy": "other"}}, {"target": "other"}, {"optimize": True},
                {"providers": list(reversed(baseline["providers"]))},
            ))
    return {"base": baseline, "current": current, "rows": rows, "corrupt_primed_bytes_refused": True}


def summarize(pairs):
    """Derive paired ranges and direct timing and work shares from raw samples."""
    results = {}
    for case in CASES:
        selected = [pair["result"]["rows"] for pair in pairs if pair["case"] == case]
        ratios = [pair["full"]["route_ns"] / pair["incremental"]["route_ns"] for pair in selected]
        summary = {"paired_ratio_median": median(ratios), "paired_ratio_range": [min(ratios), max(ratios)]}
        for route in ("full", "incremental"):
            rows = [pair[route] for pair in selected]
            summary[route] = {"median_route_ns": median(row["route_ns"] for row in rows),
                              "cache_hits": sum(row["cache_hit"] for row in rows),
                              "compiler_events": [row["compiler_events"] for row in rows],
                              "compiler_share": median(row["compiler_ns"] / row["route_ns"] for row in rows)}
        results[case] = summary
    return results


def main():
    """Run fixed-CPU paired timings and record sources, environment and observed work."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--repetitions", type=int, default=7)
    args = parser.parse_args()
    assert args.repetitions > 0
    rustc = Path(shutil.which(os.environ.get("RUSTC", "rustc"))).resolve(strict=True)
    wrapper = HERE.parent / "NATIVE-BUILD-REPLAY-01/rustc_remap.py"
    tools = {"server": shipped.digest(args.server), "rustc": shipped.digest(rustc), "wrapper": shipped.digest(wrapper),
             "renderer_policy": "pinned-draft-native-process-fixture-v1", "kernel": platform.release()}
    options = {"RUSTC": str(wrapper), "LLMLANG_RESEARCH_REAL_RUSTC": str(rustc)}
    rng = Random(SEED)
    pairs = []
    with patch.dict(os.environ, options), TemporaryDirectory(prefix="llmlang-native-cache-") as scratch:
        for trial in range(args.repetitions):
            cases = list(CASES)
            rng.shuffle(cases)
            for case in cases:
                order = ["full", "incremental"]
                rng.shuffle(order)
                try:
                    result = run_case(args.server, Path(scratch) / f"{trial}-{case}", case, tools, order)
                finally:
                    shipped.shutdown_suite_daemons()
                pairs.append({"trial": trial, "case": case, "order": order, "result": result})
    print(json.dumps({"baseline": BASELINE, "seed": SEED, "python": platform.python_version(),
                      "affinity": sorted(os.sched_getaffinity(0)), "tools": tools,
                      "sources": {path.name: shipped.digest(path) for path in (SOURCE, Path(__file__))},
                      "pairs": pairs, "summary": summarize(pairs)}, indent=2))


if __name__ == "__main__":
    main()
