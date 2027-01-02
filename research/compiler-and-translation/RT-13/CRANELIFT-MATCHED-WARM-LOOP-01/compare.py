"""Recompute RT-13 performance observations and render the warm comparison."""

import argparse
from html import escape
import json
from pathlib import Path
from random import Random
from statistics import median

HERE = Path(__file__).resolve().parent
MEASUREMENT = json.loads((HERE / "protocol.json").read_bytes())["measurement"]
MODES = MEASUREMENT["modes"]
LABELS = {"aot_O0": "LLVM AOT O0", "aot_O3": "LLVM AOT O3",
          "orc_O3": "LLVM ORC O3", "cranelift_speed": "Cranelift JIT speed"}


def span(values, divisor):
    return [round(value / divisor, 3) for value in (min(values), median(values), max(values))]


def summarize(ledgers):
    seeds = MEASUREMENT["order_seeds"]
    assert [receipt["seed"] for receipt in ledgers] == seeds
    connections = {mode: [] for mode in MODES}
    invariants = ("baseline", "affinity", "toolchain", "cpu_model", "offline_availability", "sources",
                  "protocol_sha256", "runner_sha256", "launcher_template_sha256", "llvm_library_sha256",
                  "shared_driver_sha256", "oracle_table_sha256", "reference_sha256", "input_sha256",
                  "correctness_cases", "warm_calls", "timed_calls", "negative_controls", "machine_code")
    assert all(ledgers[0][key] == ledgers[1][key] for key in invariants)
    first = ledgers[0]
    count = first["correctness_cases"]
    assert count == 4596 and first["timed_calls"] == count * MEASUREMENT["timed_repetitions"]
    assert first["warm_calls"] == count * MEASUREMENT["warm_repetitions"]
    assert first["negative_controls"] == {mode: 3661 for mode in MODES}
    for row in ledgers:
        random = Random(row["seed"])
        assert row["affinity"] == [MEASUREMENT["cpu"]]
        assert len(row["samples"]) == len(MODES) * MEASUREMENT["batches_per_seed"]
        for batch in range(MEASUREMENT["batches_per_seed"]):
            expected = list(MODES)
            random.shuffle(expected)
            actual = [sample for sample in row["samples"] if sample["batch"] == batch]
            assert [sample["mode"] for sample in actual] == expected
            assert [sample["order"] for sample in actual] == list(range(len(MODES)))
            for sample in actual:
                assert 0 < sample["warm_ns"] < sample["process_ns"]
                assert sample["warmup_sum"] * 2 % (1 << 64) == sample["timed_sum"]
                assert (sample["warmup_sum"], sample["timed_sum"]) == tuple(
                    row["samples"][0][key] for key in ("warmup_sum", "timed_sum"))
                assert (sample["materialization_ns"] is None) == sample["mode"].startswith("aot")
                connections[sample["mode"]].append(sample)
    report = {}
    for mode, rows in connections.items():
        artifacts = [item["artifacts"][mode] for item in ledgers]
        assert artifacts[0]["loaded_dependencies"] == artifacts[1]["loaded_dependencies"]
        assert artifacts[0]["file_bytes"] == artifacts[1]["file_bytes"]
        report[mode] = {
            "samples": len(rows), "timed_calls": len(rows) * first["timed_calls"],
            "warm_ns_per_call_min_median_max": span([sample["warm_ns"] for sample in rows], first["timed_calls"]),
            "process_ms_min_median_max": span([sample["process_ns"] for sample in rows], 1_000_000),
            "materialization_ms_min_median_max": span([sample["materialization_ns"] for sample in rows], 1_000_000)
            if rows[0]["materialization_ns"] else None,
            "host_preparation_ms_by_seed": [round(entry["preparation_ns"] / 1_000_000, 3) for entry in artifacts],
            "root_artifact_identity_equal": artifacts[0]["file_sha256"] == artifacts[1]["file_sha256"],
            "loaded_dependencies_including_interpreter": len(artifacts[0]["loaded_dependencies"]),
            "launcher_bytes": artifacts[0]["file_bytes"][0],
        }
    return {"samples": sum(entry["samples"] for entry in report.values()),
            "timed_calls_total": sum(entry["timed_calls"] for entry in report.values()),
            "seeds": seeds, "timed_calls_per_sample": first["timed_calls"], "correctness_cases": count,
            "modes": report}


def chart(report, path):
    """Render min, median and max native warm ns/call from the summarized measurements."""
    low = min(entry["warm_ns_per_call_min_median_max"][0] for entry in report["modes"].values())
    high = max(entry["warm_ns_per_call_min_median_max"][2] for entry in report["modes"].values())
    origin = int(low)
    ceiling = int(high) + 1
    width, height, left, right = 760, 292, 175, 675

    def x(value):
        return round(left + (right - left) * (value - origin) / (ceiling - origin), 2)

    svg = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 {width} {height}" '
           'role="img" aria-labelledby="title description">',
           '<title id="title">Warm checked-add calls with the shared RT-13 driver</title>',
           '<desc id="description">Horizontal lines show observed minima and maxima, with a dot marking each median. '
           'Four x86-64 routes with fourteen samples each.</desc>',
           f'<rect width="{width}" height="{height}" fill="white"/>',
           '<g font-family="sans-serif" fill="#18212d">',
           '<text x="25" y="29" font-size="20" font-weight="bold">Warm checked-add calls</text>',
           '<text x="25" y="52" font-size="13">Observed range and median. 14 samples per mode on one x86-64 host.</text>']
    for tick in range(origin, ceiling + 1, max(1, (ceiling - origin) // 8)):
        location = x(tick)
        svg += [f'<line x1="{location}" y1="70" x2="{location}" y2="229" stroke="#d7dde2"/>',
                f'<text x="{location}" y="247" font-size="12" text-anchor="middle">{tick}</text>']
    for index, mode in enumerate(MODES):
        y = 90 + index * 38
        a, b, c = report["modes"][mode]["warm_ns_per_call_min_median_max"]
        svg += [f'<text x="25" y="{y + 5}" font-size="14">{escape(LABELS[mode])}</text>',
                f'<line x1="{x(a)}" y1="{y}" x2="{x(c)}" y2="{y}" stroke="#285b77" stroke-width="3"/>',
                f'<circle cx="{x(b)}" cy="{y}" r="5" fill="#21485e"/>',
                f'<text x="728" y="{y + 5}" font-size="13" text-anchor="end">{b:.2f}</text>']
    svg += [f'<text x="{(left + right) // 2}" y="272" font-size="13" text-anchor="middle">Nanoseconds per call</text>',
            "</g>", "</svg>"]
    path.write_text("\n".join(svg) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("seed37", type=Path)
    parser.add_argument("seed91", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    report = summarize([json.loads(path.read_bytes()) for path in (args.seed37, args.seed91)])
    if args.chart:
        chart(report, args.chart)
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
