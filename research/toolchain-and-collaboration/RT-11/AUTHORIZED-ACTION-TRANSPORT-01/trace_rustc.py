"""Retain the observed generated input, then use the maintained pass-through trace."""

from pathlib import Path
import os
import runpy
import sys

if __name__ == "__main__":
    source = next((Path(value) for value in sys.argv[1:] if value.endswith("/package.rs")), None)
    if source is not None:
        log = Path(os.environ["LLMLANG_SHARED_COMPILER_JOURNAL"])
        log.with_name("observed-package.rs").write_bytes(source.read_bytes())
    upstream = Path(__file__).resolve().parents[1] / "CONSUMED-CONTRACT-SHARED-LIBRARY-01/trace_rustc.py"
    runpy.run_path(str(upstream), run_name="__main__")
