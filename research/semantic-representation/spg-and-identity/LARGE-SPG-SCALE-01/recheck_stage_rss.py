"""Replay the recorded U135 audits and bracket checks without rerunning fixtures."""

import argparse
from collections import defaultdict
import gzip
from hashlib import sha256
import json
from pathlib import Path

from check_stage_rss import ROSTER, controls, recompute
from run_stage_rss import (
    AMENDMENT, PROOF_DISCOVERY, PROTOCOL, REFERENCE, SUCCESS, audit_record, file_digest, pair_status,
)
import proof_workload


def retained(root, files, name, binary=False):
    receipt = files[name]
    if receipt is None:
        raise ValueError(f"missing {name} artifact")
    path = (root / receipt["file"]).resolve(strict=True)
    path.relative_to(root)
    if file_digest(path) != receipt["sha256"]:
        raise ValueError(f"retained artifact digest mismatch: {name}")
    return gzip.open(path, "rb") if binary else gzip.open(path, "rt", encoding="utf-8")


def read_records(root, files, name):
    with retained(root, files, name) as source:
        return [json.loads(line) for line in source]


def recheck(root, row, proof=None, machine=None):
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
        subject = REFERENCE if proof is None else proof["registration"]["subject_revision"]
        if (timings["suite"], timings["n"], timings["seed"], timings["revision"]) != (*expected, 0, subject):
            raise ValueError("fixture identity differs from the registered suite, size, seed, or revision")
        if (package["suite"], package["n"]) != expected:
            raise ValueError("saved package audit differs from the registered suite or size")
        if row["suite"] == "migration" and timings["converted_version_hash"] != package["version_hash"]:
            raise ValueError("migration result differs from saved package")
        if proof is not None:
            with retained(root, files, "mapping.pb", binary=True) as mapping:
                proof_workload.ensure_proof(timings, package, mapping.read(), row["n"], machine["proof_tools"])
        output.update(timings=timings, package=package)
        if row["arm"] == "instrumented":
            samples = read_records(root, files, "samples.jsonl")
            if proof is not None:
                if not samples:
                    raise ValueError("missing proof observer journal")
                proof_workload.ensure_observer_run(samples[0], row["command"], machine, PROOF_DISCOVERY)
            output["checked"] = recompute(read_records(root, files, "markers.jsonl"),
                                          samples, ROSTER[row["suite"]])
        elif (files["markers.jsonl"] is not None or "marker_overhead_ns" in timings
              or (proof is not None and files["samples.jsonl"] is not None)):
            raise ValueError("control unexpectedly recorded instrumentation")
    except (KeyError, OSError, TypeError, ValueError) as error:
        output["invalid"] = str(error)
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw_campaign", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--proof-amendment")
    parser.add_argument("--subject-revision")
    parser.add_argument("--harness-revision")
    args = parser.parse_args()
    root = args.raw_campaign.resolve().parent
    lines = args.raw_campaign.read_text().splitlines()
    first = json.loads(lines[0])
    proof = first.get("proof_workload")
    requested = (args.proof_amendment, args.subject_revision, args.harness_revision)
    if proof is not None:
        if not all(requested):
            parser.error("proof recheck requires explicit amendment, subject, and harness identities")
        registered = proof_workload.load_registration(*requested, PROTOCOL, AMENDMENT)
        if (proof != registered or first["protocol_revision"] != PROTOCOL
                or first["implementation_revision"] != args.subject_revision
                or first["harness_revision"] != args.harness_revision
                or first["helper_discovery"] != {"mode": "proc-stat", "revision": AMENDMENT}):
            raise ValueError("recorded proof campaign identity differs from registration")
        directory = Path(__file__).resolve().parent
        names = ("recheck_stage_rss.py", "run_stage_rss.py", "proof_workload.py", "check_stage_rss.py",
                 "proc_stat_discovery.py")
        proof_workload.verify_harness(args.harness_revision, {name: directory / name for name in names}, file_digest)
        if first["campaign_driver_sha256"] != file_digest(directory / "run_stage_rss.py"):
            raise ValueError("recorded campaign driver differs from reviewed revision")
        proof_workload.verify_machine(proof, first["machine"])
    elif any(requested):
        parser.error("explicit proof revision flags require a proof campaign")
    with gzip.open(root / "controls.json.gz", "rb") as source:
        raw = source.read()
    if sha256(raw).hexdigest() != first["controls_sha256"] or controls(json.loads(raw))["pass"] is not True:
        raise RuntimeError("U135 observer controls failed replay")
    if proof is not None and controls(json.loads(raw)).get("helper_discovery", {}).get("revision") != AMENDMENT:
        raise ValueError("recorded proof controls differ from the helper cap amendment")
    pairs = defaultdict(dict)
    scheduled = iter((round_number, arm) for round_number, arms in enumerate(proof_workload.ROUNDS, 1)
                     for arm in arms)
    with args.output.open("x", encoding="utf-8") as out:
        for line in lines:
            row = json.loads(line)
            if "fixture" in row:
                if proof is not None and ((row["suite"], row["n"]) != ("migration", proof_workload.N)
                                          or next(scheduled, None) != (row["round"], row["arm"])):
                    raise ValueError("recorded proof arm differs from the registered schedule")
                row = recheck(root, row, proof, first.get("machine"))
                pairs[row["suite"], row["n"], row["round"]][row["arm"]] = row
            elif "pair_stage_match" in row:
                pair = pairs[row["suite"], row["n"], row["round"]]
                status = pair_status(pair["instrumented"], pair["control"])
                row = row | {"original_pair_package_match": row["pair_package_match"],
                             "original_pair_stage_match": row["pair_stage_match"]} | status
            out.write(json.dumps(row, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
