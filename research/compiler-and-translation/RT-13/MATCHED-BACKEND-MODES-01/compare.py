"""Compare stable evidence and chart observed fresh-process timing spreads."""

from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent


def compare(paths):
    """Check stable native identity and semantic outcomes across build roots."""
    a, b = [json.loads(path.read_text()) for path in paths]
    for key in a.keys() - {"samples", "profiles"}:
        assert a[key] == b[key], key
    stable = ("build_ns", "split_ns")
    for name in a["profiles"]:
        v, w = (item["profiles"][name] for item in (a, b))
        assert {k: v[k] for k in v if k not in stable} == {k: w[k] for k in w if k not in stable}, name
    groups = defaultdict(list)
    for ledger in (a, b):
        for row in ledger["samples"]:
            assert row["trace_sha256"] == a["oracle_sha256"] and row["cases"] == 4596
            groups[row["profile"]].append(row["process_ns"] / 1_000_000)
    cells = []
    for name, values in sorted(groups.items()):
        cells.append({"profile": name, "samples": len(values),
                      "minimum_ms": min(values), "median_ms": median(values), "maximum_ms": max(values)})
    return {"ledger_sha256": [sha256(path.read_bytes()).hexdigest() for path in paths],
            "stable_exact_artifacts": sorted(a["profiles"]),
            "timed_oracle_cases": sum(r["cases"] for ledger in (a, b) for r in ledger["samples"]),
            "process": cells}


def chart(summary):
    """Draw six process timing ranges on one common linear scale."""
    extent = max(row["maximum_ms"] for row in summary["process"])
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" width="800" height="312" viewBox="0 0 800 312" '
           'role="img" aria-labelledby="title desc">',
           '<title id="title">Matched checked-add fresh process wall time</title>',
           '<desc id="desc">Every row includes ten successful processes handling all 4,596 cases. '
           'Ranges and medians use a shared linear millisecond scale.</desc>',
           '<rect width="800" height="312" fill="#fff"/>',
           '<g font-family="sans-serif" fill="#152b3e">',
           '<text x="20" y="30" font-size="20" font-weight="bold">Matched fresh-process wall time</text>',
           '<text x="20" y="53" font-size="13">10 processes per row, 4,596 checked-add cases per process. '
           'Line = observed range. Dot = median.</text>']
    for i, row in enumerate(summary["process"]):
        y = 87 + i * 33
        low, center, high = [233 + row[key] / extent * 520 for key in ("minimum_ms", "median_ms", "maximum_ms")]
        svg.extend([f'<text x="20" y="{y + 4}" font-size="13">{row["profile"]}</text>',
                    f'<line x1="{low:.2f}" x2="{high:.2f}" y1="{y}" y2="{y}" stroke="#27627d" stroke-width="3"/>',
                    f'<circle cx="{center:.2f}" cy="{y}" r="4.1" fill="#a94513"/>'])
    svg.extend(['<line x1="233" y1="274" x2="753" y2="274" stroke="#91a1ac"/>',
                '<text x="233" y="293" font-size="11">0 ms</text>',
                f'<text x="753" y="293" text-anchor="end" font-size="11">{extent:.2f} ms</text>',
                '</g></svg>'])
    return "\n".join(svg) + "\n"


if __name__ == "__main__":
    if sys.argv[1:] == ["--chart"]:
        print(chart(json.loads((HERE / "comparison.json").read_text())), end="")
    else:
        paths = [Path(path) for path in sys.argv[1:]] or [HERE / "evidence.json", HERE / "replay.json"]
        print(json.dumps(compare(paths), indent=2))
