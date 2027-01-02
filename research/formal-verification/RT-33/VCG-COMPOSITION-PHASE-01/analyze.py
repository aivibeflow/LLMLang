"""Check the preserved evidence and chart command latency for the static cohort."""
import argparse
import json
from pathlib import Path
from statistics import median
from xml.sax.saxutils import escape

from benchmark import PROTOCOL, check_case, digest


def summary(data):
    protocol = json.loads(PROTOCOL.read_text())
    assert data["protocol_sha256"] == digest(PROTOCOL)
    assert [case["fixture"] for case in data["cases"]] == protocol["fixtures"]
    assert data["os"] == "Linux" and data["machine"] == "x86_64"
    native = {"cold": [], "repeat": []}
    legacy = {"first": [], "repeat": []}
    for case in data["cases"]:
        check_case(case)
        assert case["independent_receipt_check_ns"] > 0
        if case["legacy"] is None:
            continue
        for trial in case["native"]:
            native[trial["mode"]].append(trial["mcp_ns"])
        for label, trial in zip(legacy, case["legacy"]["trials"]):
            legacy[label].append(trial["command_ns"])
    return {f"{name} {mode}": {"n": len(values), "min_ns": min(values),
                                "median_ns": median(values), "max_ns": max(values)}
            for name, cohort in (("MCP", native), ("Boogie CLI", legacy))
            for mode, values in cohort.items()}


def chart(summaries, path):
    rows = ['<svg xmlns="http://www.w3.org/2000/svg" width="750" height="285" viewBox="0 0 750 285" role="img" aria-labelledby="title desc">',
            '<title id="title">Elapsed latency for four static composition inputs</title>',
            '<desc id="desc">Each horizontal interval shows the minimum and maximum. The circle marks the median. Each row has four samples.</desc>',
            '<rect width="750" height="285" fill="white"/>',
            '<text x="25" y="30" font-family="sans-serif" font-weight="bold" font-size="19">Four static composition inputs, milliseconds</text>',
            '<text x="25" y="55" font-family="sans-serif" font-size="13">Min–max and median per command boundary, Python seed 37</text>']
    axis_max = max(group["max_ns"] / 1_000_000 for group in summaries.values())
    end = int(axis_max / 100 + 1) * 100
    axis_length = 475
    for i in range(6):
        x = 165 + i * axis_length / 5
        rows.append(f'<path d="M{x:g} 70v155" stroke="#d3dbe2"/>')
        rows.append(f'<text x="{x:g}" y="247" text-anchor="middle" font-family="sans-serif" font-size="12">{i * end / 5:g}</text>')
    for i, (label, group) in enumerate(summaries.items()):
        y = 90 + i * 39
        low, middle, high = [165 + group[key] / 1_000_000 * axis_length / end
                             for key in ("min_ns", "median_ns", "max_ns")]
        rows.extend([f'<text x="25" y="{y + 4}" font-family="sans-serif" font-size="13">{escape(label)} (n={group["n"]})</text>',
                     f'<path d="M{low:.2f} {y}H{high:.2f}" stroke="#243e55" stroke-width="4"/>',
                     f'<circle cx="{middle:.2f}" cy="{y}" r="5" fill="#243e55"/>',
                     f'<text x="652" y="{y + 4}" font-family="sans-serif" font-size="12">{group["median_ns"] / 1_000_000:.2f} ms</text>'])
    path.write_text("\n".join([*rows, "</svg>"]) + "\n")


def semantics(data):
    cases = []
    for row in data["cases"]:
        native = [{key: trial[key] for key in ("rows", "compatibility", "reused_state_checks", "failures")}
                  for trial in row["native"]]
        legacy = row["legacy"]
        legacy = None if legacy is None else (legacy["source"], legacy["bytes"],
                                              [{k: t[k] for k in ("exit", "stdout", "stderr")}
                                               for t in legacy["trials"]])
        # Timeout values are supervisory metadata and do not alter the formula.
        requests = [tuple(line for line in wire.splitlines() if not line.startswith("(set-option :timeout"))
                    for wire in row["wire"]["requests"]]
        cases.append((row["fixture"], row["operations"], row["identities"], native, legacy, requests))
    return data["digests"], cases


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("timings", type=Path)
    parser.add_argument("--svg", type=Path)
    parser.add_argument("--compare", type=Path)
    args = parser.parse_args()
    data = json.loads(args.timings.read_text())
    summaries = summary(data)
    if args.compare:
        other = json.loads(args.compare.read_text())
        summary(other)
        assert semantics(data) == semantics(other)
    if args.svg:
        chart(summaries, args.svg)
    print(json.dumps(summaries, indent=2))


if __name__ == "__main__":
    main()
