"""Require a new, regular one-line hosted ExecSpec request at the exact PR head."""

import re
import subprocess
import sys

MARKER = "research/runtime-and-systems/RT-38/X64-EXECSPEC-COLD-INPUT-01/pr-1090.request"
REQUEST = re.compile(rb"X64-EXECSPEC-HOSTED-01 REQUEST (?!000)[0-9]{3}\n")
ASPEC_MARKER = "research/runtime-and-systems/RT-38/X64-ASPEC-HOSTED-01/pr-1090.request"
ASPEC_REQUEST = re.compile(rb"X64-ASPEC-HOSTED-01 REQUEST (?!000)[0-9]{3}\n")


def git(*args):
    return subprocess.check_output(["git", *args])


def requested(expected, marker=MARKER, pattern=REQUEST):
    if not re.fullmatch(r"[a-f0-9]{40}", expected):
        raise ValueError("Expected a full PR head commit")
    head = git("rev-parse", "--verify", "HEAD^{commit}").decode().strip()
    if head != expected:
        raise ValueError("The checkout does not match the exact PR head")
    parents = git("show", "-s", "--format=%P", head).split()
    if not parents or any(not re.fullmatch(rb"[a-f0-9]{40}", parent) for parent in parents):
        raise ValueError("The PR head needs available parents")
    if len(parents) > 1:
        # A merge may inherit an already processed request from either side.
        entries = [git("ls-tree", "--full-tree", ref.decode(), "--", marker) for ref in parents]
        current = git("ls-tree", "--full-tree", head, "--", marker)
        if not current or current in entries:
            return False
        raise ValueError("Use a separate one-parent commit for a new request")
    change = git("diff-tree", "--no-commit-id", "--name-status", "--no-renames", "-r",
                 parents[0].decode(), head, "--", marker).decode().strip()
    if change in {"", f"D\t{marker}"}:
        return False
    if change not in {f"A\t{marker}", f"M\t{marker}"}:
        raise ValueError("Unsupported request path change")
    entry = git("ls-tree", "--full-tree", head, "--", marker).decode().strip()
    match = re.fullmatch(rf"100644 blob ([a-f0-9]{{40}})\t{re.escape(marker)}", entry)
    if not match:
        raise ValueError("Expected a regular non-executable request blob")
    if not pattern.fullmatch(git("cat-file", "blob", match[1])):
        raise ValueError("Expected one exact request line with LF")
    return True


if __name__ == "__main__":
    if len(sys.argv) not in (2, 3) or (len(sys.argv) == 3 and sys.argv[2] != "ASpec"):
        sys.exit("Expected the complete PR head and optional ASpec target")
    try:
        policy = (ASPEC_MARKER, ASPEC_REQUEST) if len(sys.argv) == 3 else (MARKER, REQUEST)
        print("true" if requested(sys.argv[1], *policy) else "false")
    except (ValueError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
