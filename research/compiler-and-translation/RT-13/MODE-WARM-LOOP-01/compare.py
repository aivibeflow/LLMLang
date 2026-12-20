"""Independently check sample boundaries and render ranges from archived timings."""

import argparse
import json
from pathlib import Path
from statistics import median

MODES = ("aot_O0", "aot_O3", "orc_O3")
LABELS = ("LLVM AOT O0", "LLVM AOT O3", "LLVM ORC O3")


def bounds(values):
    return {"samples": len(values), "min": min(values), "median": median(values), "max": max(values)}


def compare(first, second):
    reports = [first, second]
    assert {row["seed"] for row in reports} == {37, 91}
    stable = [key for key in first if key not in
              ("samples", "seed", "reference_artifacts", "orc_host_preparation_ns")]
    assert all(first[k] == second[k] for k in stable)
    for mode in MODES:
        assert first["reference_artifacts"][mode]["files"] == second["reference_artifacts"][mode]["files"]
    calls = first["calls_per_timed_sample"]
    assert calls == 4596 * 1000
    assert first["negative_controls"] == {mode: 3661 for mode in MODES}
    for report in reports:
        for case in range(7):
            block = [s for s in report["samples"] if s["batch"] == case]
            assert len(block) == 3
            assert {s["mode"] for s in block} == set(MODES)
            assert {s["order"] for s in block} == {0, 1, 2}
        assert len(report["samples"]) == 21
        for sample in report["samples"]:
            assert sample["warmup_sum"] == first["warm_checksum"]
            assert sample["timed_sum"] == first["timed_checksum"]
            materialization = sample["materialization_ns"]
            assert (materialization is not None) == (sample["mode"] == "orc_O3")
            assert 0 < sample["warm_ns"] < sample["whole_process_ns"]
            assert sample["warm_ns"] + (materialization or 0) < sample["whole_process_ns"]
            assert materialization is None or materialization > 0
    combined = [sample for report in reports for sample in report["samples"]]
    summaries = {}
    for mode in MODES:
        subset = [sample for sample in combined if sample["mode"] == mode]
        warm = [sample["warm_ns"] for sample in subset]
        data = {"warm_ns": bounds(warm), "warm_ns_per_call": bounds([row / calls for row in warm]),
                "whole_process_ns": bounds([sample["whole_process_ns"] for sample in subset])}
        if mode == "orc_O3":
            data["materialization_ns"] = bounds([sample["materialization_ns"] for sample in subset])
        else:
            data["aot_preparation_ns"] = bounds([row["reference_artifacts"][mode]["preparation_ns"]
                                                for row in reports])
        summaries[mode] = data
    return {
        "baseline": first["baseline"], "calls_per_sample": calls,
        "total_timed_calls": calls * len(combined), "whole_process_samples": len(combined),
        "negative_mismatches_per_mode_per_seed": first["negative_controls"],
        "profiles": summaries,
    }


def svg(summary):
    """Draw each profile's measured per-call bounds on a shared linear axis."""
    x0, scale = 155, 35
    outline = ['<svg xmlns="http://www.w3.org/2000/svg" width="720" height="228" viewBox="0 0 720 228">',
               '<title>Observed warm-loop cost per call</title>',
               '<rect width="720" height="228" fill="white"/>',
               '<g font-family="sans-serif" font-size="14" fill="#172b41">']
    for sample, (key, label) in enumerate(zip(MODES, LABELS, strict=True)):
        y = 38 + sample * 47
        value = summary["profiles"][key]["warm_ns_per_call"]
        low, med, high = (x0 + value[k] * scale for k in ("min", "median", "max"))
        outline.extend([
            f'<text x="12" y="{y + 5}">{label}</text>',
            f'<line x1="{low:.2f}" y1="{y}" x2="{high:.2f}" y2="{y}" stroke="#234262" stroke-width="5"/>',
            f'<circle cx="{med:.2f}" cy="{y}" r="7" fill="#a03a27"/>',
            f'<text x="{med + 10:.2f}" y="{y - 11}">{value["median"]:.2f}</text>',
        ])
    for tick in range(0, 15, 2):
        x = x0 + tick * scale
        outline.append(f'<text x="{x}" y="184" text-anchor="middle">{tick}</text>')
    outline.append('<text x="155" y="213">Nanoseconds per call. Line spans min to max. Dot shows median, 14 samples per mode.</text>')
    outline.append('</g></svg>')
    return "\n".join(outline) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    summary = compare(*(json.loads(path.read_text()) for path in (args.first, args.second)))
    if args.chart:
        args.chart.write_text(svg(summary))
    print(json.dumps(summary, indent=2, sort_keys=True))
