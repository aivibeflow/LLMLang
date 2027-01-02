"""Render checked timing and heap tables as Markdown."""
import gzip
import json
from statistics import median
import sys

from check import replay, schedule

with gzip.open(sys.argv[1]) as stream:
    data = json.load(stream)
replay(data)
cells = {}
for cell, row in zip(schedule(), data["rows"], strict=True):
    cells.setdefault(cell, []).append(row["timings"])


def observations(stage, n, proof, metric):
    def get(t):
        if metric == "ms":
            return t["stages_ns"][stage] / 1e6
        start, peak = t["heap_bytes"][stage]
        return (peak - start if metric == "extra" else peak) / 1024
    return [get(t) for t in cells[n, proof]]


def show(values):
    return f"{median(values):.3f} [{min(values):.3f}, {max(values):.3f}]"


print("# U135 stage observations\n")
print("Each cell gives median [min, max] over three rounds. Delta pairs each proof arm")
print("with the literal arm of the same round. The extra heap metric subtracts the")
print("stage entry level from its peak. Absolute peak includes retained state.\n")
flags = []
for metric, unit in [("ms", "Elapsed ms"), ("extra", "Extra KiB"), ("peak", "Peak KiB")]:
    for n in (10, 100):
        print(f"## {unit} for N = {n}\n")
        print("| Stage | Literal | Proof | Paired delta |")
        print("|---|---:|---:|---:|")
        for marker in data["rows"][0]["markers"]:
            stage = marker["stage"]
            a, b = [observations(stage, n, p, metric) for p in (False, True)]
            print(f"| {stage} | {show(a)} | {show(b)} | {show([y-x for x,y in zip(a,b)])} |")
            floor = 1 if metric == "ms" else 1024
            if median(b) > 2*median(a) and median(b)-median(a) > floor:
                flags.append(f"{unit}, N={n}, {stage}, proof/literal {median(b)/median(a):.2f}×")
            if n == 100:
                for proof, large in enumerate((a,b)):
                    small = median(observations(stage, 10, proof, metric))
                    if median(large) > 15*small and median(large)-small > floor:
                        flags.append(f"{unit}, {stage}, {['literal','proof'][proof]} growth {median(large)/small:.2f}×")
        print()
print("## Protocol flags\n")
for flag in flags:
    print("-", flag)
