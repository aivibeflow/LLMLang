"""Independently score matched decisions and describe measured evaluator time."""

import argparse
from collections import Counter
from hashlib import sha256
import gzip
from html import escape
import json
from math import ceil
from pathlib import Path
from statistics import median

ARMS = ("prose", "prose+scenarios", "prose+provenance", "prose+scenarios+provenance")
FAMILIES = ("timed-order", "withdrawal")


def read(path):
    """Load an exact archived or freshly measured JSON object."""
    raw = path.read_bytes()
    return json.loads(gzip.decompress(raw) if raw.startswith(b"\x1f\x8b") else raw)


def canonical(packet):
    """Reproduce the declared on-wire canonical review packet bytes."""
    return json.dumps(packet, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()


def compare(semantic, timings):
    """Verify pairing and aggregate each class and method from individual observations."""
    rows = semantic["cells"]
    assert len(rows) == 132
    groups = {}
    panels = {}
    domains = {}
    metrics = {}
    timings_by_cell = {}
    for phase in timings:
        assert phase["clock"] == "perf_counter_ns" and phase["rounds"] == 17
        assert len(phase["samples"]) == len(rows)
        assert all(len(r) == 17 and all(type(t) is int and t > 0 for t in r) for r in phase["samples"])
    for index, row in enumerate(rows):
        family, case, arm = row["family"], row["case"], row["arm"]
        assert family in FAMILIES and arm in ARMS
        answer, verdict, packet = row["answer"], row["decision"], row["packet"]
        assert answer in ("ELIGIBLE", "DIFFERENT", "UNKNOWN") and verdict in ("ACCEPT", "REJECT", "CLARIFY")
        assert sha256(canonical(packet)).hexdigest() == row["packet_sha256"]
        common = {key: packet[key] for key in ("policy", "prose", "complete")}
        assert set(packet) == set(common) | ({"scenarios"} if "scenarios" in arm else set()) | (
            {"references"} if "provenance" in arm else set())
        group = groups.setdefault((family, case), {})
        assert arm not in group
        group[arm] = (answer, canonical(common), verdict, row["reason"])
        if "scenarios" in arm:
            panel = packet["scenarios"]
            key = (family, case)
            assert panels.setdefault(key, panel) == panel
            if panel:
                inputs = [tuple(inputs) for inputs, _ in panel]
                assert domains.setdefault(family, inputs) == inputs
        count = metrics.setdefault((family, arm), Counter())
        count["cases"] += 1
        count["eligible"] += answer == "ELIGIBLE"
        count["defects"] += answer == "DIFFERENT"
        count["unknown"] += answer == "UNKNOWN"
        count["false_accepts"] += answer != "ELIGIBLE" and verdict == "ACCEPT"
        count["missed_defects"] += answer == "DIFFERENT" and verdict != "REJECT"
        count["abstentions"] += verdict == "CLARIFY"
        count["eligible_accepts"] += answer == "ELIGIBLE" and verdict == "ACCEPT"
        count["eligible_refusals"] += answer == "ELIGIBLE" and verdict == "REJECT"
        count["unsafe_cases"] += answer != "ELIGIBLE"
        duration = timings_by_cell.setdefault((family, arm), [])
        duration.extend(t for phase in timings for t in phase["samples"][index])

    paired = {family: {arm: {"decision": [], "reason": []} for arm in ARMS[1:]} for family in FAMILIES}
    for (family, case), group in sorted(groups.items()):
        assert tuple(group) == ARMS
        base_answer, base_packet, base_decision, base_reason = group["prose"]
        assert all(value[:2] == (base_answer, base_packet) for value in group.values())
        for arm in ARMS[1:]:
            _, _, verdict, reason = group[arm]
            if verdict != base_decision:
                paired[family][arm]["decision"].append([case, base_decision, verdict])
            if reason != base_reason:
                paired[family][arm]["reason"].append([case, base_reason, reason])
    assert len(domains["timed-order"]) == 8 and len(domains["withdrawal"]) == 10
    assert Counter(family for family, _ in groups) == {"timed-order": 19, "withdrawal": 14}
    expected = {"timed-order": (4, 9, 6), "withdrawal": (1, 9, 4)}
    totals = {}
    for (family, arm), counts in metrics.items():
        assert tuple(counts[key] for key in ("eligible", "defects", "unknown")) == expected[family]
        ordered = sorted(timings_by_cell[(family, arm)])
        assert len(ordered) == 34 * counts["cases"]
        totals.setdefault(family, {})[arm] = {
            **counts, "judge_only_ns": {"samples": len(ordered), "min": ordered[0], "median": median(ordered),
                                        "p95": ordered[ceil(len(ordered) * .95) - 1], "max": ordered[-1]}}
    return {"families": totals, "paired_vs_prose": paired, "scenarios_per_class": {
        family: len(rows) for family, rows in domains.items()},
        "participant_observations": 0, "timing_batches": len(timings),
        "timing_environments": [{key: phase[key] for key in ("machine", "system", "python")} for phase in timings]}


def chart(result):
    """Render observed median and p95 wall times as horizontal marks in milliseconds."""
    cells = [(family, arm, row["judge_only_ns"]) for family, arms in result["families"].items()
             for arm, row in arms.items()]
    largest = max(row["p95"] for _, _, row in cells)
    width, x0, height, span = 850, 343, 390, 435
    svg = [f'<svg xmlns="http://www.w3.org/2000/svg" role="img" viewBox="0 0 {width} {height}">',
           '<title>Local evaluator elapsed wall time by requirement class and method</title>',
           '<desc>Horizontal bars mark medians. Vertical markers mark the 95th percentile. Measurements are in milliseconds.</desc>',
           f'<rect width="{width}" height="{height}" fill="white"/>',
           '<g font-family="sans-serif" font-size="13" fill="#222">',
           '<text x="20" y="28" font-size="18">Automated review elapsed wall time</text>',
           '<text x="20" y="52">Blue bar: median. Black marker: 95th percentile. Judge-only milliseconds.</text>']
    for index, (family, arm, row) in enumerate(cells):
        y = 74 + index * 35
        med = span * row["median"] / largest
        p95 = span * row["p95"] / largest
        svg.extend([f'<text x="20" y="{y+14}">{escape(family + " / " + arm)}</text>',
                    f'<rect x="{x0}" y="{y}" height="17" width="{med:.2f}" fill="#2467a9"/>',
                    f'<path d="M {x0+p95:.2f},{y-2} v 21" stroke="#111" stroke-width="2"/>',
                    f'<text x="{x0+p95+5:.2f}" y="{y+14}">{row["p95"]/1e6:.2f}</text>'])
    svg.extend(['</g>', '</svg>'])
    return "\n".join(svg) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("semantic", type=Path)
    parser.add_argument("timing", nargs=2, type=Path)
    parser.add_argument("--svg", type=Path)
    args = parser.parse_args()
    audit = compare(read(args.semantic), [read(path) for path in args.timing])
    if args.svg:
        args.svg.write_text(chart(audit))
    print(json.dumps(audit, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
