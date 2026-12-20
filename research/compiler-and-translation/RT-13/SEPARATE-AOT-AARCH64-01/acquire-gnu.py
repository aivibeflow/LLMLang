"""Acquire the locked host GNU cross-toolchain without modifying the host."""
import argparse
import json
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
FROM = HERE.parent / "MODE-AARCH64-PORTABILITY-01"


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("root", type=Path)
    cli.add_argument("cache", type=Path)
    cli.add_argument("--offline", action="store_true")
    args = cli.parse_args()
    inputs = json.loads((HERE / "gnu-packages.json").read_text())
    signed = (FROM / "debian-trixie.InRelease").read_text()
    assert any(line.split()[0] == inputs["index_sha256"] for line in signed.splitlines()
               if line.endswith("main/binary-amd64/Packages.xz"))
    fetch = runpy.run_path(str(FROM / "acquire.py"))["fetch"]
    args.root.mkdir(parents=True)
    args.cache.mkdir(parents=True, exist_ok=True)
    for item in inputs["packages"].items():
        file = fetch(item, args.cache, args.offline)
        subprocess.run(["dpkg-deb", "-x", file, args.root], check=True)
