"""Recompute development-only throughput, prefix and mutation checks without a VM."""

from pathlib import Path
import gzip

from audit import audit, require
from controls import controls

ROOT = Path(__file__).resolve().parent / "development"
durations = []
for label in ("1", "2", "3", "4", "cut", "5", "e2e"):
    d = ROOT / label
    identity = (d / "identity.json").read_bytes()
    stream = gzip.decompress((d / "pairs.bin.gz").read_bytes())
    result = audit(identity, stream, "development", 32)
    print(label, result["verified"], result["status"], result["pair_ns"])
    if label in ("1", "cut"):
        prefix, status = (7, "generation") if label == "1" else (8, "truncated")
        require(not result["complete"] and (result["verified"], result["status"]) ==
                (prefix, status), label)
    else:
        require(result["complete"] and result["verified"] == 32, label)
        durations.append(result["pair_ns"])
        require(len(controls(identity, stream, "development", 32)) == 35, "controls")
print("seconds projected for 10000 pairs", [round(ns / 32 / 1e5, 2) for ns in durations])
