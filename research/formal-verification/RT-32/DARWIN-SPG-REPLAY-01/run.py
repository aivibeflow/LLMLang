#!/usr/bin/env python3
"""Recheck RT-32 observation binding with a named native Lean executable."""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
GRAPH = Path("research/PROTOTYPES/DEPENDENCY-GRAPH-01")
FIXTURE = GRAPH / "spg_lean"
COMMIT = "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9"


def git(*commands):
    return subprocess.check_output(["git", *map(str, commands)])


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def check_oracle(result):
    # Independent closed forms for the two concrete programs.
    for name, fallback in (("positive_literal", 2), ("minimum_literal", -(2**31))):
        rows = result[name]["observations"]
        assert len(rows) == 7 and len({row[0] for row in rows}) == 7
        for n, value, trace in rows:
            if n == 0:
                assert (value, trace) == (1, ["prepare", "test", "left", "right"])
            else:
                assert (value, trace) == (n + fallback, ["prepare", "test", "fallback"])
        assert list(result[name]["controls"].values()).count("rejected by Lean") == 3
        assert result[name]["controls"]["subtraction"] == "unsupported"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lean", type=Path, required=True)
    args = parser.parse_args()
    lean = args.lean.resolve(strict=True)
    version = subprocess.check_output([lean, "--version"], text=True).strip()
    assert "version 4.36.0" in version and COMMIT in version
    prefix = Path(subprocess.check_output([lean, "--print-prefix"], text=True).strip())
    with TemporaryDirectory(prefix="rt32-lean-replay-") as directory:
        root = Path(directory)
        archive = root / "source.tar"
        with archive.open("wb") as stream:
            subprocess.run(["git", "archive", BASELINE, str(GRAPH)], stdout=stream, check=True)
        subprocess.run(["tar", "-xf", str(archive), "-C", str(root)], check=True)
        archived = json.loads((root / FIXTURE / "results.json").read_text())
        runner = root / FIXTURE / "replay.py"
        source = runner.read_text()
        launcher = 'LEAN = ["lean", "+leanprover/lean4:v4.36.0",'
        assert source.count(launcher) == 1
        runner.write_text(source.replace(launcher, f"LEAN = [{str(lean)!r},"))
        replay_path = root / "replay.json"
        subprocess.run([sys.executable, "-B", runner, "--output", replay_path],
                       cwd=root, check=True, timeout=180)
        result = json.loads(replay_path.read_text())
        check_oracle(result)
        differences = {
            field: {"archived": archived.get(field), "replayed": result.get(field)}
            for field in sorted(archived.keys() | result.keys())
            if archived.get(field) != result.get(field)
        }
    print(json.dumps({
        "baseline": BASELINE,
        "probe_blob": git("rev-parse", f"{BASELINE}:{FIXTURE / 'replay.py'}").decode().strip(),
        "reference_receipt_blob": git("rev-parse", f"{BASELINE}:{FIXTURE / 'results.json'}").decode().strip(),
        "tool_sha256": {"lean": digest(lean), "Init.olean": digest(prefix / "lib/lean/Init.olean")},
        "environment": {"platform": platform.platform(), "python": platform.python_version()},
        "differences": differences,
        "replay": result,
    }, indent=2))


if __name__ == "__main__":
    main()
