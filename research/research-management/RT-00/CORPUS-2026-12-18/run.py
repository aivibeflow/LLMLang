#!/usr/bin/env python3
"""Rebuild the exact inventory and structural reconciliation of pinned main."""

import argparse
from collections import defaultdict
import csv
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
MANIFEST = "research/research-management/RESEARCH-CORPUS-INVENTORY-2026-11-20.json"
SNAPSHOTS = "research/references/SNAPSHOT-MANIFEST.json"


def git(*args):
    return subprocess.check_output(["git", *args])


def inventory():
    records = {}
    for entry in git("ls-tree", "-rlz", BASELINE, "--", "research").split(b"\0"):
        if entry:
            metadata, path = entry.decode("utf-8").split("\t", 1)
            mode, kind, oid, size = metadata.split()
            if kind != "blob" or mode not in {"100644", "100755"}:
                raise ValueError(f"Unexpected tree entry {entry!r}")
            records[path] = (mode, oid, int(size))
    return records


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    output = parser.parse_args().output
    output.mkdir(parents=True, exist_ok=True)
    records = inventory()
    historical = json.loads(git("show", f"{BASELINE}:{MANIFEST}"))
    old = {item["path"]: (item["git_blob_sha"], item["size_bytes"])
           for item in historical["artifacts"]}
    current = {path: row[1:] for path, row in records.items() if path != MANIFEST}
    duplicates = defaultdict(list)
    for path, (_, oid, _) in records.items():
        duplicates[oid].append(path)

    with TemporaryDirectory() as directory:
        root = Path(directory)
        with subprocess.Popen(["git", "archive", BASELINE], stdout=subprocess.PIPE) as archive:
            extracted = subprocess.run(["tar", "-xf", "-", "-C", directory], stdin=archive.stdout)
            archive.stdout.close()
            archived_status = archive.wait()
        extracted.check_returncode()
        if archived_status:
            raise subprocess.CalledProcessError(archived_status, archive.args)

        # Independent byte oracle uses archive extraction and object framing.
        archived = {
            path.relative_to(root).as_posix(): path
            for path in (root / "research").rglob("*") if path.is_file()
        }
        assert archived.keys() == records.keys()
        for path, (_, oid, size) in records.items():
            data = archived[path].read_bytes()
            assert len(data) == size
            assert hashlib.sha1(f"blob {size}\0".encode() + data).hexdigest() == oid

        sys.path.insert(0, str(root / ".github/scripts"))
        from audit_research_index_reachability import measure

        navigation = measure(root)
        assert navigation["summary"]["artifacts"] == len(records)
        manifest = json.loads(archived[SNAPSHOTS].read_bytes())
        snapshots = []
        for source in manifest["sources"]:
            for file in source["files"]:
                local = current.get(file["local"])
                snapshots.append({
                    **file,
                    "repository": source["repository"],
                    "commit": source["commit"],
                    "local_matches_manifest": bool(local and local[0] == file["upstream_blob_sha"]),
                })
        translated = []
        for path in sorted(p for p in records if p.endswith(".ru.md")):
            companion = path.removesuffix(".ru.md") + ".md"
            translated.append({
                "russian": path,
                "english_same_stem": companion if companion in records else None,
            })

    with (output / "inventory.tsv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.writer(stream, delimiter="\t", lineterminator="\n")
        writer.writerow(("path", "mode", "git_blob_sha", "size_bytes"))
        writer.writerows((path, *records[path]) for path in sorted(records))
    result = {
        "baseline": BASELINE,
        "archive_hashes_verified": len(records),
        "historical_manifest": {
            "path": MANIFEST,
            "revision": historical["revision"],
            "records": len(old),
            "missing": sorted(current.keys() - old.keys()),
            "extra": sorted(old.keys() - current.keys()),
            "changed_identity": sorted(p for p in current.keys() & old.keys() if current[p] != old[p]),
        },
        "exact_duplicate_blobs": {oid: sorted(paths) for oid, paths in sorted(duplicates.items()) if len(paths) > 1},
        "navigation": {
            key: value for key, value in navigation.items()
            if key != "artifacts_reachable_only_with_directory_links"
        },
        "snapshots": snapshots,
        "translation_candidates": translated,
    }
    (output / "evidence.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
