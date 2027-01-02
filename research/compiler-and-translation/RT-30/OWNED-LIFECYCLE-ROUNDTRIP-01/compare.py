"""Compare exact semantic receipts and report separately measured timing spread."""

from collections import defaultdict
from hashlib import sha256
from html import escape
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent


def compare(first, second):
    """Require semantic provenance, native controls and work to match across roots."""
    samples = [json.loads(path.read_text()) for path in (first, second)]
    for key in ("id", "baseline", "host", "source", "shared_provider_inputs", "provider", "bridge_archive",
                "timing_driver", "server", "cc", "rustc", "timing_clock"):
        assert samples[0][key] == samples[1][key], key
    size_changes = {}
    snapshot_pairs = {}
    for left, right in zip(samples[0]["routes"], samples[1]["routes"], strict=True):
        stable = ("from", "to", "source", "generated", "returned", "refusals",
                  "mutation", "observations")
        for key in stable:
            assert left[key] == right[key], (left["from"], key)
        a, b = left["llmlang"], right["llmlang"]
        assert {key: value for key, value in a.items() if key != "snapshot"} == {
            key: value for key, value in b.items() if key != "snapshot"}, left["from"]
        snapshot_pairs[left["from"]] = [a["snapshot"], b["snapshot"]]
        size_changes.update({name: {"bytes": [left["artifacts"][name]["bytes"], right["artifacts"][name]["bytes"]],
                                   "sha256_equal": left["artifacts"][name]["sha256"] == right["artifacts"][name]["sha256"]}
                             for name in left["artifacts"]})
    groups = defaultdict(list)
    for receipt in samples:
        for row in receipt["samples"]:
            groups[row["artifact"], row["mode"]].append(row["wall_ns"] / row["transactions"])
    return {"receipts_sha256": [sha256(path.read_bytes()).hexdigest() for path in (first, second)],
            "cases_per_replay": sum(row["cases"] for route in samples[0]["routes"] for row in route["observations"]),
            "snapshots": snapshot_pairs, "artifacts": size_changes, "timing": [
        {"artifact": name, "mode": phase, "samples": len(values), "minimum_ns": min(values),
         "median_ns": median(values), "maximum_ns": max(values)}
        for (name, phase), values in sorted(groups.items())]}


def chart(results):
    """Render min, median and max with a separate horizontal scale per measurement."""
    doc = ['<svg xmlns="http://www.w3.org/2000/svg" width="980" height="365" viewBox="0 0 980 365" '
           'role="img" aria-labelledby="title desc">',
           '<title id="title">Native dispatch and lifecycle timing receipts</title>',
           '<desc id="desc">Two panels show minimum, median and maximum nanoseconds per transaction, '
           'with ten samples per artifact and phase on one pinned logical CPU.</desc>',
           '<rect width="980" height="365" fill="#fff"/>',
           '<g font-family="sans-serif" fill="#17253a">',
           '<text x="20" y="27" font-size="20" font-weight="bold">Native lifecycle translation timing</text>',
           '<text x="20" y="48" font-size="13">Ten samples per row. Line = observed range. Dot = median. '
           'Each panel has its own scale.</text>']
    for index, (mode, title) in enumerate((
        ("busy-dispatch", "Busy path: one denied provider call"),
        ("complete-lifecycle", "Complete lease: create, transfer, read, release"),
    )):
        x = 20 + index * 480
        rows = [row for row in results["timing"] if row["mode"] == mode]
        extent = max(row["maximum_ns"] for row in rows)
        doc.append(f'<text x="{x}" y="78" font-size="14" font-weight="bold">{title}</text>')
        for offset, row in enumerate(rows):
            y = 104 + 29 * offset
            low, middle, high = [x + 127 + row[field] / extent * 315
                                 for field in ("minimum_ns", "median_ns", "maximum_ns")]
            doc.extend([
                f'<text x="{x}" y="{y + 4}" font-size="12">{escape(row["artifact"].replace("_", " "))}</text>',
                f'<line x1="{low:.2f}" x2="{high:.2f}" y1="{y}" y2="{y}" stroke="#236277" stroke-width="3"/>',
                f'<circle cx="{middle:.2f}" cy="{y}" r="4" fill="#a44719"/>',
            ])
        doc.extend([f'<line x1="{x + 127}" x2="{x + 442}" y1="328" y2="328" stroke="#9aa6b2"/>',
                    f'<text x="{x + 127}" y="346" font-size="11">0 ns</text>',
                    f'<text x="{x + 442}" y="346" text-anchor="end" font-size="11">{extent:.2f} ns</text>'])
    return "\n".join(doc + ["</g></svg>"]) + "\n"


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] == "--chart":
        print(chart(json.loads((HERE / "replay-comparison.json").read_text())), end="")
    elif len(sys.argv) == 3:
        print(json.dumps(compare(Path(sys.argv[1]), Path(sys.argv[2])), indent=2))
    else:
        print(json.dumps(compare(HERE / "evidence.json", HERE / "replay.json"), indent=2))
