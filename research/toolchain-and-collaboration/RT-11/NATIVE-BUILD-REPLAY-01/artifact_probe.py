#!/usr/bin/env python3
"""Locate byte differences between fresh and history route ELF outputs."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

import run

SECTION = re.compile(
    r"^\s*\[\s*\d+\]\s+(\S+)\s+(\S+)\s+[0-9a-fA-F]+\s+([0-9a-fA-F]+)\s+"
    r"([0-9a-fA-F]+)\s+[0-9a-fA-F]+\s*(\S*)\s+\d+\s+\d+\s+\d+$",
    re.MULTILINE,
)


def artifact(path, scratch):
    """Read named ELF section bytes and detect scratch paths embedded by tools."""
    data = Path(path).read_bytes()
    description = subprocess.check_output(["readelf", "-SW", path], text=True, timeout=10)
    rows = {}
    path_strings = []
    prefix = str(scratch).encode()
    for name, kind, offset, size, flags in SECTION.findall(description):
        start, length = int(offset, 16), int(size, 16)
        contents = data[start:start + length]
        digest = None if kind == "NOBITS" else sha256(contents).hexdigest()
        if name == ".rodata":
            for item in re.findall(rb"/(?:tmp|workspace|rustc|llmlang-generated)/[^\x00\n\r]{4,200}", contents):
                # Preserve the path form and random name pattern without the
                # disposable workspace prefix or unrelated string fragments.
                text = item.decode("ascii", errors="ignore").split(".rs", 1)[0]
                if len(text) > 3:
                    path_strings.append(text + ".rs" if b".rs" in item else text)
        rows[name] = {"type": kind, "flags": flags, "size": length, "sha256": digest,
                      "contains_scratch_path": kind != "NOBITS" and prefix in contents}
    assert ".text" in rows and "AX" in rows[".text"]["flags"], description
    return rows, sorted(set(path_strings)), sha256(data).hexdigest()


def observe_pair(binary, scratch, count, scenario):
    """Capture the last artifact from each route after the ordinary oracle runs."""
    probes = {}
    path_strings = {}
    file_digests = {}
    original = run.observe
    for route in ("fresh", "history"):
        def capture(path, count, scenario):
            probes[route], path_strings[route], file_digests[route] = artifact(path, scratch)
            return original(path, count, scenario)

        with patch.object(run, "observe", capture):
            run.trial(binary, scratch / f"{count}-{scenario}-{route}", count, scenario, route)
    left, right = probes["fresh"], probes["history"]
    differing = sorted(k for k in left.keys() | right.keys() if left.get(k) != right.get(k))
    return {"workload": count or "hello", "scenario": scenario, "sections": probes,
            "different": differing, "file_sha256": file_digests, "rodata_path_strings": path_strings,
            "different_allocated": [k for k in differing if "A" in (left.get(k) or right[k])["flags"]]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda p: Path(p).resolve())
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    parser.add_argument("--remap", action="store_true")
    args = parser.parse_args()
    rustc = Path(shutil.which(os.environ.get("RUSTC", "rustc"))).resolve()
    wrapper = Path(__file__).with_name("rustc_remap.py")
    environment = {"RUSTC": str(wrapper), "LLMLANG_RESEARCH_REAL_RUSTC": str(rustc)} if args.remap else {}
    with patch.dict(os.environ, environment), TemporaryDirectory(dir=args.scratch, prefix="llmlang-elf-") as work:
        scratch = Path(work)
        probes = [observe_pair(args.server, scratch, count, scenario)
                  for count, scenario in ((0, "warm"), (2, "cold"), (2, "warm"), (2, "body"), (2, "contract"))]
    print(json.dumps({"schema": "llmlang-native-build-elf-probe/1", "baseline": run.SOURCE,
                      "probe_sha256": run.digest(__file__), "runner_sha256": run.digest(run.__file__),
                      "server_sha256": run.digest(args.server),
                      "rustc_sha256": run.digest(rustc),
                      "remap_wrapper_sha256": run.digest(wrapper) if args.remap else None,
                      "readelf": subprocess.check_output(["readelf", "--version"], text=True).splitlines()[0],
                      "probes": probes}, indent=2))


if __name__ == "__main__":
    main()
