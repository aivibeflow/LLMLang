"""Verify the registered sources and fixed build environment."""

import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys


def digest(data):
    return hashlib.sha256(data).hexdigest()


def identify(revision):
    if subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != revision:
        raise ValueError("wrong revision")
    hashes = {}
    for name in ("protocol.md", "fixture.json", "client.s", "pin.py", "run.py",
                 "service.py", "audit.py"):
        data = Path(name).read_bytes()
        if subprocess.check_output(["git", "show", f"{revision}:./{name}"]) != data:
            raise ValueError(name)
        hashes[name] = digest(data)
    cfg = json.loads(Path("fixture.json").read_bytes())
    if (os.geteuid(), sys.executable, platform.python_version(), platform.system(),
            platform.machine(), platform.release()) != (
            1000, "/usr/bin/python3", "3.13.5", "Linux", cfg["arch"], cfg["kernel"]):
        raise ValueError("host profile")
    for path, value in cfg["tools"].items():
        if digest(Path(path).read_bytes()) != value:
            raise ValueError(path)
    return cfg, dict(revision=revision, hashes=hashes, tools=cfg["tools"],
                     arch=cfg["arch"], kernel=cfg["kernel"], uid=os.geteuid())
