"""Bind both commands to the registered inputs and checked-out implementation."""

import hashlib
import json
import platform
import subprocess
from pathlib import Path

REGISTRATION = "b4f03d8d52800de5300c700cc951f979044e1d05"
FROZEN = {
    "cases.json": "1e9b99a749e61cc1911d9ecb136f07573b9a176e6d2a7a6b6e88fd5e24186132",
    "protocol.md": "4c56f3a0e89c55afa2cbcac105dd5644f5f7ade377a607b2da20e9bed70402ad",
}


def git(*args):
    return subprocess.check_output(["git", *args])


def inputs(path):
    if Path(path).resolve() != Path(__file__).resolve().with_name("cases.json"):
        raise ValueError("Run from the study directory with cases.json")
    revision = git("rev-parse", "HEAD").decode().strip()
    git("merge-base", "--is-ancestor", REGISTRATION, revision)
    hashes = {}
    for name in [*FROZEN, "replay.py", "check.py", "provenance.py"]:
        data = Path(name).read_bytes()
        if data != git("show", f"{revision}:./{name}"):
            raise ValueError(f"Uncommitted file {name}")
        hashes[name] = hashlib.sha256(data).hexdigest()
        if name in FROZEN and hashes[name] != FROZEN[name]:
            raise ValueError(f"Registration mismatch for {name}")
    return json.loads(Path(path).read_bytes()), {
        "registration": REGISTRATION,
        "implementation": revision,
        "sha256": hashes,
        "python": platform.python_version(),
        "command": "python3 -B replay.py cases.json",
    }
