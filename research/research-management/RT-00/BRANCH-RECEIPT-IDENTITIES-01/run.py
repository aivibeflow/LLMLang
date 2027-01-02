"""Check exact source digest references in the pinned research continuation ledgers."""

from collections import Counter, defaultdict
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path, PurePosixPath
import posixpath
import re
import subprocess
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "6a39f0b9be086342953920e60bdfc54409863b09"
BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
MAPS = {"archive_replay_sources_sha256", "input_sources_sha256", "source_digests", "file_sha256",
        "fixture_sha256", "input_sha256", "prototype_sha256", "inputs", "source_files",
        "source_sha256", "sources", "sources_sha256"}
SCALARS = {"runner_sha256": "run.py", "run_sha256": "run.py"}
SUFFIXES = frozenset((".json", ".csv", ".tsv", ".md", ".py", ".rs", ".lean", ".c", ".cc", ".h",
                      ".smt2", ".toml", ".lock", ".tla", ".cfg", ".llmlang", ".dfy", ".go", ".cpc"))
HEX = re.compile(r"^[0-9a-f]{64}$")


def git(*args):
    """Read the exact tracked revision and immutable archives."""
    return subprocess.check_output(("git", "-C", str(ROOT), *args), timeout=30)


def archive(revision):
    """Load receipt documents and exact source digests from one Git archive."""
    payload = git("archive", revision)
    digests, ledgers = {}, {}
    with tarfile.open(fileobj=BytesIO(payload), mode="r:") as tar:
        for entry in tar:
            path = PurePosixPath(entry.name)
            if not entry.isfile() or path.suffix not in SUFFIXES:
                continue
            source = tar.extractfile(entry).read()
            name = path.as_posix()
            digests[name] = sha256(source).hexdigest()
            if path.name == "evidence.json" and name.startswith("research/"):
                ledgers[name] = source
    return digests, ledgers


def identities(doc):
    """Recognize the common flat source digest maps and single runner fields."""
    for field, value in sorted(doc.items()):
        if field in MAPS and isinstance(value, dict):
            for label, digest in sorted(value.items()):
                if isinstance(digest, str) and HEX.fullmatch(digest):
                    yield field, label, digest
        elif field in SCALARS and isinstance(value, str) and HEX.fullmatch(value):
            yield field, SCALARS[field], value


def classify(path, label, expected, current, previous, named):
    """Compare direct references without silently assigning ambiguous filenames."""
    label = PurePosixPath(label).as_posix()
    rooted = label.startswith(("research/", "draft/", "agent-test-tasks/", "tools/", ".github/"))
    direct = label if rooted else posixpath.normpath(posixpath.join(posixpath.dirname(path), label))
    if direct == path:
        return {"status": "self-reference-needs-source-binding", "path": direct}
    if current.get(direct) == expected:
        return {"status": "exact-branch-match", "path": direct}
    if previous.get(direct) == expected:
        return {"status": "exact-prior-match", "path": direct}
    if direct in current:
        return {"status": "changed-or-unmatched-branch-source", "path": direct, "branch_sha256": current[direct]}
    candidates = [p for p in named[PurePosixPath(label).name] if current[p] == expected]
    if candidates:
        return {"status": "matching-content-needs-path-evidence", "candidate_paths": sorted(candidates)}
    return {"status": "unresolved-fields-or-external", "path_candidate": direct}


def main():
    """Record classified exact references without interpreting experimental verdict truth."""
    head = git("rev-parse", PIN).decode().strip()
    current, receipts = archive(head)
    previous, old_receipts = archive(BASE)
    named = defaultdict(list)
    for path in current:
        named[PurePosixPath(path).name].append(path)
    counts = Counter()
    delta_counts = Counter()
    unresolved_delta = []
    for path, raw in sorted(receipts.items()):
        data = json.loads(raw)
        if not isinstance(data, dict):
            continue
        changed = raw != old_receipts.get(path)
        matched = []
        for field, label, expected in identities(data):
            result = classify(path, label, expected, current, previous, named)
            disposition = result["status"]
            counts[disposition] += 1
            if not changed:
                continue
            delta_counts[disposition] += 1
            if disposition not in ("exact-branch-match", "exact-prior-match"):
                matched.append({"field": field, "label": label, "expected_sha256": expected, **result})
        if matched:
            unresolved_delta.append({"receipt": path, "receipt_sha256": current[path], "observations": matched})
    print(json.dumps({
        "branch": head, "prior": BASE, "evidence_json_files": len(receipts),
        "changed_or_new_receipts": sum(raw != old_receipts.get(p) for p, raw in receipts.items()),
        "recognized_entries": dict(sorted(counts.items())),
        "recognized_continuation_entries": dict(sorted(delta_counts.items())),
        "continuation_triage": unresolved_delta,
    }, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
