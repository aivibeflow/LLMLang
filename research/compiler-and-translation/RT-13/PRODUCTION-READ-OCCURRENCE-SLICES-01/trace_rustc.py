"""Pass the actual compiler invocation through with optional simultaneous IR output."""
import json
import os
from pathlib import Path
import sys

args = sys.argv[1:]
if args and args[-1].endswith("/package.rs"):
    source = Path(args[-1])
    output = Path(args[args.index("-o") + 1])
    Path(os.environ["RT13_GENERATED"]).write_bytes(source.read_bytes())
    assert not any(word.startswith("--emit") for word in args)
    folder = source.parent
    record = {"args": [word.replace(str(folder), "$SOURCE").replace(str(output.parent), "$OUTPUT")
                       for word in args], "add_ir": "RT13_LLVM" in os.environ}
    Path(os.environ["RT13_COMMAND"]).write_text(json.dumps(record, sort_keys=True))
    if record["add_ir"]:
        args.insert(-1, "--emit=link,llvm-ir=" + os.environ["RT13_LLVM"])
rustc = os.environ["RT13_RUSTC"]
os.execv(rustc, [rustc, *args])
