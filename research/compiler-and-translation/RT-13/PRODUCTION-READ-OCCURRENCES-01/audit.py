"""Independently audit raw ABI rows and render projection disagreement counts."""

import argparse
from hashlib import sha256
import json
from pathlib import Path


def audit(path):
    """Recover retained binary identities and exact mismatch numerators."""
    data = json.loads(path.read_text())
    snapshot = data.pop("snapshot")
    binaries = {}
    counts = {}
    for mode, record in data["modes"].items():
        binaries[mode] = record["artifact"].pop("sha256")
        rows = record["rows"]
        reference = rows["preserving"]
        assert len(reference) == len({tuple(row["input"]) for row in reference}) == 27
        by_variant = {}
        for variant, actual in rows.items():
            controls = {"scalar": 0, "journal": 0}
            for a, b in zip(reference, actual, strict=True):
                assert a["input"] == b["input"]
                x, y = a["observation"], b["observation"]
                controls["scalar"] += (x["returned"], x["cell"]) != (y["returned"], y["cell"])
                controls["journal"] += x["effects"] != y["effects"]
                word = b["packed"]
                assert [((word >> 2) & 3), (word & 3)] == y["returned"]
                assert ((word >> 4) & 3) == y["cell"]
                digits = [(word >> shift) & 31 for shift in (21, 16, 11, 6)]
                expected = [10 + value if action == "read" else 20 + value for action, value in y["effects"]]
                assert [digit for digit in digits if digit] == expected
            by_variant[variant] = controls
        counts[mode] = by_variant
        assert all(boundary["status"] == "ASSUMED"
                   for boundary in data["ordinary_verification"]["primitive_boundaries"])
        assert len(data["ordinary_verification"]["primitive_boundaries"]) == 4
        assert record["compiler"]["sha256"] == sha256(path.with_name("generated-rust.rs").read_bytes()).hexdigest()
    assert counts["O0"] == counts["O3"] == {
        "preserving": {"scalar": 0, "journal": 0}, "node_only": {"scalar": 6, "journal": 27},
        "value_key": {"scalar": 0, "journal": 21}}
    assert all(len(record["rows"]) == 3 for record in data["modes"].values())
    return data, {"cases": 27, "checks_per_replay": 162, "mismatches": counts}, (snapshot, binaries)


def chart(counts):
    """Show independently computed mismatch counts as paired bars."""
    profiles = [("node_only", "Node key"), ("value_key", "Logical value key")]
    svg = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="620" height="245" viewBox="0 0 620 245" role="img" aria-labelledby="title desc">',
        '<title id="title">Disagreements with per-occurrence evaluation</title>',
        '<desc id="desc">Out of 27 each, the node key changes six scalar results and 27 journals. The logical value key changes zero scalar results and 21 journals.</desc>',
        '<rect width="620" height="245" fill="#fff"/>',
        '<g fill="#102638" font-family="sans-serif" font-size="14">',
        '<text x="20" y="28" font-size="18" font-weight="bold">Disagreements with per-occurrence evaluation</text>',
        '<text x="20" y="50">27 cases per control and optimization setting</text>',
    ]
    for value in (0, 9, 18, 27):
        x = 210 + value * 13
        svg.append(f'<line x1="{x}" x2="{x}" y1="68" y2="200" stroke="#c7d1d9"/>')
        svg.append(f'<text x="{x}" y="223" text-anchor="middle">{value}</text>')
    for index, (profile, label) in enumerate(profiles):
        y = 72 + 66 * index
        svg.append(f'<text x="20" y="{y + 13}" font-weight="bold">{label}</text>')
        for row, field in enumerate(("scalar", "journal")):
            current = y + row * 24
            number = counts[profile][field]
            svg.append(f'<text x="142" y="{current+15}">{field.title()}</text>')
            svg.append(f'<rect x="210" y="{current}" width="{number*13}" height="18" fill="#23688b"/>')
            svg.append(f'<text x="{217+number*13}" y="{current+15}">{number}</text>')
    return "\n".join([*svg, "</g>", "</svg>"]) + "\n"


def main():
    """Compare exact replays while retaining each recorded executable identity."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    first, summary, ids_first = audit(args.first)
    second, replay, ids_second = audit(args.second)
    assert first == second and summary == replay
    if args.chart:
        args.chart.write_text(chart(summary["mismatches"]["O3"]))
    print(json.dumps({**summary, "replay_identities": [ids_first, ids_second]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
