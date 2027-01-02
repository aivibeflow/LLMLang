"""Observe complete native compiler arguments, then exec the pinned compiler."""

from hashlib import sha256
import json
import os
from pathlib import Path
import sys


if __name__ == "__main__":
    args = sys.argv[1:]
    normalized = list(args)
    row = {"arguments": normalized}
    sources = [index for index, arg in enumerate(args)
               if arg.endswith(".rs") and Path(arg).is_file()]
    if sources:
        source_index, = sources
        out = args.index("-o") + 1
        source = Path(args[source_index])
        contents = source.read_bytes()
        row |= {"source": source.name, "source_bytes": len(contents),
                "source_sha256": sha256(contents).hexdigest()}
        normalized[source_index] = f"$SOURCE/{source.name}"
        normalized[out] = "$OUTPUT/program"
    log = Path(os.environ["LLMLANG_SHARED_COMPILER_JOURNAL"])
    with log.open("a", encoding="utf-8") as handle:
        handle.write(json.dumps(row, sort_keys=True) + "\n")
    compiler = os.environ["LLMLANG_SHARED_REAL_RUSTC"]
    os.execv(compiler, [compiler, *args])
