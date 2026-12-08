"""Shared runtime checks for the standard-stream I/O fixture."""

import os
import subprocess


def check_stdio_fixture(executable):
    for payload in (bytes(range(256)) * 137, b""):
        result = subprocess.run([executable, "--stdio"], input=payload, capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (0, payload, b"diagnostic\n"), result

    read_end, write_end = os.pipe()
    path_only = os.open("/dev/null", os.O_PATH) if hasattr(os, "O_PATH") else None
    try:
        cases = [("stdin", write_end), ("stdout", read_end), ("stderr", read_end)]
        if path_only is not None:
            cases.append(("stdin", path_only))
        for name, descriptor in cases:
            result = subprocess.run([executable, f"--invalid-{name}"], **{name: descriptor}, timeout=10)
            assert result.returncode == 0, (name, result)
    finally:
        os.close(read_end)
        os.close(write_end)
        if path_only is not None:
            os.close(path_only)
