"""Capture the rustc inputs supplied by the ordinary Toolchain."""

import hashlib
import json
import os
from pathlib import Path
import sys


def main():
    """Record input bytes and flags, then invoke the unmodified compiler."""
    args = sys.argv[1:]
    compiler = os.environ["LLMLANG_RT13_RUSTC"]
    if "--crate-name" in args:
        source = Path(args[-1])
        body = source.read_bytes()
        assert source.is_file() and source.parent == Path.cwd()
        output = args[args.index("-o") + 1]
        normalized = [
            item.replace(output, "$OUTPUT/program").replace(str(source.parent), "$SOURCE")
            .replace(str(Path(output).parent), "$OUTPUT")
            for item in args
        ]
        row = {
            "args": normalized,
            "source_sha256": hashlib.sha256(body).hexdigest(),
            "source_bytes": len(body),
            "freestanding": b"#![no_std]" in body,
        }
        with Path(os.environ["LLMLANG_RT13_TRACE"]).open("a") as log:
            print(json.dumps(row), file=log)
    os.execv(compiler, [compiler, *args])


if __name__ == "__main__":
    main()
