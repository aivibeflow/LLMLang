#!/usr/bin/env python3
"""Observe the selected temporary process ELF without storing a second executable."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


args = sys.argv[1:]
status = subprocess.run([os.environ["RT03_REAL_RUSTC"], *args]).returncode
if status == 0 and "-o" in args:
    artifact = Path(args[args.index("-o") + 1])
    if artifact.name == "program":
        source, = [Path(value) for value in args if value.endswith("/package.rs")]
        receipt = {"sha256": sha(artifact), "bytes": artifact.stat().st_size,
                   "rust_source_sha256": sha(source), "optimize": [
                       flag for flag in args if flag.startswith("opt-level=")]}
        if os.environ.get("RT03_DIV_CLEANUP") == "1":
            try:
                case = subprocess.run([artifact, *(["x"] * 8)], env={}, stdin=subprocess.DEVNULL,
                                      capture_output=True, timeout=1, start_new_session=True)
            except subprocess.TimeoutExpired as timeout:
                receipt["prefix"] = {"status": "TIMEOUT", "stdout": (timeout.stdout or b"").hex(),
                                     "stderr": (timeout.stderr or b"").hex(), "seconds": 1}
            else:
                receipt["prefix"] = {"status": "EXITED", "exit": case.returncode,
                                     "stdout": case.stdout.hex(), "stderr": case.stderr.hex(), "seconds": 1}
        with Path(os.environ["RT03_COMPILE_RECEIPT"]).open("a") as stream:
            stream.write(json.dumps(receipt, sort_keys=True) + "\n")
sys.exit(status)
