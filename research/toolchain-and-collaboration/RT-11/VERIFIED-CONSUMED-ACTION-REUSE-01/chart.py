"""Plot cold, changed and exact-repeat elapsed costs from the paired native observations."""

import argparse
import json
from pathlib import Path
from xml.etree.ElementTree import Element, SubElement, tostring

from compare import analyze


LABELS = (
    ("verification", "Current ordinary verification"),
    ("lookup_or_build", "Artifact lookup or native build"),
    ("total", "Full measured request"),
)
ROWS = ("cold", "changed_premise", "edited_repeat")
COLORS = ("#263f82", "#9e431d", "#236250")
NAMES = ("Fresh edited build", "Changed-premise miss", "Exact edited hit")


def render(data):
    analyze(data)
    svg = Element("svg", {"xmlns": "http://www.w3.org/2000/svg", "viewBox": "0 0 1000 565",
                          "width": "1000", "height": "565", "role": "img", "aria-labelledby": "title desc"})
    SubElement(svg, "title", {"id": "title"}).text = "Verified consumed-contract reuse costs"
    SubElement(svg, "desc", {"id": "desc"}).text = (
        "Each line joins three measurements from the same pair. Circles indicate fresh builds, "
        "squares indicate changed-premise misses, and diamonds indicate exact repeats. "
        "Each panel uses its own linear scale in milliseconds."
    )

    def words(x, y, label, size=13):
        SubElement(svg, "text", {"x": str(x), "y": str(y), "font-family": "sans-serif",
                                  "font-size": str(size), "fill": "#243242"}).text = label

    def edge(points, color):
        SubElement(svg, "polyline", {"points": " ".join(f"{x:.2f},{y:.2f}" for x, y in points),
                                      "stroke": color, "stroke-width": "1.25", "fill": "none"})

    def marker(x, y, role):
        fill = COLORS[role]
        if role == 0:
            SubElement(svg, "circle", {"cx": f"{x:.2f}", "cy": f"{y:.2f}", "r": "5", "fill": fill})
        elif role == 1:
            SubElement(svg, "rect", {"x": f"{x-4:.2f}", "y": f"{y-4:.2f}", "width": "8", "height": "8", "fill": fill})
        else:
            SubElement(svg, "polygon", {"points": f"{x:.2f},{y-5:.2f} {x+5:.2f},{y:.2f} {x:.2f},{y+5:.2f} {x-5:.2f},{y:.2f}",
                                        "fill": fill})

    SubElement(svg, "rect", {"width": "1000", "height": "565", "fill": "white"})
    words(34, 32, "Verified consumed-contract reuse costs", 24)
    words(34, 54, "Three matched repetitions. Current ordinary verification precedes every result.", 13)
    for i, name in enumerate(NAMES):
        x = 36 + 248 * i
        marker(x, 78, i)
        words(x + 12, 82, name)
    for j, (phase, title) in enumerate(LABELS):
        y = 116 + 147 * j
        words(34, y, title, 16)
        rows = [[pair["cold"]["timing_ns"][phase] / 1e6,
                 *[pair["candidate"][key]["timing_ns"][phase] / 1e6 for key in ROWS[1:]]]
                for pair in data["pairs"]]
        extent = max(max(pair) for pair in rows) * 1.04
        for i, pair in enumerate(rows):
            at = y + 25 + i * 25
            words(42, at + 4, f"Pair {i + 1}")
            points = [(120 + value * 800 / extent, at + 2 * role - 2)
                      for role, value in enumerate(pair)]
            edge(points, "#97a4af")
            for role, (x, offset) in enumerate(points):
                marker(x, offset, role)
        axis = y + 96
        edge([(120, axis), (920, axis)], "#617386")
        for fraction in (0, 0.5, 1):
            x = 120 + fraction * 800
            edge([(x, axis), (x, axis + 5)], "#617386")
            words(x - 7, axis + 19, f"{extent*fraction:.1f}")
        words(953, axis + 18, "ms")
    return tostring(svg, encoding="unicode") + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(render(json.loads(args.raw.read_bytes())))


if __name__ == "__main__":
    main()
