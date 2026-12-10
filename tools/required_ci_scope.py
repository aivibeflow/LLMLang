"""Recognize documentation-only changes in the exact PR merge candidate."""

from __future__ import annotations

import re
import subprocess
import sys
from pathlib import Path

OID = re.compile(r"[0-9a-f]{40}(?:[0-9a-f]{24})?")
REGULAR_TEXT_EDIT = re.compile(
    rb":100644 100644 [0-9a-f]{40,64} [0-9a-f]{40,64} M"
)


REGULAR_TEXT_ADDITION = re.compile(
    rb":000000 100644 0{40,64} [0-9a-f]{40,64} A"
)


def git(repo: Path, *args: str) -> bytes:
    return subprocess.check_output(["git", *args], cwd=repo, stderr=subprocess.PIPE)


def classify(repo: Path, event: str, base: str, head: str) -> str:
    """Return 'docs' only for additions or edits to regular *.md files."""
    if event != "pull_request" or not all(OID.fullmatch(oid) for oid in (base, head)):
        return "full"

    try:
        # Read the actual commit header, not ancestry rewritten at a shallow
        # boundary. The merge tree is the exact content the jobs would test.
        merge = git(repo, "cat-file", "commit", "HEAD").split(b"\n\n", 1)[0]
        parents = [line[7:] for line in merge.splitlines() if line.startswith(b"parent ")]
        if parents != [base.encode("ascii"), head.encode("ascii")]:
            return "full"

        raw = git(repo, "diff-tree", "-r", "--raw", "-z", "--no-abbrev", "--no-renames",
                  "--no-ext-diff", "--no-textconv", base, "HEAD", "--")
    except subprocess.CalledProcessError:
        return "full"

    records = raw.split(b"\0")
    if len(records) < 3 or records[-1] or len(records) % 2 != 1:
        return "full"
    for metadata, path in zip(records[:-1:2], records[1:-1:2]):
        if not path.endswith(b".md"):
            return "full"
        if not (REGULAR_TEXT_EDIT.fullmatch(metadata) or REGULAR_TEXT_ADDITION.fullmatch(metadata)):
            return "full"
    return "docs"


if __name__ == "__main__":
    print(classify(Path.cwd(), *sys.argv[1:]))
