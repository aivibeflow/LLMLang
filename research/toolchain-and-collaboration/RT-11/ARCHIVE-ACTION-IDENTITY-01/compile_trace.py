"""Capture ordinary Rust compiler input and the exact staged static archive."""

from hashlib import sha256
import json
import os
from pathlib import Path
import sys


def identify(path):
    """Record artifact bytes by size and exact digest."""
    payload = path.read_bytes()
    return {"bytes": len(payload), "sha256": sha256(payload).hexdigest()}


arguments = sys.argv[1:]
source_index, = [index for index, value in enumerate(arguments) if value.endswith(".rs")]
source = Path(arguments[source_index])
output_index = arguments.index("-o") + 1
directory_index = arguments.index("-L") + 1
library_directory = Path(arguments[directory_index])
libraries = [value.removeprefix("static=") for value in arguments if value.startswith("static=")]
assert len(libraries) == 1
canonical = list(arguments)
canonical[source_index] = "$SOURCE/" + source.name
canonical[output_index] = "$OUTPUT/program"
canonical[directory_index] = "$STATIC_LIBRARIES"
row = {"arguments": canonical, "source": identify(source),
       "linked_static_archives": {name: identify(library_directory / f"lib{name}.a") for name in libraries}}
with Path(os.environ["ARCHIVE_ACTION_TRACE"]).open("a") as journal:
    journal.write(json.dumps(row, sort_keys=True) + "\n")
compiler = os.environ["ARCHIVE_ACTION_COMPILER"]
os.execv(compiler, [compiler, *arguments])
