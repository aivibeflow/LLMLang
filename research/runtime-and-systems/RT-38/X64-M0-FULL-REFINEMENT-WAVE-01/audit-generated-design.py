#!/usr/bin/env python3
"""Bind this run's generated PC99 theories to the archived source projection."""
import argparse
import hashlib
import json
import re
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("l4v", type=Path)
parser.add_argument("archived_projection", type=Path)
args = parser.parse_args()
projection = json.loads(args.archived_projection.read_text())["generated_theories"]
x64 = projection["specific"]["X64"]
actual = {}
for folder, templates in (
    ("spec/design", projection["common"]),
    ("spec/design/X64", x64["arch"]),
    ("spec/machine/X64", x64["machine"]),
):
    for name, expected in templates.items():
        relative = f"{folder}/{name}"
        data = (args.l4v / relative).read_bytes()
        observed = {"bytes": len(data), "sha256": hashlib.sha256(data).hexdigest()}
        if observed != expected:
            raise SystemExit(f"generated design mismatch: {relative}")
        actual[relative] = observed
assert len(actual) == 72

theory_path = "spec/machine/X64/Kernel_Config.thy"
theory = (args.l4v / theory_path).read_text()
values = dict(re.findall(r'"(\w+) \\<equiv> (\w+)"', theory))
expected_values = {"config_ARCH_X86_64": "True", "numDomains": "16",
                   "config_VTX": "False", "CONFIG_FASTPATH": "True"}
assert all(values.get(name) == value for name, value in expected_values.items())
cache_path = "spec/cspec/c/config-build/X64/CMakeCache.txt"
cache = (args.l4v / cache_path).read_text()
settings = dict(re.findall(r"^(Kernel\w+):\w+=(.*)$", cache, re.M))
expected_settings = {"KernelPlatform": "pc99", "KernelNumDomains": "16",
                     "KernelSel4Arch": "x86_64", "KernelVTX": "OFF", "KernelFastpath": "ON",
                     "KernelIsMCS": "OFF", "KernelVerificationBuild": "ON", "KernelFPU": "XSAVE"}
assert all(settings.get(name) == value for name, value in expected_settings.items())
print(json.dumps({"design": actual, "theory": {theory_path: expected_values},
                  "cmake": {cache_path: expected_settings}}, indent=2, sort_keys=True))
