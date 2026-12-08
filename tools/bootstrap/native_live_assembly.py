"""Explain the pinned live producer assembly mismatch from archived bytes."""

import argparse
import gzip
from itertools import permutations
import json
import os
from pathlib import Path
import subprocess
import sys

from bootstrap.native_live_receipt import PRODUCER_INPUTS, SNAPSHOT, digest, spans
from bootstrap_conformance import BootstrapError, require


BASELINE = "aea79cfe3b543f6f5aff44efad582b0e3d591dcff0207555917c27f9a1a0fdc0"
RERUN = "4cd57125356589ce831352be8be2728652fda1f4223dfdc734ebb5f06e7210ba"
TRANSPORT = "60e8ceea58aefd8d19dcab0e57ab6bdfad5cde3f7b4a65fdea608ef818ed5dde"
REQUEST_ORDER = ("active-checker", "checker-rewriter", "active-lowerer")


def receipt(path, expected):
    raw = gzip.decompress(path.read_bytes()) if path.suffix == ".gz" else path.read_bytes()
    require(digest(raw) == expected, f"{path.name}: receipt identity differs")
    result = json.loads(raw)
    require(result["seed_snapshot"] == SNAPSHOT and result["lowerer_input_mode"] == "live_authored_carrier_pipe",
            "unexpected receipt profile")
    return result


def resolve_assembly(baseline, rerun, captured):
    reference = rerun["levels"]["O0"]["passes"][0]["producer"]
    require(digest(captured) == reference["assembled_rust_sha256"], "capture differs from the rerun receipt")
    transport_offset = captured.index(b"mod v22_runtime_input {")
    transport = captured[transport_offset:]
    require(digest(transport) == TRANSPORT, "host transport differs")
    intervals = spans(captured[:transport_offset], reference["compiler_owned_inputs"])
    modules = {name: captured[start:stop] for name, (start, stop) in intervals.items()}

    def assemble(order):
        return b"\n".join([*(modules[name] for name in order), transport])

    actual_order = sorted(intervals, key=lambda name: intervals[name][0])
    require(assemble(actual_order) == captured, "recorded modules and host tail do not cover the capture")
    candidates = {}
    for order in permutations(name for name in modules if name != "field_end"):
        order = ("field_end", *order)
        data = assemble(order)
        candidates[digest(data)] = (order, data)
    require(len(candidates) == 6, "ambiguous assembly permutation")

    runs = {}
    for label, provenance in (("published", baseline), ("rerun", rerun)):
        runs[label] = {}
        for optimization, level in provenance["levels"].items():
            require(level["host_producer_transport_sha256"] == TRANSPORT, "host transport receipt differs")
            generations = [level["preparation"], *level["passes"]]
            records = []
            for generation in generations:
                producer = generation["producer"]
                require({name: item["rust_sha256"] for name, item in producer["compiler_owned_inputs"].items()}
                        == {name: digest(module) for name, module in modules.items()},
                        "per-module Rust differs between invocations")
                sha = producer["assembled_rust_sha256"]
                require(sha in candidates, "cannot reconstruct receipt assembly from exact archived bytes")
                records.append({
                    "generation": generation["generation"], "producer_order": candidates[sha][0],
                    "producer_rust_sha256": sha, "producer_elf_sha256": producer["executed_elf_sha256"],
                    "launcher_rust_sha256": generation["launcher"]["assembled_rust_sha256"],
                    "launcher_elf_sha256": generation["launcher"]["executed_elf_sha256"],
                })
            runs[label][optimization] = {
                "generations": records,
                "reader_sha_rlib_sha256": level["authored_lowerer_carrier"]["reader_sha_archive_sha256"],
                "stdio_rlib_sha256": level["host_link_inputs"]["stdio_archive_sha256"],
            }

    old_order, old = candidates[baseline["levels"]["O0"]["passes"][0]["producer"]["assembled_rust_sha256"]]
    current_order = tuple(actual_order)
    position = next((index for index, (left, right) in enumerate(zip(old, captured, strict=True))
                     if left != right), None)
    require(position is not None, "published assembly unexpectedly equals captured bytes")
    return {
        "captured_bytes": len(captured), "host_transport_sha256": digest(transport),
        "module_sha256": {name: digest(module) for name, module in modules.items()},
        "first_difference": {
            "byte_offset": position, "line": old.count(b"\n", 0, position) + 1,
            "column": position - old.rfind(b"\n", 0, position),
            "published_module": next(left for left, right in zip(old_order, current_order, strict=True)
                                     if left != right),
            "rerun_module": next(right for left, right in zip(old_order, current_order, strict=True)
                                 if left != right),
        },
        "runs": runs,
    }, assemble


def check_hash_seeds(result, assemble):
    # These names and the comprehension mirror the pinned producer loop.
    expression = (
        "import json, sys; "
        "auth_requests = [(name, None, None, None) for name in json.loads(sys.argv[1])]; "
        "targets = {name for name, _argv, _data, _status in auth_requests}; "
        "active_rust = {name: name for name in targets}; print(json.dumps(list(active_rust)))"
    )
    symbols = {row: symbol for symbol, row in PRODUCER_INPUTS.items()}
    observed = {}
    for seed, label in (("1", "published"), ("3", "rerun")):
        iteration = subprocess.check_output(
            [sys.executable, "-B", "-c", expression, json.dumps(REQUEST_ORDER)],
            env={**os.environ, "PYTHONHASHSEED": seed}, text=True, timeout=15,
        )
        order = ("field_end", *(symbols[name] for name in json.loads(iteration)))
        generated = digest(assemble(order))
        require(generated == result["runs"][label]["O0"]["generations"][1]["producer_rust_sha256"],
                f"Python hash seed {seed} did not reproduce the pinned assembly")
        observed[seed] = {"producer_order": order, "producer_rust_sha256": generated}
    return observed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("published", "rerun", "producer-rust"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--check-hash-seeds", action="store_true",
                        help="replay the two recorded orders using Python 3.12")
    args = parser.parse_args()
    try:
        result, assemble = resolve_assembly(
            receipt(args.published, BASELINE), receipt(args.rerun, RERUN), args.producer_rust.read_bytes())
        if args.check_hash_seeds:
            result["hash_seed_replay"] = check_hash_seeds(result, assemble)
        print(json.dumps(result, indent=2, sort_keys=True))
    except (BootstrapError, KeyError, OSError, ValueError, subprocess.SubprocessError) as exc:
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
