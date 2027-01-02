#!/usr/bin/env python3
"""Check selected warning and evidence disagreements on immutable audit inputs."""

import hashlib
import json
import subprocess

ROOT = "research/research-management/RT-00"
PIN = "a68387ed99ec2e127311f0b39215622cdfdf34b4"
RELOCATION = f"{ROOT}/RT-00-QUALITY-RULES-QUEUE-RELOCATION-2026-11-24.json"
DELTA = f"{ROOT}/CLAIM-DELTA-2026-12-18"
CASES = (
    ("rt", 4, "missing section for question/problem", "**Question:**"),
    ("rt", 4, "missing section for results", "The single broad-only path"),
    ("rt", 4, "missing section for decision boundary", "This closes only the filename-count discrepancy"),
    ("other-root", 7, "negative/rejected/UNKNOWN cases or justified N/A not located",
     "caching cannot accelerate the first build"),
    ("scenario", 1, "negative/rejected/UNKNOWN cases or justified N/A not located",
     "Before commit, the shared transaction rolls both changes back"),
)


def git(*args):
    return subprocess.check_output(["git", *args])


def read(revision, path):
    return git("show", f"{revision}:{path}")


def main():
    pin = git("rev-parse", PIN).decode().strip()
    relocation = json.loads(read(pin, RELOCATION))
    checked = []
    for kind, rank, warning, phrase in CASES:
        row, = [entry for entry in relocation["queue"]
                if (entry["archive"]["kind"], entry["archive"]["selection_rank"]) == (kind, rank)]
        item = row["archive"]
        data = read(relocation["baseline"], item["path"])
        assert hashlib.sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == item["blob"]
        assert warning in row["archive_warnings"]
        lines = data.decode().splitlines()
        line, = [i for i, text in enumerate(lines, 1) if phrase in text]
        checked.append({"path": item["path"], "blob": item["blob"], "warning": warning,
                        "source_line": line, "witness": phrase})
    reports = json.loads(read(pin, f"{DELTA}/structural-warnings.json"))["reports"]
    cutoff, = [row for row in reports if row["path"].endswith("/RT-35-RETRIEVAL-CUTOFF.md")]
    assert cutoff["warnings"] == []
    measured = json.loads(read(pin, f"{DELTA}/evidence.json"))["retrieval_cutoff"]
    assert measured["python_metadata"]["archived"] != measured["python_metadata"]["fresh"]
    proof = json.loads(read(pin, "research/quality-audit/2026-11-23-pinned-lean-proof-observations.json"))
    assert proof["printed_axioms"]["ObservableRewrite.rewrite_preserves"]
    for row in json.loads(read(pin, f"{ROOT}/QUEUE-AUDIT-2026-12-18/identities.json"))["queue"]:
        assert row["human_review"] == "NOT REVIEWED"
    print(json.dumps({"audit_pin": pin, "queue_baseline": relocation["baseline"],
                      "selected_warning_false_alarms": checked,
                      "zero_warning_reproduction_delta": {"path": cutoff["path"], **measured["python_metadata"]},
                      "proof_environment_example": {"theorem": "ObservableRewrite.rewrite_preserves",
                                                    "axioms": proof["printed_axioms"]["ObservableRewrite.rewrite_preserves"]}},
                     indent=2))


if __name__ == "__main__":
    main()
