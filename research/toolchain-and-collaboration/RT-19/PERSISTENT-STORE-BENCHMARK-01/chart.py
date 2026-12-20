"""Draw each measured pair from raw JSON, using one linear scale per panel."""

import argparse
import json
from pathlib import Path
from xml.etree.ElementTree import Element, SubElement, tostring

from compare import analyze


LABELS = (
    ("initial_start", "Initial daemon start"),
    ("uninterrupted_commit", "Uninterrupted edited commit"),
    ("recover_unpublished_start", "Restart after staged-only exit"),
    ("recover_published_start", "Restart after published exit"),
    ("auth_before", "Missing-credential refusal before"),
    ("auth_after", "Missing-credential refusal after"),
)


def draw(raw):
    analyze(raw)
    width, height = 1152, 765
    svg = Element("svg", {"xmlns": "http://www.w3.org/2000/svg", "width": str(width), "height": str(height),
                          "viewBox": f"0 0 {width} {height}", "role": "img", "aria-labelledby": "title desc"})
    SubElement(svg, "title", {"id": "title"}).text = "Native Toolchain persistent workspace timings"
    SubElement(svg, "desc", {"id": "desc"}).text = (
        "Six panels show the five paired JSON and SQLite measurements in milliseconds. "
        "Circles are JSON, squares are SQLite, and a line connects each pair. Each panel has its own linear scale."
    )

    def text(x, y, label, size=14, fill="#273747", anchor="start"):
        elem = SubElement(svg, "text", {"x": str(x), "y": str(y), "fill": fill,
                                        "font-size": str(size), "text-anchor": anchor,
                                        "font-family": "sans-serif"})
        elem.text = label

    def line(x1, y1, x2, y2, color):
        SubElement(svg, "line", {"x1": f"{x1:.2f}", "x2": f"{x2:.2f}", "y1": f"{y1:.2f}",
                                 "y2": f"{y2:.2f}", "stroke": color, "stroke-width": "1.4"})

    def symbol(x, y, shape, fill):
        if shape == "circle":
            SubElement(svg, "circle", {"cx": f"{x:.2f}", "cy": f"{y:.2f}", "r": "4.6", "fill": fill})
        else:
            SubElement(svg, "rect", {"x": f"{x - 4.2:.2f}", "y": f"{y - 4.2:.2f}",
                                     "width": "8.4", "height": "8.4", "fill": fill})

    SubElement(svg, "rect", {"x": "0", "y": "0", "width": str(width), "height": str(height), "fill": "white"})
    text(35, 38, "Native Toolchain persistent workspace timings", 25)
    text(35, 65, "Five matched pairs on one host, each drawn on its own linear panel scale", 14)
    symbol(815, 53, "circle", "#234e8c")
    text(831, 58, "JSON", 14)
    symbol(920, 53, "square", "#a34117")
    text(936, 58, "SQLite", 14)

    by_pair = {i: {item["backend"]: item["timing_ns"] for item in raw["cases"] if item["pair"] == i}
               for i in range(1, 6)}
    for position, (key, heading) in enumerate(LABELS):
        left, top = 35 + 560 * (position % 2), 106 + 218 * (position // 2)
        data = [(by_pair[i]["json"][key] / 1_000_000, by_pair[i]["sqlite"][key] / 1_000_000)
                for i in by_pair]
        max_ms = max(max(j, s) for j, s in data) * 1.06
        x0, x1 = left + 75, left + 480
        text(left, top, heading, 17)
        for i, (json_ms, sqlite_ms) in enumerate(data, 1):
            y = top + 25 + 22 * i
            text(left + 10, y + 4, f"Pair {i}", 12)
            j = x0 + (x1 - x0) * json_ms / max_ms
            s = x0 + (x1 - x0) * sqlite_ms / max_ms
            line(j, y - 2, s, y + 2, "#8694a4")
            symbol(j, y - 2, "circle", "#234e8c")
            symbol(s, y + 2, "square", "#a34117")
        axis = top + 150
        line(x0, axis, x1, axis, "#596c7c")
        for fraction in (0, 0.5, 1):
            x = x0 + (x1 - x0) * fraction
            line(x, axis, x, axis + 5, "#596c7c")
            text(x, axis + 21, f"{max_ms * fraction:.2f}", 12, anchor="middle")
        text(x1 + 12, axis + 21, "ms", 12)

    return tostring(svg, encoding="unicode") + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    args.output.write_text(draw(json.loads(args.raw.read_bytes())))


if __name__ == "__main__":
    main()
