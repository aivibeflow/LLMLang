"""Bind a single published directory and the qualified system interpreter."""

import hashlib
import json
import os
import platform
import resource
import time
import socket
import subprocess
import sys
from pathlib import Path


def inputs():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if revision != sys.argv[1]:
        raise ValueError("wrong registration")
    hashes = {}
    for name in ("cases.json", "protocol.md", "pin.py", "host.py", "check.py"):
        data = Path(name).read_bytes()
        if subprocess.check_output(["git", "show", f"{revision}:./{name}"]) != data:
            raise ValueError(name)
        hashes[name] = hashlib.sha256(data).hexdigest()
    cases = json.loads(Path("cases.json").read_bytes())
    if sys.executable != "/usr/bin/python3" or platform.python_version() != "3.13.5":
        raise ValueError("use the registered system Python")
    if hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest() != cases["python"]:
        raise ValueError("interpreter digest")
    if platform.release() != cases["kernel"] or platform.machine() != cases["arch"]:
        raise ValueError("host profile")
    if resource.getrlimit(resource.RLIMIT_NOFILE)[0] < 64 or not Path("/proc/self/fd").is_dir():
        raise ValueError("descriptor environment")
    if os.geteuid() != 1000 or platform.system() != "Linux":
        raise ValueError("fixture owner")
    for function in (socket.socketpair, os.fork, socket.send_fds, socket.recv_fds,
                     os.pread, time.monotonic_ns):
        if not callable(function):
            raise ValueError("host API")
    return cases, dict(revision=revision, hashes=hashes, python=platform.python_version(),
                       executable=cases["python"], kernel=cases["kernel"], arch=cases["arch"])
