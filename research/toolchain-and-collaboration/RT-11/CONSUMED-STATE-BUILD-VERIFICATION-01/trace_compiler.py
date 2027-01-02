"""Retain ordinary generated input before executing the pinned Rust compiler."""

import json
import os
from pathlib import Path
import shutil
import sys


if __name__ == "__main__":
    args = sys.argv[1:]
    journal = Path(os.environ["LLMLANG_SHARED_COMPILER_JOURNAL"])
    sources = [Path(arg) for arg in args if arg.endswith("/package.rs")]
    if sources:
        source, = sources
        path = journal.with_name("captured.rs")
        shutil.copyfile(source, path)
        journal.with_name("path-context.json").write_text(json.dumps({
            "cwd_is_source_parent": Path.cwd() == source.parent,
            "output_is_at_source_parent": Path(args[args.index("-o") + 1]).parent == source.parent,
        }))
    trace = os.environ["LLMLANG_TRACE_COMPILER"]
    os.execv(sys.executable, [sys.executable, "-B", trace, *args])
