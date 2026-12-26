#!/usr/bin/env python3
"""Forward the ordinary rustc command and identify only its process-case ELF."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


arguments = sys.argv[1:]
status = subprocess.run([os.environ["POB006_REAL_RUSTC"], *arguments]).returncode
if status == 0 and "-o" in arguments:
    output = Path(arguments[arguments.index("-o") + 1])
    if output.name == "program":
        source, = [Path(value) for value in arguments if value.endswith("/package.rs")]
        with output.open("rb") as stream:
            header = stream.read(20)
        assert header[:6] == b"\x7fELF\x02\x01"
        receipt = {
            "sha256": sha(output), "bytes": output.stat().st_size,
            "machine": int.from_bytes(header[18:20], "little"),
            "rust_source_sha256": sha(source),
            "target": arguments[arguments.index("--target") + 1],
            "optimize": [value for value in arguments if value.startswith("opt-level=")],
            "link_libraries": [value for value in arguments if value.startswith("static=")],
        }
        with Path(os.environ["POB006_COMPILATION_LOG"]).open("a") as stream:
            stream.write(json.dumps(receipt, sort_keys=True) + "\n")
sys.exit(status)
