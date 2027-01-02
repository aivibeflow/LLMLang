#!/usr/bin/env python3
"""Audit the archived path histories and probe the checkout of exact Git trees."""

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import platform
import subprocess
from tempfile import TemporaryDirectory
import unicodedata

import run as fixture

BASELINE = "0ccfd8e0497c50467288b21e49ace4ab116346c7"
ARCHIVE = Path(__file__).with_name("evidence.json")
PAYLOADS = (b"fixture-profile-v1\n", b"provider-ours\n", b"provider-theirs\n")


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def filesystem(root):
    system = platform.system()
    if system == "Linux":
        return subprocess.check_output(["stat", "-f", "-c", "%T", str(root)], text=True).strip()
    if system == "Darwin":
        return subprocess.check_output(["stat", "-f", "%T", str(root)], text=True).strip()
    return "unidentified"


def independent_profile(paths, profile):
    """Pairwise compare the explicit directory and file inventory."""
    entries = set()
    for path in map(PurePosixPath, paths):
        entries.add((path.as_posix(), "file"))
        entries.update((parent.as_posix(), "directory") for parent in path.parents if parent.parts)
    keys = {}
    for path, kind in sorted(entries):
        if profile == "bytes":
            key = path
        elif profile == "ascii-fold":
            key = path.translate(str.maketrans("ABCDEFGHIJKLMNOPQRSTUVWXYZ", "abcdefghijklmnopqrstuvwxyz"))
        elif profile == "nfc":
            key = unicodedata.normalize("NFC", path)
        else:
            key = unicodedata.normalize("NFC", unicodedata.normalize("NFC", path).casefold())
        keys.setdefault(key, []).append([path, kind])
    return {key: values for key, values in keys.items() if len(values) > 1}


def checkout_tree(scratch, row, flag):
    """Build the archived tree without files and record the native checkout."""
    repo = scratch / f"{row['case']}-{flag}"
    repo.mkdir()
    fixture.git(repo, "init", "-qb", "main", "--object-format=sha1")
    fixture.git(repo, "config", "core.ignorecase", flag)
    expected = {}
    for name, payload in zip((fixture.BASE_PATH, row["ours_path"], row["theirs_path"]), PAYLOADS, strict=True):
        blob = subprocess.run(["git", "-C", str(repo), "hash-object", "-w", "--stdin"],
                              input=payload, capture_output=True, check=True, timeout=30).stdout.decode().strip()
        assert blob == row["blobs"][name]
        fixture.git(repo, "update-index", "--add", "--cacheinfo", f"100644,{blob},{name}")
        expected[name] = sha256(payload)
    tree = fixture.output(repo, "write-tree").decode().strip()
    assert tree == row["tree"], (row["case"], tree, row["tree"])
    assert fixture.tree_rows(repo, tree) == row["blobs"]
    result = fixture.git(repo, "checkout-index", "--all", check=False)
    files = fixture.materialized(repo)
    fixture.git(repo, "fsck", "--full", "--no-progress")
    return {"exit": result.returncode, "exact_inventory_and_contents": files == expected,
            "materialized_sha256": files, "stderr": result.stderr.decode("utf-8", errors="replace").strip()}


def compare(root, archived, replay_original):
    record = {"filesystem": filesystem(root)}
    with TemporaryDirectory(dir=root, prefix="llmlang-path-recheck-") as target:
        scratch = Path(target)
        if replay_original:
            original = json.loads(json.dumps(fixture.run(scratch)))
            differences = [key for key in archived if archived[key] != original.get(key)]
            assert set(differences) <= {"git", "system", "python", "unicode_data"}, differences
            record["history_replay"] = {
                "histories": original["histories"], "clean": original["native_clean"],
                "ordinary_conflicts": original["native_conflicts"], "clones": original["clean_clones"],
                "add_refusals": original["git_add_refusals"], "archive_metadata_differences": differences,
            }
        record["tree_checkouts"] = {
            row["case"]: {flag: checkout_tree(scratch, row, flag) for flag in ("false", "true")}
            for row in archived["observations"] if row["git"] == "clean"
        }
        if replay_original:
            assert all(probe["exit"] == 0 and probe["exact_inventory_and_contents"]
                       for flags in record["tree_checkouts"].values() for probe in flags.values())
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("roots", nargs="+", type=Path)
    parser.add_argument("--native-only", action="store_true",
                        help="Use only archived-tree checkout on a target with unknown naming rules.")
    options = parser.parse_args()
    archived = json.loads(ARCHIVE.read_bytes())
    policies = ("bytes", "ascii-fold", "nfc", "nfc-fold")
    modeled = {
        row["case"]: {profile: independent_profile(row["blobs"], profile) for profile in policies}
        for row in archived["observations"] if row["git"] == "clean"
    }
    assert len(modeled) == 14
    assert all(bool(modeled[row["case"]]["nfc-fold"]) == (row["expected"] != "accepted")
               for row in archived["observations"] if row["git"] == "clean")
    counts = {profile: sum(bool(row[profile]) for row in modeled.values()) for profile in policies}
    assert counts == {"bytes": 0, "ascii-fold": 4, "nfc": 2, "nfc-fold": 8}, counts
    ledger = {
        "schema": "llmlang-rt24-path-profile-replay/1", "baseline": BASELINE,
        "source_sha256": {name: sha256(Path(__file__).with_name(name).read_bytes())
                          for name in ("replay.py", "evidence.json", "run.py")},
        "python": platform.python_version(), "unicode": unicodedata.unidata_version,
        "git": fixture.output(options.roots[0], "--version").decode().strip(),
        "system": platform.system(), "kernel": platform.release(), "machine": platform.machine(),
        "counts": counts, "modeled_cases": modeled,
        "native_runs": [compare(root, archived, not options.native_only) for root in options.roots],
    }
    print(json.dumps(ledger, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
