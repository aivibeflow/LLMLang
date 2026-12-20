"""Replay the recorded U135 audits and bracket checks without rerunning fixtures."""

import argparse
from collections import defaultdict
import gzip
from hashlib import sha256
import json
from pathlib import Path

from check_stage_rss import ROSTER, controls, recompute
from run_stage_rss import REFERENCE, SUCCESS, audit_record, file_digest, pair_status


def retained(root, files, name):
    receipt = files[name]
    if receipt is None:
        raise ValueError(f"missing {name} artifact")
    path = (root / receipt["file"]).resolve(strict=True)
    path.relative_to(root)
    if file_digest(path) != receipt["sha256"]:
        raise ValueError(f"retained artifact digest mismatch: {name}")
    return gzip.open(path, "rt", encoding="utf-8")


def read_records(root, files, name):
    with retained(root, files, name) as source:
        return [json.loads(line) for line in source]


def recheck(root, row):
    if row["fixture"] != SUCCESS or row.get("audit_result") != SUCCESS or row.get("campaign_stop"):
        return row
    output = dict(row)
    original_error = output.pop("invalid", None)
    if original_error:
        output["original_invalid"] = original_error
        if not original_error.endswith("/audit.log must contain one package audit"):
            return row
    files = row["files"]
    try:
        timings, = read_records(root, files, "timings.jsonl")
        with retained(root, files, "audit.log") as audit:
            package = audit_record(audit.read())
        expected = (row["suite"], row["n"])
        if (timings["suite"], timings["n"], timings["seed"], timings["revision"]) != (*expected, 0, REFERENCE):
            raise ValueError("fixture identity differs from the registered suite, size, seed, or revision")
        if (package["suite"], package["n"]) != expected:
            raise ValueError("saved package audit differs from the registered suite or size")
        if row["suite"] == "migration" and timings["converted_version_hash"] != package["version_hash"]:
            raise ValueError("migration result differs from saved package")
        output.update(timings=timings, package=package)
        if row["arm"] == "instrumented":
            output["checked"] = recompute(read_records(root, files, "markers.jsonl"),
                                          read_records(root, files, "samples.jsonl"), ROSTER[row["suite"]])
        elif files["markers.jsonl"] is not None or "marker_overhead_ns" in timings:
            raise ValueError("control unexpectedly recorded instrumentation")
    except (KeyError, OSError, TypeError, ValueError) as error:
        output["invalid"] = str(error)
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw_campaign", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    root = args.raw_campaign.resolve().parent
    lines = args.raw_campaign.read_text().splitlines()
    first = json.loads(lines[0])
    with gzip.open(root / "controls.json.gz", "rb") as source:
        raw = source.read()
    if sha256(raw).hexdigest() != first["controls_sha256"] or controls(json.loads(raw))["pass"] is not True:
        raise RuntimeError("U135 observer controls failed replay")
    pairs = defaultdict(dict)
    with args.output.open("x", encoding="utf-8") as out:
        for line in lines:
            row = json.loads(line)
            if "fixture" in row:
                row = recheck(root, row)
                pairs[row["suite"], row["n"], row["round"]][row["arm"]] = row
            elif "pair_stage_match" in row:
                pair = pairs[row["suite"], row["n"], row["round"]]
                status = pair_status(pair["instrumented"], pair["control"])
                row = row | {"original_pair_package_match": row["pair_package_match"],
                             "original_pair_stage_match": row["pair_stage_match"]} | status
            out.write(json.dumps(row, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
