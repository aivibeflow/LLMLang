"""Bind a clean study directory to an explicitly selected protocol commit."""
import hashlib
import os
import platform
from pathlib import Path
import subprocess


def provenance():
    def git(*args):
        return subprocess.check_output(["git", *args]).decode().strip()

    revision = os.environ["OS05_PROTOCOL"]
    if git("rev-parse", "HEAD") != revision:
        raise SystemExit("Check out the published protocol SHA first")
    names = ["protocol.md", "pin.py", "run.py", "check.py", "mutate.py"]
    if git("status", "--porcelain", "--", *names):
        raise SystemExit("Study inputs differ from the protocol")
    git("ls-files", "--error-unmatch", "--", *names)
    return {"revision": revision, "python": platform.python_version(),
            "sha256": {n: hashlib.sha256(Path(n).read_bytes()).hexdigest() for n in names}}
