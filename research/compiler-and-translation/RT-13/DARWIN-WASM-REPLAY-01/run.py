#!/usr/bin/env python3
"""Replay the exact RT-13 memory32 fixture with LLVM 19.1.7 on Darwin."""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
FIXTURE = Path("research/compiler-and-translation/PROTOTYPES/LLVM-PRESERVATION-01")
REPORT = "research/compiler-and-translation/RT-13/RT-13-LLVM-WASM-BYTE-VIEW-LOWERING.md"


def run(*args):
    return subprocess.check_output(args, text=True)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--opt", required=True, type=Path)
    parser.add_argument("--llc", required=True, type=Path)
    parser.add_argument("--wasm-ld", required=True, type=Path)
    parser.add_argument("--node", required=True, type=Path)
    args = parser.parse_args()
    tools = {key: path.absolute() for key, path in vars(args).items()}
    # lld dispatches to its WebAssembly driver using the invoked basename.
    assert all(path.is_file() for path in tools.values())
    banners = {key: run(path, "--version").splitlines()[0] for key, path in tools.items()}
    assert all("19.1.7" in banners[name] for name in ("opt", "llc", "wasm_ld"))
    with TemporaryDirectory(prefix="rt13-darwin-wasm-") as directory:
        root = Path(directory)
        archive = root / "source.tar"
        with archive.open("wb") as stream:
            subprocess.run(["git", "archive", BASELINE, str(FIXTURE), REPORT],
                           check=True, stdout=stream)
        subprocess.run(["tar", "-xf", str(archive), "-C", str(root)], check=True)
        command = [sys.executable, "-B", root / FIXTURE / "llvm_wasm_view_probe.py"]
        for name, path in tools.items():
            command.extend(("--" + name.replace("_", "-"), path))
        result = subprocess.run(command, text=True, capture_output=True, timeout=120)
        if result.returncode:
            raise RuntimeError(result.stderr or result.stdout)
        report = (root / REPORT).read_text()
    names = ("input", "O0", "O3")
    archived_hashes = dict(zip(names, re.findall(r"(?m)^\| [^|]+ \| `([a-f0-9]{64})` \|$", report)))
    replayed_hashes = dict(zip(names, re.findall(r"SHA-256 ([a-f0-9]{64})", result.stdout)))
    assert archived_hashes.keys() == replayed_hashes.keys() == set(names)
    counts = [int(n) for n in re.findall(r"(?m)^(\d+) comparisons passed$", result.stdout)]
    assert counts == [2 * 5**2 * 18**2] * 2
    print(json.dumps({
        "baseline": BASELINE,
        "environment": {"python": platform.python_version(), "platform": platform.platform(),
                        "tools": {key: {"version": banners[key], "sha256": digest(path)}
                                  for key, path in tools.items()}},
        "report_blob": run("git", "rev-parse", f"{BASELINE}:{REPORT}").strip(),
        "archived_hashes": archived_hashes,
        "replayed_hashes": replayed_hashes,
        "comparisons": dict(zip(("O0", "O3"), counts)),
        "stdout": result.stdout,
        "stderr": result.stderr,
    }, indent=2))


if __name__ == "__main__":
    main()
