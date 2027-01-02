"""Record ordinary ELF packaging commands and delegate to the selected real tool."""

import json
import os
from pathlib import Path
import shutil
import sys


if __name__ == "__main__":
    args = sys.argv[1:]
    tool = os.environ["LLMLANG_DEBUG_REAL_OBJCOPY"]
    if "--only-keep-debug" in args:
        assert args[0] == "--only-keep-debug" and len(args) == 3
        phase = "extract"
        normalized = [args[0], "$ELF", "$EXTRACTED"]
        shutil.copy2(args[1], os.environ["LLMLANG_DEBUG_UNSTRIPPED"])
    else:
        assert args[0] == "--strip-all" and args[1].startswith("--add-gnu-debuglink=") and len(args) == 3
        phase = "link"
        normalized = [args[0], "--add-gnu-debuglink=$SIDECAR", "$ELF"]
    with Path(os.environ["LLMLANG_DEBUG_OBJCOPY_LOG"]).open("a", encoding="utf-8") as handle:
        handle.write(json.dumps({"phase": phase, "tool_basename": Path(tool).name, "arguments": normalized}) + "\n")
    os.execv(tool, [tool, *args])
