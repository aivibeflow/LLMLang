"""Record the generated Rust input and flags before passing through to rustc."""

import json
import os
from hashlib import sha256
from pathlib import Path
import sys


def main():
    """Trace just the normal native archive compilation in the current catalog."""
    args = sys.argv[1:]
    compiler = os.environ["LLMLANG_STAGE3_REAL_RUSTC"]
    if "--crate-type" in args and args[args.index("--crate-type") + 1] == "rlib":
        source_index, = [i for i, item in enumerate(args) if item.endswith("/package.rs")]
        output_index = args.index("-o") + 1
        path = Path(args[source_index])
        source = path.read_bytes()
        assert path.parent == Path.cwd()
        normalized = args.copy()
        normalized[source_index], normalized[output_index] = "$SOURCE/package.rs", "$OUTPUT/program"
        with Path(os.environ["LLMLANG_STAGE3_RUSTC_TRACE"]).open("a") as log:
            log.write(json.dumps({"args": normalized, "generated_rust_sha256": sha256(source).hexdigest(),
                                  "generated_rust_bytes": len(source), "source_path": str(path)}) + "\n")
    os.execv(compiler, [compiler, *args])


if __name__ == "__main__":
    main()
