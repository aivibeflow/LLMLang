#!/usr/bin/env python3
"""Search pinned research history with numbered report and prototype controls."""

from collections import defaultdict
import json
from pathlib import PurePosixPath
import re
import subprocess

ROOTS = {
    "main": "9176a0144c43833b77511af6c1c71bdcea6d6797",
    "research/all": "da4e6554ee991a252d7d01b11f40846e32511168",
}
ORIGINAL = "113377c9f18c198589e2678695fc488c86e9ec54"
PATTERN = re.compile(r"research[-_ ]scenario[-_ ](15|16|17)(?!\d)", re.I)


def git(*args):
    return subprocess.check_output(["git", *args], text=True)


def names(paths):
    found = defaultdict(set)
    for path in paths:
        name = PurePosixPath(path).name
        if match := PATTERN.match(name):
            found[match[1]].add(path)
    return {str(number): sorted(found[str(number)]) for number in (15, 16, 17)}


def audit(revision):
    tree = git("ls-tree", "-rz", "--name-only", revision).split("\0")
    history = git("log", "--full-history", "--root", "-m", "--name-only",
                  "-z", "--format=", "--no-renames", revision).split("\0")
    messages = git("log", "--format=%H %s", "--regexp-ignore-case", "--extended-regexp",
                   "--grep=scenario[-_ ]+16([^0-9]|$)", revision).splitlines()
    return {
        "revision": revision,
        "reachable_commits": int(git("rev-list", "--count", revision)),
        "tip_report_paths": names(tree),
        "historical_report_paths": names(history),
        "matching_commit_messages": messages,
    }


def main():
    original = [path for path in git("ls-tree", "-r", "--name-only", ORIGINAL).splitlines()
                if PurePosixPath(path).name == "PROTOTYPE-16-RESULTS.md"]
    assert len(original) == 1
    report = git("show", f"{ORIGINAL}:{original[0]}")
    print(json.dumps({
        "roots": {name: audit(rev) for name, rev in ROOTS.items()},
        "prototype_16": {
            "introduction": ORIGINAL,
            "path": original[0],
            "blob": git("rev-parse", f"{ORIGINAL}:{original[0]}").strip(),
            "heading": report.splitlines()[0],
            "related_research": next(line for line in report.splitlines()
                                     if line.startswith("**Related research:**")),
        },
    }, indent=2))


if __name__ == "__main__":
    main()
