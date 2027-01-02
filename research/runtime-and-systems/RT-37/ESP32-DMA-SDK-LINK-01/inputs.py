"""Identify exact ESP-IDF source, compiler and private Python build inputs."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from urllib.parse import urlsplit

BASELINE = "cb892961ffb18600f0ce3cfc7f08d733d96b3e1b"
SDK_COMMIT = "2c211b236707889e8400c4dc5644dd5c4ee071e0"
CASE = "research/runtime-and-systems/RT-37/MCU-DMA-REPLAY-01"


def digest(path):
    """Hash exact file content using bounded memory."""
    state = sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            state.update(block)
    return state.hexdigest()


def git(checkout, *args):
    """Resolve pinned Git identities from the relevant checkout."""
    return subprocess.check_output(["git", "-C", checkout, *args], text=True).strip()


def main():
    """Preserve public package identities without local paths or account metadata."""
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("repo", "sdk", "compiler", "compiler_archive", "cmake", "ninja", "workspace"):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    assert git(args.sdk, "rev-parse", "HEAD") == SDK_COMMIT
    assert git(args.sdk, "describe", "--tags", "--exact-match") == "v5.5.3"
    parent_tag = git(args.sdk, "rev-parse", "refs/tags/v5.5.3")
    submodules = {}
    for line in git(args.sdk, "submodule", "status", "--recursive").splitlines():
        fields = line.split()
        assert len(fields[0]) == 40 and not line.lstrip().startswith(("+", "-", "U"))
        submodules[fields[1]] = fields[0]
    assert len(submodules) == 27
    assert git(args.sdk, "status", "--porcelain", "--untracked-files=no") == ""

    source = git(args.repo, "ls-tree", "-r", BASELINE, "--", CASE + "/esp",
                 CASE + "/dma_case.c", CASE + "/dma_case.h")
    tracked = {}
    for line in source.splitlines():
        header, path = line.split("\t")
        _, kind, blob = header.split()
        assert kind == "blob"
        tracked[path] = blob
    assert len(tracked) == 6
    python_receipt = json.loads((args.workspace / "python-install-report.json").read_text())
    packages = {}
    for package in python_receipt["install"]:
        asset = package["download_info"]
        info = package["metadata"]
        packages[info["name"]] = {"version": info["version"],
                                  "filename": Path(urlsplit(asset["url"]).path).name,
                                  "hashes": asset["archive_info"].get("hashes", {})}
    assert all(row["hashes"].get("sha256") for row in packages.values())
    environment = (args.workspace / "requirements-frozen.txt").read_text().splitlines()
    assert all("==" in line for line in environment)
    failure = (args.workspace / "python-setup.log").read_text()
    assert failure.count("Tunnel connection failed: 403 Forbidden") == 3

    archive_hash = digest(args.compiler_archive)
    assert archive_hash == "b0065b3b28d2b5d3bf4868f2fda6bc95d6081025583d1c17b286884bead0305d"
    tool_paths = {name: getattr(args, name).resolve() for name in ("compiler", "cmake", "ninja")}
    tools = {key: {"sha256": digest(path), "version": subprocess.check_output([path, "--version"], text=True).splitlines()[0]}
             for key, path in tool_paths.items()}
    print(json.dumps({"baseline": BASELINE, "sdk_commit": SDK_COMMIT, "sdk_tag_object": parent_tag,
                      "submodules": submodules, "fixture_blobs": tracked, "compiler_archive_sha256": archive_hash,
                      "build_tools": tools,
                      "requirements_core_sha256": digest(args.sdk / "tools/requirements/requirements.core.txt"),
                      "vendor_constraints_download": {"failures": 3, "proxy_status": 403},
                      "fallback_python_frozen": environment, "fallback_python_downloads": packages},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
