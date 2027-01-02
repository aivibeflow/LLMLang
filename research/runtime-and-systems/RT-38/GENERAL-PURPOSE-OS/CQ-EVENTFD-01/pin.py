"""Check the clean registration files at the caller's exact published revision."""

import hashlib
import json
import subprocess
import sys
from pathlib import Path


def pinned():
    revision = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if revision != sys.argv[1]:
        raise ValueError("Check out the published CQ-EVENTFD-01 registration SHA")
    hashes = {}
    for name in ("protocol.md", "cases.json", "pin.py", "host.py", "check.py"):
        data = Path(name).read_bytes()
        if subprocess.check_output(["git", "show", f"{revision}:./{name}"]) != data:
            raise ValueError(f"Changed input {name}")
        hashes[name] = hashlib.sha256(data).hexdigest()
    return json.loads(Path("cases.json").read_bytes()), {
        "revision": revision, "sha256": hashes, "python": sys.version,
    }
