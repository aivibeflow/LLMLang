"""Verify exact archive digests for all 31 artifact citations without extraction."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from hashlib import sha256
import io
import json
from pathlib import Path
import re
import subprocess
from zipfile import BadZipFile, ZipFile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["revision"]
EVIDENCE = "research/research-management/RT-00/CITATION-ACTIONS-ARTIFACTS-01/evidence.json"
STATUS = re.compile(rb"\(HTTP (\d{3})\)")


def cohort():
    """Bind every download ID to the earlier pinned public metadata fields."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:{EVIDENCE}"], cwd=ROOT)
    evidence = json.loads(raw)
    rows = {}
    for citation in evidence["artifacts"]:
        artifact = citation["artifact"]
        run = citation["run"]
        meta = artifact["metadata"]
        assert artifact["repo"] == run["repo"]
        assert artifact["id"] == meta["id"]
        assert run["id"] == meta["workflow_run"]["id"] and meta["expired"] is False
        assert meta["workflow_run"]["head_sha"] == run["metadata"]["head_sha"]
        assert re.fullmatch(r"sha256:[0-9a-f]{64}", meta["digest"])
        key = (artifact["repo"], meta["id"])
        assert key not in rows
        rows[key] = {"repo": key[0], "artifact_id": key[1], "run_id": run["id"],
                     "head_sha": run["metadata"]["head_sha"],
                     "expected_archive_sha256": meta["digest"].split(":", 1)[1],
                     "expected_bytes": meta["size_in_bytes"],
                     "citation_url": citation["url"]}
    assert len(rows) == 31
    return rows, sha256(raw).hexdigest()


def directory(body):
    """Inspect the central directory only, without opening ZIP members."""
    try:
        with ZipFile(io.BytesIO(body)) as archive:
            entries = archive.infolist()
            return {"is_zip": True, "entries": len(entries),
                    "declared_uncompressed_bytes": sum(entry.file_size for entry in entries)}
    except BadZipFile:
        return {"is_zip": False}


def download(subject):
    """Use the standard read-only archive route and discard raw ZIP bytes."""
    route = f'repos/{subject["repo"]}/actions/artifacts/{subject["artifact_id"]}/zip'
    try:
        completed = subprocess.run(["gh", "api", route], capture_output=True,
                                   check=False, timeout=35)
    except subprocess.TimeoutExpired:
        return {**subject, "client_timeout": True}
    if completed.returncode:
        status = STATUS.search(completed.stderr)
        return {**subject, "process_exit": completed.returncode,
                "error_http_status": int(status[1]) if status else None}
    content = completed.stdout
    return {**subject, "process_exit": 0, "received_bytes": len(content),
            "received_sha256": sha256(content).hexdigest(), **directory(content)}


def handoff(subject, item):
    """Independently hash connector-provided bytes, excluding its file reference."""
    state = item["disposition"]
    result = {**subject, "connector_disposition": state}
    if state != "materialized":
        return {**result, "process_exit": 1}
    path = Path(item["path"])
    assert path.name == f'llmlang-cited-artifact-{subject["artifact_id"]}.zip'
    assert path.is_file() and not path.is_symlink()
    content = path.read_bytes()
    assert len(content) == item["transferred_bytes"]
    return {**result, "process_exit": 0, "received_bytes": len(content),
            "received_sha256": sha256(content).hexdigest(), **directory(content)}


def bind(row, expected):
    """Enforce the exact earlier identity on retained observations."""
    assert all(row.get(field) == value for field, value in expected.items())


def disposition(row):
    """Treat structure and exact bytes as separate necessary checks."""
    if row.get("client_timeout"):
        return "timeout"
    if row["process_exit"]:
        return "download_refused"
    if not row["is_zip"]:
        return "non_zip"
    if row["received_bytes"] != row["expected_bytes"]:
        return "size_mismatch"
    if row["received_sha256"] != row["expected_archive_sha256"]:
        return "digest_mismatch"
    return "exact_archive"


def fails(check):
    """An intentionally mismatched identity must fail its binding check."""
    try:
        check()
    except AssertionError:
        return True
    raise RuntimeError("invalid binding accepted")


def main():
    """Acquire original ZIP bytes or validate the existing sanitized receipt."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("receipt", type=Path)
    cli.add_argument("--observe", action="store_true")
    cli.add_argument("--connector-files", type=Path)
    args = cli.parse_args()
    inputs, digest = cohort()
    if args.connector_files is not None:
        assert not args.observe
        now = datetime.now(timezone.utc).isoformat(timespec="seconds")
        files = json.loads(args.connector_files.read_text())
        material = {(row["repo"], row["artifact_id"]): row for row in files}
        assert keys_match(material, inputs, len(files))
        rows = [handoff(subject, material[key]) for key, subject in inputs.items()]
        receipt = {"revision": PIN, "metadata_sha256": digest,
                   "verified_utc": now, "acquisition_route": "GitHub connector and file handoff",
                   "rows": rows}
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    elif args.observe:
        start = datetime.now(timezone.utc).isoformat(timespec="seconds")
        with ThreadPoolExecutor(max_workers=4) as executor:
            rows = list(executor.map(download, inputs.values()))
        receipt = {
            "revision": PIN, "metadata_sha256": digest,
            "started_utc": start, "ended_utc": datetime.now(timezone.utc).isoformat(timespec="seconds"),
            "gh": subprocess.check_output(["gh", "--version"], text=True).splitlines()[0],
            "rows": rows,
        }
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    else:
        receipt = json.loads(args.receipt.read_text())
    assert receipt["revision"] == PIN and receipt["metadata_sha256"] == digest
    results = receipt["rows"]
    keyed = {(row["repo"], row["artifact_id"]): row for row in results}
    assert keys_match(keyed, inputs, len(results))
    for key, row in keyed.items():
        bind(row, inputs[key])
    counts = Counter(disposition(row) for row in results)
    exact = [row for row in results if disposition(row) == "exact_archive"]
    first = next(iter(inputs))
    subject = inputs[first]
    row = keyed[first]
    digest_control = {**subject, "process_exit": 0, "is_zip": True,
                      "received_bytes": subject["expected_bytes"], "received_sha256": "0" * 64}
    assert counts.total() == 31
    summary = {
        **{key: value for key, value in receipt.items() if key != "rows"},
        "total_artifacts": len(results),
        "observed_dispositions": dict(counts),
        "exact_bytes": sum(item["received_bytes"] for item in exact),
        "exact_zip_directory_entries": sum(item["entries"] for item in exact),
        "eligible_total_bytes": sum(item["expected_bytes"] for item in inputs.values()),
        "controls": {
            "switched_run_refused": fails(lambda: bind({**row, "run_id": row["run_id"] + 1}, subject)),
            "missing_outcome_refused": not keys_match(dict(list(keyed.items())[1:]), inputs, len(results)),
            "changed_archive_digest_refused": disposition(digest_control) == "digest_mismatch",
        },
    }
    assert all(summary["controls"].values())
    print(json.dumps(summary, indent=2, sort_keys=True))


def keys_match(keyed, inputs, observed_count):
    """Require the exact input roster once each."""
    return len(keyed) == observed_count and keyed.keys() == inputs.keys()


if __name__ == "__main__":
    main()
