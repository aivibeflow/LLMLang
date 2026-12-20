"""Require a new, regular one-line hosted ExecSpec request at the exact PR head."""

import re
import subprocess
import sys

MARKER = "research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/pr-1090.request"
REQUEST = re.compile(rb"X64-EXECSPEC-HOSTED-01 REQUEST (?!000)[0-9]{3}\n")


def git(*args):
    return subprocess.check_output(["git", *args])


def requested(expected):
    if not re.fullmatch(r"[a-f0-9]{40}", expected):
        raise ValueError("Expected a full PR head commit")
    head = git("rev-parse", "--verify", "HEAD^{commit}").decode().strip()
    if head != expected:
        raise ValueError("The checkout does not match the exact PR head")
    parents = git("show", "-s", "--format=%P", head).split()
    if len(parents) != 1 or not re.fullmatch(rb"[a-f0-9]{40}", parents[0]):
        raise ValueError("The exact PR head needs one available parent")
    change = git("diff-tree", "--no-commit-id", "--name-status", "--no-renames", "-r",
                 parents[0].decode(), head, "--", MARKER).decode().strip()
    if change in {"", f"D\t{MARKER}"}:
        return False
    if change not in {f"A\t{MARKER}", f"M\t{MARKER}"}:
        raise ValueError("Unsupported request path change")
    entry = git("ls-tree", "--full-tree", head, "--", MARKER).decode().strip()
    match = re.fullmatch(rf"100644 blob ([a-f0-9]{{40}})\t{re.escape(MARKER)}", entry)
    if not match:
        raise ValueError("Expected a regular non-executable request blob")
    if not REQUEST.fullmatch(git("cat-file", "blob", match[1])):
        raise ValueError("Expected one exact request line with LF")
    return True


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Expected the complete PR head")
    try:
        print("true" if requested(sys.argv[1]) else "false")
    except (ValueError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
