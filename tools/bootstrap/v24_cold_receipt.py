"""Normalize the bound v24 directory proof and its enclosing cold provenance."""

import json

from bootstrap_conformance import digest, require
from clean_live_gate import V24_DIRECTORY
from package_suite_receipt import EMPTY_SHA256, artifact
from v24_unified_receipt import check_unified


REFUSALS = ("missing-functions", "changed-row", "missing-signatures", "changed-index",
            "wrong-binding", "wrong-dependencies")
SAME_RUN_RECEIPTS = (
    "v24-frontend-inputs/checked-frontend.json",
    "v24-frontend/v24-front-end-regeneration.json",
    "v24-support-preparation/v24-row-policy.json",
    "package-publications/fresh-publications.json",
    "v24-unified/v24-complete-package.json",
    "v24-unified-directory.stdout",
)


def check_directory_refusals(root, commands, passes):
    indexed = {item["name"]: item for item in commands}
    count = 0
    for level, stages in passes.items():
        for stage in stages:
            for label in REFUSALS:
                name = f"own-package-{label}-{level}-{stage['generation']}"
                require(name in indexed, f"missing directory refusal {name}")
                item = indexed[name]
                require(item["argv"] == [stage["compiler"]["path"], str(root / f"own-package-{label}/bootstrap_scalar")]
                        and type(item["exit"]) is int and item["exit"] == 1
                        and all(item[f"{stream}_sha256"] == EMPTY_SHA256
                                and artifact(root, root / f"{name}.{stream}").stat().st_size == 0
                                for stream in ("stdout", "stderr")), f"invalid directory refusal {name}")
                count += 1
    return count


def check_cold(checkout, root, capture_stamp, stdout, gate):
    origin = {"kind": "fresh-clean-run", "receipt_sha256": digest(artifact(root, capture_stamp))}
    child = json.loads(artifact(root, stdout).read_bytes())
    require(child["capture_origin"] == origin, "cold directory proof used replayed or foreign captures")
    paths = {name: artifact(root, root / name) for name in SAME_RUN_RECEIPTS}
    unified = paths["v24-unified/v24-complete-package.json"]
    require(stdout == paths["v24-unified-directory.stdout"], "unexpected verifier transcript path")
    checked = check_unified(checkout, root, unified)
    require(child == checked and checked["own_package_input"] == "authenticated-package-directory"
            and checked["observations"] == 164 and checked["capture_origin"] == origin,
            "incomplete same-run directory or example proof")
    report = json.loads(unified.read_bytes())
    prepared = json.loads(paths["v24-frontend-inputs/checked-frontend.json"].read_bytes())
    require(prepared["support_preparation_sha256"] == digest(paths["v24-support-preparation/v24-row-policy.json"]),
            "stale support preparation")
    require(prepared["native_abi"]["abi_sha256"] == gate["native_abi"]["metadata_sha256"]
            and prepared["native_abi"]["host_source_sha256"] == gate["native_abi"]["host_source_sha256"],
            "cold proof used different ABI metadata or host primitives")
    checked["directory_refusals"] = check_directory_refusals(unified.parent, report["host_invocations"], checked["passes"])
    checked["scope"] = "adr016-v24-fresh-package-closure"
    checked["directory_revision"] = V24_DIRECTORY
    checked["same_run_receipts"] = {name: digest(path) for name, path in paths.items()}
    checked["compiler_lineage"] = {
        "first_generation": "same-run authored preparation",
        "second_generation": "first generation directory Rust",
        "link_witness": "second generation directory Rust",
        "stage0_compiler_modules_carried": 0,
        "package_support": "authenticated same-run source descriptors and authored regeneration",
        "fixed_host_support": "ABI declarations, bounded file and process I/O, SHA-256, byte framing and assembly",
    }
    checked["native_example_parity"] = "unmeasured"
    return checked
