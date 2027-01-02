#!/usr/bin/env python3
"""Collect the actual rustc input and emitted LLVM module during the Toolchain build."""

from os import environ, execv
from pathlib import Path
from shutil import copyfile
import sys

rustc = environ["LLMLANG_T49_RUSTC"]
arguments = sys.argv[1:]
sources = [Path(name) for name in arguments if name.endswith("/package.rs")]
if not sources:
    execv(rustc, [rustc, *arguments])
source, = sources
destination = Path(environ["LLMLANG_T49_CAPTURE"])
copyfile(source, destination / "package.rs")
execv(rustc, [rustc, *arguments, f"--emit=link,llvm-ir={destination / 'original.ll'}",
              f"--remap-path-prefix={source.parent}=/t49-capture"])
