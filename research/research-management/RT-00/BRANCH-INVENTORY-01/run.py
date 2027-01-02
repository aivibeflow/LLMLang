"""Verify a continuation branch research tree against the exact earlier inventory."""

import argparse
import csv
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PREVIOUS = HERE.parent / "CORPUS-2026-12-18"
sys.path.insert(0, str(PREVIOUS))
import run as inventory

BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
BRANCH = "1b131a3fe48c22c14acbe30be4007a3c86adeae5"


def entries(path):
    """Read a recorded inventory by full tracked path."""
    with path.open(newline="") as source:
        return {row["path"]: (row["mode"], row["git_blob_sha"], row["size_bytes"])
                for row in csv.DictReader(source, delimiter="\t")}


def main():
    """Verify the archive independently and store only the reproducible inventory delta."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--branch", default=BRANCH)
    args = parser.parse_args()
    baseline = inventory.git("rev-parse", args.branch).decode().strip()
    with TemporaryDirectory(prefix="llmlang-branch-inventory-") as scratch:
        inventory.BASELINE = baseline
        sys.argv = [sys.argv[0], scratch]
        inventory.main()
        root = Path(scratch)
        summary = json.loads((root / "evidence.json").read_text())
        new = entries(root / "inventory.tsv")
    prior = entries(PREVIOUS / "inventory.tsv")
    rows = []
    restored = dict(prior)
    for path in sorted(new.keys() | prior.keys()):
        left, right = prior.get(path), new.get(path)
        if left == right:
            continue
        state = "changed" if left and right else "added" if right else "removed"
        rows.append((state, path, *(left or ("", "", "")), *(right or ("", "", ""))))
        if right is None:
            del restored[path]
        else:
            restored[path] = right
    assert restored == new and len(new) == summary["archive_hashes_verified"]
    args.output.mkdir(parents=True, exist_ok=True)
    with (args.output / "inventory-delta.tsv").open("w", encoding="utf-8", newline="") as output:
        writer = csv.writer(output, delimiter="\t", lineterminator="\n")
        writer.writerow(("state", "path", "previous_mode", "previous_blob", "previous_bytes",
                         "current_mode", "current_blob", "current_bytes"))
        writer.writerows(rows)
    (args.output / "evidence.json").write_text(json.dumps({
        "prior": BASE, "branch": baseline, "exact_inventory_items": len(new),
        "added": sum(row[0] == "added" for row in rows), "changed": sum(row[0] == "changed" for row in rows),
        "removed": sum(row[0] == "removed" for row in rows),
        "duplicates": summary["exact_duplicate_blobs"], "navigation": summary["navigation"],
        "snapshot_files": summary["snapshots"], "translation_candidates": summary["translation_candidates"],
    }, ensure_ascii=False, indent=2) + "\n")


if __name__ == "__main__":
    main()
