"""Audit exact research inventory and publication provenance at the plan baseline."""

import csv
from collections import Counter, defaultdict
from hashlib import sha1
import io
import json
from pathlib import Path, PurePosixPath
import platform
import re
import subprocess
import sys
import tarfile
import tempfile
from urllib.parse import urlsplit

BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
ROOT = Path(__file__).resolve().parents[4]
INVENTORY = "research/research-management/RESEARCH-CORPUS-INVENTORY-2026-11-20.json"
PROVENANCE = "research/quality-audit/2026-11-23-publication-provenance.json"
HISTORICAL = "research/quality-audit/2026-11-23-historical-rerun-observations.json"
SNAPSHOTS = "research/references/SNAPSHOT-MANIFEST.json"
SCENARIO = re.compile(r"research-scenario-16(?:[-.]|[a-z][-\.])", re.IGNORECASE)

sys.path.insert(0, str(ROOT / ".github/scripts"))
from audit_research_index_coverage import extract_targets
from audit_research_index_reachability import measure


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, timeout=90)


def pinned_json(path):
    return json.loads(git("show", f"{BASE}:{path}"))


def inventory():
    result = {}
    for entry in git("ls-tree", "-rlz", BASE, "--", "research/").split(b"\0"):
        if entry:
            head, raw_path = entry.split(b"\t", 1)
            mode, kind, oid, size = head.decode().split()
            if kind != "blob" or mode not in {"100644", "100755"}:
                raise ValueError(f"non-regular research entry: {entry!r}")
            result[raw_path.decode()] = (oid, int(size))
    return result


def archive_identity(archive):
    result = {}
    for entry in archive:
        if entry.isfile() and entry.name.startswith("research/"):
            data = archive.extractfile(entry).read()
            header = f"blob {len(data)}\0".encode()
            result[entry.name] = (sha1(header + data).hexdigest(), len(data))
    return result


def legacy_delta(tree):
    legacy = pinned_json(INVENTORY)
    old = {row["path"]: (row["git_blob_sha"], row["size_bytes"]) for row in legacy["artifacts"]}
    if len(old) != len(legacy["artifacts"]):
        raise ValueError("duplicate manifest path")
    current = tree.keys() - {INVENTORY}
    return {
        "manifest": INVENTORY,
        "manifest_blob": tree[INVENTORY][0],
        "reported_revision": legacy["revision"],
        "exact_paths": sum(tree[p] == old[p] for p in current & old.keys()),
        "changed_paths": sorted(p for p in current & old.keys() if tree[p] != old[p]),
        "paths_only_in_current_tree": sorted(current - old.keys()),
        "paths_only_in_legacy_manifest": sorted(old.keys() - current),
    }


def scenario_history():
    # Inspect changed path names (including deleted ones), coalescing merge
    # changes under their constituent commits without following external refs.
    changed = git("log", BASE, "--full-history", "--root", "--format=",
                  "--name-only", "-z", "--no-renames", "--", "research/")
    paths = {raw.decode().strip("\n") for raw in changed.split(b"\0") if raw.strip()}
    matches = sorted(path for path in paths if SCENARIO.match(PurePosixPath(path).name))
    return {
        "reachable_commit_count": int(git("rev-list", "--count", BASE)),
        "shallow": git("rev-parse", "--is-shallow-repository").decode().strip() == "true",
        "matching_path_history": matches,
    }


def provenance():
    manifest = pinned_json(PROVENANCE)
    historical = pinned_json(HISTORICAL)
    results = []
    for row in manifest["reports"]:
        intro, snapshot = row["introduction"], row["snapshot"]
        actual_tree = git("rev-parse", f"{intro}^{{tree}}").decode().strip()
        actual_report = git("rev-parse", f"{intro}:{row['report']}").decode().strip()
        if (actual_tree, actual_report) != (row["intro_tree"], row["intro_report_blob"]):
            raise ValueError(f"publication identity differs: {row['id']}")
        sources = []
        for item in row["sources"]:
            actual = git("rev-parse", f"{snapshot}:{item['path']}").decode().strip()
            if actual != item["blob"]:
                raise ValueError(f"snapshot source identity differs: {item['path']}")
            sources.append({"path": item["path"], "blob": actual})
        results.append({
            "id": row["id"],
            "publication": {"commit": intro, "tree": actual_tree, "path": row["report"], "blob": actual_report},
            "selected_snapshot": snapshot,
            "selected_sources": sources,
            "mode": row["mode"],
            "prior_fresh_ci_rechecks": [
                {"workflow_run_id": historical["workflow_run_id"], "job_id": case["job_id"], "id": case["id"]}
                for case in historical["cases"] if case["commit"] == snapshot
            ],
            "original_execution_snapshot_verified": row["original_execution_snapshot_verified"],
        })
    return results


def reference_census(tree, root):
    snapshots = []
    for source in pinned_json(SNAPSHOTS)["sources"]:
        for item in source["files"]:
            path = item["local"]
            actual, size = tree[path]
            if actual != item["upstream_blob_sha"]:
                raise ValueError(f"reference blob differs from recorded upstream: {path}")
            snapshots.append({"local": path, "source": item["source"], "repository": source["repository"],
                              "upstream_commit": source["commit"], "blob": actual, "bytes": size})
    urls = defaultdict(set)
    for path in sorted(tree):
        if PurePosixPath(path).suffix.lower() not in {".md", ".mdx"}:
            continue
        for target in extract_targets((root / path).read_text(encoding="utf-8")):
            parsed = urlsplit(target)
            if parsed.scheme in {"https", "http"} and parsed.hostname:
                urls[parsed.netloc].add(target)
    return {"snapshot_blobs": snapshots, "urls_by_host": {host: sorted(targets) for host, targets in sorted(urls.items())}}


def run(output):
    tree = inventory()
    with tempfile.TemporaryDirectory(prefix="archive-", dir=output) as temporary:
        directory = Path(temporary)
        archive_bytes = git("archive", BASE)
        with tarfile.open(fileobj=io.BytesIO(archive_bytes)) as archive:
            if archive_identity(archive) != tree:
                raise ValueError("tree metadata and archive byte identities disagree")
            archive.extractall(directory, filter="data")
        navigation = measure(directory)
        references = reference_census(tree, directory)
    blobs = defaultdict(list)
    for path, (oid, _) in sorted(tree.items()):
        blobs[oid].append(path)
    duplicates = {oid: paths for oid, paths in sorted(blobs.items()) if len(paths) > 1}
    with (output / "inventory.csv").open("w", encoding="utf-8", newline="") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(["path", "git_blob_sha1", "bytes"])
        writer.writerows((path, oid, size) for path, (oid, size) in sorted(tree.items()))
    ledger = {
        "baseline": BASE,
        "python": platform.python_version(),
        "git": git("--version").decode().strip(),
        "platform": f"{platform.system()} {platform.machine()}",
        "artifact_count": len(tree),
        "categories_by_direction": dict(sorted(Counter(path.split("/")[1] for path in tree).items())),
        "independent_archive_byte_identification": "all inventory rows agree",
        "exact_blob_duplicates": duplicates,
        "legacy_manifest_delta": legacy_delta(tree),
        "navigation": navigation,
        "reference_census": references,
        "scenario_16": scenario_history(),
        "historical_publication_provenance": provenance(),
    }
    (output / "evidence.json").write_text(json.dumps(ledger, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    output = Path(sys.argv[1]).resolve()
    output.mkdir(parents=True, exist_ok=True)
    run(output)
