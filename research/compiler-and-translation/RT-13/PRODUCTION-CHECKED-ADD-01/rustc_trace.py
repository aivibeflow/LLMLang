"""Record exact generated package bytes and compiler arguments before compiling."""

from hashlib import sha256
import json
import os
from pathlib import Path
import sys


def main():
    """Forward the genuine compiler call after collecting the package input."""
    args = sys.argv[1:]
    if args and args[-1].endswith("/package.rs"):
        source = Path(args[-1])
        output = Path(args[args.index("-o") + 1])
        text = source.read_bytes()
        Path(os.environ["LLMLANG_ADD_CAPTURE"]).write_bytes(text)
        normalized = [word.replace(str(source.parent), "$SOURCE").replace(str(output.parent), "$OUTPUT")
                      for word in args]
        receipt = {"sha256": sha256(text).hexdigest(), "bytes": len(text), "args": normalized}
        with Path(os.environ["LLMLANG_ADD_TRACE"]).open("a") as trace:
            print(json.dumps(receipt), file=trace)
    rustc = os.environ["LLMLANG_ADD_RUSTC"]
    os.execv(rustc, [rustc, *args])


if __name__ == "__main__":
    main()
