"""Bind a clean study directory to an explicitly selected protocol commit."""
import hashlib
import sys
import os
import platform
from pathlib import Path
import subprocess


def provenance():
    def git(*args):
        return subprocess.check_output(["git", *args]).decode().strip()

    binary = hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest()
    if (sys.executable != "/usr/bin/python3" or platform.python_version() != "3.13.5"
            or platform.system() != "Linux" or platform.machine() != "x86_64" or not hasattr(os, "memfd_create")
            or binary != "889c603f0d17cb54060951bcf4c4f9b8c9ebd9e52b392c70209bbb9755d797d9"):
        raise SystemExit("Unqualified runtime")
    revision = os.environ["OS09_READ_PROTOCOL"]
    if git("rev-parse", "HEAD") != revision:
        raise SystemExit("Check out the published protocol SHA first")
    names = ["protocol.md", "pin.py", "fixture.json", "host.py", "server.py", "client.py", "build.py", "reader.hex", "check.py"]
    if git("status", "--porcelain", "--", *names):
        raise SystemExit("Study inputs differ from the protocol")
    git("ls-files", "--error-unmatch", "--", *names)
    return {"binary": binary, "revision": revision, "uid": os.geteuid(), "kernel": platform.release(), "python": platform.python_version(),
            "sha256": {n: hashlib.sha256(Path(n).read_bytes()).hexdigest() for n in names}}
