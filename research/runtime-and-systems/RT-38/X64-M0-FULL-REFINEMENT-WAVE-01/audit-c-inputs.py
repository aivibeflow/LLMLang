#!/usr/bin/env python3
"""Bind the strict X64 C input to the source trees and published projection."""
import argparse
import hashlib
import json
import re
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("l4v", type=Path)
parser.add_argument("sel4", type=Path)
args = parser.parse_args()
build = args.l4v.resolve() / "spec/cspec/c/build/X64"
selected = (build / "kernel_all.c_pp").read_bytes()
assert selected == (build / "kernel_all_pp.c").read_bytes()
prefixes = [(str(args.sel4.resolve()).encode() + b"/", b"<SOURCE>/"),
            (str(build).encode() + b"/", b"<BUILD>/")]
normalized = []
for line in selected.splitlines(keepends=True):
    for prefix, marker in prefixes:
        if prefix in line:
            if not re.match(rb'^# [0-9]+ "', line):
                raise ValueError("source or build prefix outside a preprocessor line marker")
            line = line.replace(prefix, marker)
    normalized.append(line)
normalized = b"".join(normalized)
config = json.loads((build / "gen_config/kernel/gen_config.json").read_text())
assert config["NUM_DOMAINS"] == "16"
assert config["ARCH_X86_64"] and config["PLAT_PC99"] and config["FASTPATH"] and not config["VTX"]
umm = (build / "umm_types.txt").read_bytes()
assert umm
expected = "8eb449515db88dd56fa7cb8b8023c988df227267535777a7173c57040e4562ac"
actual = hashlib.sha256(normalized).hexdigest()
print(json.dumps({"C_input_raw_sha256": hashlib.sha256(selected).hexdigest(),
                  "C_input_raw_bytes": len(selected),
                  "C_input_normalized_sha256": actual,
                  "C_input_normalized_bytes": len(normalized),
                  "prior_normalized_sha256": expected,
                  "matches_prior_normalization": actual == expected,
                  "UMM_sha256": hashlib.sha256(umm).hexdigest(), "UMM_bytes": len(umm),
                  "config": {key: config[key] for key in ["ARCH_X86_64", "PLAT_PC99", "NUM_DOMAINS",
                                                         "FASTPATH", "VTX"]}}, indent=2, sort_keys=True))
