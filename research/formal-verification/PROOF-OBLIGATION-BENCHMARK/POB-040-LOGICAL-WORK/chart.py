"""Draw exact observed work and visit counts from the machine-readable receipt."""
import argparse
from html import escape
import json
from pathlib import Path


def label(x, y, text, *, bold=False):
    """Write simple readable SVG text."""
    weight = "700" if bold else "400"
    return f'<text x="{x}" y="{y}" font-weight="{weight}">{escape(text)}</text>'


def panel(data, left, title, *, cost, field, limit, show_bound=False):
    """Draw one deterministic categorical-to-finite-axis projection."""
    top, bottom, width = 62, 210, 248
    axis = [f'<path d="M {left} {top} V {bottom} H {left + width}" stroke="#475569" fill="none"/>',
            label(left, 37, title, bold=True),
            label(left + 93, bottom + 42, "Items n")]
    for n in range(6):
        x = left + n * width / 5
        axis.append(label(round(x - 3, 2), bottom + 19, str(n)))
    for scale in (0, limit // 2, limit):
        y = bottom - scale * (bottom - top) / limit
        axis.append(label(left - 25, round(y + 4, 2), str(scale)))

    reference = [row[field] for row in data["reference"] if row["input"][1] == cost]
    fold = [row[field] for row in data["fold"] if row["input"][1] == cost]
    rescan = [row[field] for row in data["rescan"] if row["input"][1] == cost]
    assert len(reference) == len(fold) == len(rescan) == 6 and reference == fold
    curves = [(reference, "#146755", None), (rescan, "#8d451c", "7 3")]
    if show_bound:
        curves.insert(0, ([2 * n for n in range(6)], "#525b70", "2 3"))
    for values, color, dash in curves:
        pixels = [(left + n * width / 5, bottom - value * (bottom - top) / limit)
                  for n, value in enumerate(values)]
        points = " ".join(f"{x:.2f},{y:.2f}" for x, y in pixels)
        dashes = "" if dash is None else f' stroke-dasharray="{dash}"'
        axis.append(f'<polyline points="{points}" fill="none" stroke="{color}" stroke-width="3"{dashes}/>')
    return axis


def chart(audit):
    """Compare work at cost one with visits at cost zero."""
    data = audit["native"]
    nodes = ['<svg xmlns="http://www.w3.org/2000/svg" width="672" height="323" viewBox="0 0 672 323" role="img">',
             '<title>POB-040 native work and visited items</title>',
             '<desc>Observed reference and fold traces overlap. Rescan visits grow quadratically even at zero cost. The left panel also includes the reference work bound.</desc>',
             '<rect width="672" height="323" fill="#fff"/>',
             '<g font-family="sans-serif" font-size="13" fill="#182436">']
    nodes.extend(panel(data, 46, "Logical work at cost 1", cost=1, field="work", limit=30, show_bound=True))
    nodes.extend(panel(data, 383, "Item visits at cost 0", cost=0, field="visits", limit=30))
    for x, text, color, dash in ((45, "Reference and fold", "#146755", None),
                                 (257, "Rescan", "#8d451c", "7 3"),
                                 (399, "2n work bound (left)", "#525b70", "2 3")):
        dashes = "" if dash is None else f' stroke-dasharray="{dash}"'
        nodes.append(f'<path d="M {x} 279 H {x + 24}" stroke="{color}" stroke-width="3"{dashes}/>')
        nodes.append(label(x + 33, 283, text))
    nodes.extend((label(45, 308, "Each curve contains all six admitted item counts."), "</g>", "</svg>"))
    return "\n".join(nodes) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("audit", type=Path)
    args = parser.parse_args()
    print(chart(json.loads(args.audit.read_text())), end="")
