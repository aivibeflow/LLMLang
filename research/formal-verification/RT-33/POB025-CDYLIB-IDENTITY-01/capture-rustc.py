#!/usr/bin/env python3
"""Capture only the ordinary shared-library compiler request in the fixture."""

import json
import os
from pathlib import Path
import sys


def main():
    """Read the exact generated input before forwarding the unchanged arguments."""
    args = sys.argv[1:]
    if "--crate-type" in args and args[args.index("--crate-type") + 1] == "cdylib":
        source, = [Path(arg) for arg in args if arg.endswith("/package.rs")]
        record = Path(os.environ["POB025_COMPILER_RECORD"])
        record.mkdir()
        (record / "generated.rs").write_bytes(source.read_bytes())
        (record / "invocation.json").write_text(json.dumps({"args": args, "cwd": str(Path.cwd()),
                                                            "source": str(source), "compiler_environment_names": sorted(
                                                                name for name in os.environ
                                                                if name in {"PATH", "LD_LIBRARY_PATH", "RUSTFLAGS", "RUSTC", "TMPDIR"})}))
    compiler = os.environ["POB025_REAL_RUSTC"]
    os.execv(compiler, [compiler, *args])


if __name__ == "__main__":
    main()
