#!/usr/bin/env python3
"""Apply a stable source-path spelling to the generated package module."""

import os
from pathlib import Path
import sys

args = sys.argv[1:]
if args and Path(args[-1]).name == "package.rs":
    args = [f"--remap-path-prefix={Path(args[-1]).parent}=/llmlang-generated", *args]
compiler = os.environ["LLMLANG_RESEARCH_REAL_RUSTC"]
os.execv(compiler, [compiler, *args])
