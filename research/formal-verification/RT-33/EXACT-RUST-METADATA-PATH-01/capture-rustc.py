"""Capture the inspected rlib compile request, then pass arguments to unchanged rustc."""

import json
import os
from pathlib import Path
import shutil
import sys


def main():
    """Observe only the expected standalone Rust archive build in the fixture's scratch directory."""
    args = sys.argv[1:]
    compiler = os.environ["LLMLANG_REAL_RUSTC"]
    if "--crate-type" in args and args[args.index("--crate-type") + 1] == "rlib":
        source, = [Path(arg) for arg in args if arg.endswith("/package.rs")]
        destination = Path(os.environ["LLMLANG_RUSTC_CAPTURE"])
        assert not destination.exists()
        destination.mkdir()
        shutil.copyfile(source, destination / "generated.rs")
        (destination / "command.json").write_text(json.dumps({"args": args, "cwd": str(Path.cwd())}))
    os.execv(compiler, [compiler, *args])


if __name__ == "__main__":
    main()
