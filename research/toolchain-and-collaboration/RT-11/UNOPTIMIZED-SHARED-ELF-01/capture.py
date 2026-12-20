"""Archive the normal compiler input and forward its arguments verbatim."""
from pathlib import Path
import json
import os
import sys

arguments = sys.argv[1:]
source, = (Path(arg) for arg in arguments if arg.endswith(".rs") and Path(arg).is_file())
capture = Path(os.environ["LLMLANG_ELF_CAPTURE"])
index = len(list(capture.glob("*.json")))
(capture / f"{index}.rs").write_bytes(source.read_bytes())
(capture / f"{index}.json").write_text(json.dumps({
    "argv": arguments, "cwd": os.getcwd(), "source": str(source),
}, sort_keys=True))
compiler = os.environ["LLMLANG_ELF_REAL_RUSTC"]
os.execv(compiler, [compiler, *arguments])
