"""Bind the revised decoder and reader independently from archived protocol inputs."""
from hashlib import sha256
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent


def load():
    manifest = json.loads((HERE / "current-inputs.json").read_bytes())
    for name, expected in manifest["sha256"].items():
        if sha256((HERE.parent / name).read_bytes()).hexdigest() != expected:
            raise ValueError(f"current staged input changed: {name}")
    return (runpy.run_path(str(HERE.parent / "XGRAMMAR-STAGED-MASK-01" / "oracle.py")),
            runpy.run_path(str(HERE / "reachability.py")), manifest)
