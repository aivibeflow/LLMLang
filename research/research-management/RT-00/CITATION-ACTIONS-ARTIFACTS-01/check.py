"""Reconcile observed Actions artifact API visibility with exact cited run IDs."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["applicability_revision"]
CITATION_LEDGER = (
    "research/research-management/RT-00/CITATION-HISTORICAL-BACKLOG-01/backlog.json"
)
ARTIFACT_ROUTE = re.compile(
    r"https://github.com/([A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)/actions/runs/([0-9]+)/artifacts/([0-9]+)"
)
HTTP_LINE = re.compile(r"HTTP/\S+ (\d{3})\b")


def git(*args):
    """Read exact package repository data without needing materialized files."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def cohort():
    """Select redirects with exact GitHub Actions artifact coordinates."""
    revision = PROTOCOL["published_citation_ledger_commit"]
    data = git("show", f"{revision}:{CITATION_LEDGER}")
    assert sha256(data).hexdigest() == PROTOCOL["citation_ledger_sha256"]
    ledger = json.loads(data)
    assert ledger["revision"] == PIN
    selected = {}
    for row in ledger["current_gaps"]:
        if row["category"] != "redirect":
            continue
        match = ARTIFACT_ROUTE.fullmatch(row["url"])
        if match is None:
            continue
        repo, run, artifact = match.groups()
        for location in row["current_locations"]:
            source = f'{PIN}:{location["path"]}'
            assert git("rev-parse", source).decode().strip() == location["blob"]
        key = (repo, int(run), int(artifact))
        assert key not in selected
        selected[key] = row
    return selected


def fetch(job):
    """Capture allowlisted public REST metadata with no artifact download."""
    repo, kind, identity = job
    route = f"repos/{repo}/actions/{kind}/{identity}"
    proc = subprocess.run(["gh", "api", "--include", route], text=True,
                          capture_output=True, timeout=22, check=False)
    status = HTTP_LINE.match(proc.stdout)
    code = int(status[1]) if status else None
    result = {"repo": repo, "kind": kind, "id": identity, "http_status": code,
              "process_exit": proc.returncode}
    if code == 200 and proc.returncode == 0:
        _, _, body = proc.stdout.partition("\n\n")
        payload = json.loads(body)
        fields = ("id", "name", "expired", "expires_at", "size_in_bytes", "digest", "workflow_run") \
            if kind == "artifacts" else ("id", "name", "head_sha", "status", "conclusion", "run_attempt")
        result["metadata"] = {field: payload[field] for field in fields if field in payload}
        if kind == "artifacts" and "workflow_run" in result["metadata"]:
            run = result["metadata"]["workflow_run"]
            if run is not None:
                result["metadata"]["workflow_run"] = {
                    "id": run["id"], "head_sha": run.get("head_sha")
                }
    return result


def identity_check(metadata, expected_id, run_id=None):
    """Require exact response identity and exact artifact-to-run relation."""
    assert metadata["id"] == expected_id
    if run_id is not None:
        assert metadata["workflow_run"]["id"] == run_id


def get_run(row, identity):
    """Return the visible run metadata after checking its REST identity."""
    meta = row.get("metadata")
    if meta is not None:
        identity_check(meta, identity)
    return meta


def get_artifact(row, artifact_id, run_id):
    """Keep expired, absent, unmatched and visible archive conditions separate."""
    meta = row.get("metadata")
    if meta is not None:
        identity_check(meta, artifact_id, run_id)
        assert type(meta["expired"]) is bool
        return "expired" if meta["expired"] else "listed_unexpired"
    return "record_not_visible" if row["http_status"] == 404 else "other_route"


def rejected(call):
    """A falsified identity must fail closed."""
    try:
        call()
    except AssertionError:
        return True
    raise RuntimeError("Identity mutation unexpectedly passed")


def main():
    """Acquire exact REST endpoints or independently verify offline receipts."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    parser.add_argument("--observe", action="store_true")
    args = parser.parse_args()
    selected = cohort()
    inputs = sorted(
        {(repo, "artifacts", artifact) for repo, _, artifact in selected}
        | {(repo, "runs", run) for repo, run, _ in selected}
    )
    if args.observe:
        start = datetime.now(timezone.utc).isoformat(timespec="seconds")
        with ThreadPoolExecutor(max_workers=4) as pool:
            rows = list(pool.map(fetch, inputs))
        metadata = {
            "utc_start": start,
            "utc_end": datetime.now(timezone.utc).isoformat(timespec="seconds"),
            "gh": subprocess.check_output(["gh", "--version"], text=True).splitlines()[0],
            "results": rows,
        }
        args.receipt.write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n")
    else:
        metadata = json.loads(args.receipt.read_text())
    observations = metadata["results"]
    by_key = {(row["repo"], row["kind"], row["id"]): row for row in observations}
    assert set(by_key) == set(inputs) and len(observations) == len(inputs)
    states = Counter()
    with_run = Counter()
    results = []
    for (repo, run, artifact), citation in selected.items():
        archive_row = by_key[repo, "artifacts", artifact]
        run_row = by_key[repo, "runs", run]
        archive = get_artifact(archive_row, artifact, run)
        run_meta = get_run(run_row, run)
        states[archive] += 1
        if run_meta is not None:
            with_run[archive] += 1
            archive_meta = archive_row.get("metadata")
            if archive_meta and archive_meta["workflow_run"]["head_sha"] is not None:
                assert archive_meta["workflow_run"]["head_sha"] == run_meta["head_sha"]
        results.append({"url": citation["url"], "archive_disposition": archive,
                        "artifact": archive_row, "run": run_row,
                        "current_locations": citation["current_locations"]})
    first = next(iter(selected))
    _, expected_run, expected_artifact = first
    good = {"id": expected_artifact, "workflow_run": {"id": expected_run}}
    seen_run_ids = {
        (repo, identity) for repo, kind, identity in inputs
        if kind == "runs" and "metadata" in by_key[repo, kind, identity]
    }
    summary = {
        "revision": PIN, "citation_ledger_commit": PROTOCOL["citation_ledger_commit"],
        "window": {k: metadata[k] for k in ("utc_start", "utc_end", "gh")},
        "affected_urls": len(selected), "distinct_run_ids": sum(k == "runs" for _, k, _ in inputs),
        "visible_run_ids": len(seen_run_ids), "artifact_dispositions": dict(states),
        "artifact_dispositions_with_visible_run": dict(with_run),
        "affected_occurrences": sum(len(item["current_locations"]) for item in results),
        "affected_documents": len({loc["path"] for item in results for loc in item["current_locations"]}),
        "controls": {
            "changed_artifact_id_refused": rejected(
                lambda: identity_check({**good, "id": expected_artifact + 1}, expected_artifact, expected_run)
            ),
            "changed_run_id_refused": rejected(
                lambda: identity_check({**good, "workflow_run": {"id": expected_run + 1}},
                                       expected_artifact, expected_run)
            ),
        },
        "artifacts": results,
    }
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
