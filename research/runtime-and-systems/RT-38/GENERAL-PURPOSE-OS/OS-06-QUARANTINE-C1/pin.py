"""Bind a clean study directory to an explicitly selected protocol commit."""
import hashlib
import os
import platform
from pathlib import Path
import subprocess


def provenance():
    def git(*args):
        return subprocess.check_output(["git", *args]).decode().strip()

    revision = os.environ["OS06_QUARANTINE_PROTOCOL"]
    if git("rev-parse", "HEAD") != revision:
        raise SystemExit("Check out the published protocol SHA first")
    names = ["protocol.md", "pin.py", "fixture.json", "host.py", "strict.py", "../OS-06-APPEND-C1/worker.py", "check.py"]
    if git("status", "--porcelain", "--", *names):
        raise SystemExit("Study inputs differ from the protocol")
    git("ls-files", "--error-unmatch", "--", *names)
    baseline = hashlib.sha256(Path(names[-2]).read_bytes()).hexdigest()
    if baseline != "5db841ba68efadcae0692d9b84f94bbcdc64e5874b2fc5c6dcbfad243d682ded":
        raise SystemExit("Original worker changed")
    return {"revision": revision, "uid": os.geteuid(), "kernel": platform.release(), "python": platform.python_version(),
            "sha256": {n: hashlib.sha256(Path(n).read_bytes()).hexdigest() for n in names}}
