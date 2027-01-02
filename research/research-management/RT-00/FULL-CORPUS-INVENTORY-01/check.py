"""Materialize and independently validate one complete pinned Git corpus roster."""

import argparse
from collections import Counter
import csv
import gzip
from hashlib import sha256
from io import StringIO
import json
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "a8e39b3b93aea8b4dde7aded2c316946b741ad01"
PREVIOUS = HERE.parent / "STREAMED-INVENTORY-01/check.py"
COLUMNS = ("path", "mode", "git_blob", "bytes", "payload_sha256", "historical_identity")


def git(*args):
    """Read objects and tree metadata from the pinned repository."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def roster(artifacts, historic, digests, manifest):
    """Build path-sorted material metadata and record historical identity applicability."""
    rows = []
    for path, (mode, oid, size) in sorted(artifacts.items()):
        if path == manifest:
            status = "historical-manifest-self"
        elif path not in historic:
            status = "unlisted"
        elif historic[path] != (oid, size):
            status = "changed"
        else:
            status = "same"
        rows.append((path, mode, oid, str(size), digests[oid], status))
    return rows


def as_tsv(rows):
    """Serialize exact path metadata using fixed columns and line endings."""
    target = StringIO(newline="")
    writer = csv.writer(target, delimiter="\t", lineterminator="\n")
    writer.writerow(COLUMNS)
    writer.writerows(rows)
    return target.getvalue().encode("utf-8")


def validate(archive, rows):
    """Reject a roster whose header, ordering, completeness or metadata differs."""
    expected = iter(rows)
    reader = csv.reader(StringIO(gzip.decompress(archive).decode("utf-8"), newline=""), delimiter="\t")
    if tuple(next(reader, ())) != COLUMNS:
        raise ValueError("roster columns")
    for incoming in reader:
        want = next(expected, None)
        if want is None or tuple(incoming) != want:
            raise ValueError("roster row differs")
    if next(expected, None) is not None:
        raise ValueError("roster truncated")


def negative_controls(rows):
    """Check missing, repeated and stale metadata in recompressed archive controls."""
    first = rows[0]
    changed = first[:4] + ("0" * 64,) + first[5:]
    controls = {"truncated": (rows[:-1], "roster truncated"),
                "extra-path": (rows + [first], "roster row differs"),
                "stale-payload": ([changed, *rows[1:]], "roster row differs")}
    outcomes = {}
    for name, (variant, reason) in controls.items():
        try:
            validate(gzip.compress(as_tsv(variant), mtime=0), rows)
        except ValueError as error:
            assert str(error) == reason
            outcomes[name] = reason
        else:
            raise AssertionError(f"Roster mutation accepted: {name}")
    return outcomes


def main():
    """Rebuild from archived objects and compare the export without writing a checkout."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--export", required=True, type=Path)
    parser.add_argument("--generate", action="store_true")
    args = parser.parse_args()
    pinned_helper = git("show", f"{PIN}:{PREVIOUS.relative_to(ROOT)}")
    assert PREVIOUS.read_bytes() == pinned_helper
    helpers = runpy.run_path(str(PREVIOUS))
    entries = helpers["tree"](PIN)
    artifacts = helpers["artifacts"](entries)
    manifest = helpers["MANIFEST"]
    raw_manifest = git("show", f"{PIN}:{manifest}")
    declared = json.loads(raw_manifest)["artifacts"]
    historic = {row["path"]: (row["git_blob_sha"], row["size_bytes"]) for row in declared}
    assert len(historic) == len(declared)
    sizes = {oid: size for _, oid, size in artifacts.values()}
    digests = {}
    algorithm = git("rev-parse", "--show-object-format").decode().strip()
    with subprocess.Popen(["git", "cat-file", "--batch"], cwd=ROOT, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as process:
        for oid, size in sorted(sizes.items()):
            data = helpers["read_blob"](process, oid, size, algorithm)
            digests[oid] = sha256(data).hexdigest()
        process.stdin.close()
        assert process.wait() == 0
    rows = roster(artifacts, historic, digests, manifest)
    canonical = as_tsv(rows)
    if args.generate:
        args.export.write_bytes(gzip.compress(canonical, mtime=0))
    archive = args.export.read_bytes()
    validate(archive, rows)
    assert gzip.decompress(archive) == canonical
    receipt = {"checkpoint": PIN, "helper_sha256": sha256(pinned_helper).hexdigest(),
               "paths": len(rows), "documents": sum(helpers["is_doc"](row[0]) for row in rows),
               "unique_blobs": len(sizes), "unique_payload_bytes": sum(sizes.values()),
               "total_path_bytes": sum(size for _, _, size in artifacts.values()),
               "historical_manifest_sha256": sha256(raw_manifest).hexdigest(),
               "historical_records_absent_from_tree": sorted(historic.keys() - artifacts.keys()),
               "historical_identity_by_path": dict(Counter(row[-1] for row in rows)),
               "area_counts": dict(Counter(row[0].split("/")[1] for row in rows)),
               "compressed_export_sha256": sha256(archive).hexdigest(),
               "tsv_sha256": sha256(canonical).hexdigest(), "controls": negative_controls(rows)}
    print(json.dumps(receipt, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
