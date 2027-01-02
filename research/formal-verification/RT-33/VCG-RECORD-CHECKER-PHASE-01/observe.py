#!/usr/bin/env python3
"""Forward the maintained certificate command, preserving standard streams."""

import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryFile
import time

name = Path(sys.argv[0]).name
actual = os.environ["ACTUAL_" + name.upper()]
inputs = {file: Path(file).read_text() for file in ("query.smt2", "proof.alethe") if Path(file).is_file()}
with TemporaryFile() as output, TemporaryFile() as errors:
    start = time.monotonic_ns()
    pid = os.fork()
    if pid == 0:
        os.dup2(output.fileno(), 1)
        os.dup2(errors.fileno(), 2)
        os.execv(actual, [actual, *sys.argv[1:]])
    _, status, usage = os.wait4(pid, 0)
    elapsed = time.monotonic_ns() - start
    output.seek(0)
    errors.seek(0)
    stdout, stderr = output.read(), errors.read()
exit_status = os.waitstatus_to_exitcode(status)
row = {"tool": name, "args": sys.argv[1:], "elapsed_ns": elapsed, "peak_rss_kib": usage.ru_maxrss,
       "exit": exit_status, "inputs": inputs, "stdout": stdout.decode(), "stderr": stderr.decode()}
with Path(os.environ["CHILD_LOG"]).open("a") as stream:
    stream.write(json.dumps(row, sort_keys=True) + "\n")
sys.stdout.buffer.write(stdout)
sys.stderr.buffer.write(stderr)
sys.exit(exit_status if exit_status >= 0 else 1)
