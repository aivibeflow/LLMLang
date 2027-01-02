#!/usr/bin/env python3
"""Check the published libm CSV summaries and draw coverage.svg in this directory.

Run with Python 3.9+ from the CSV directory. This checks recorded results.
It does not rerun proof generation or proof checking.
"""
import csv
from collections import Counter
from pathlib import Path
from statistics import median

if not __debug__:
    raise SystemExit("Run without -O so that all checks execute.")


def read(name):
    with open(name + ".csv", newline="", encoding="utf-8") as f:
        return list(csv.DictReader(f))


def index(name, *keys):
    rows = read(name)
    table = {tuple(r[k] for k in keys): r for r in rows}
    assert len(rows) == len(table), f"Duplicate key in {name}"
    return table


phases = ("before", "after")
routes = ("z3", "alethe", "adaptive", "cpc")
audit = read("audit")
n = len(audit)
assert n == len({r["obligation_hash"] for r in audit}) == 388
assert Counter(r["kind"] for r in audit) == dict(
    body_conformance=132, public_refinement=143, call_compatibility=113)
counts = {}
for phase in phases:
    flags = []
    for row in audit:
        values = {k[len(phase)+1:]: v for k, v in row.items() if k.startswith(phase + "_")}
        assert set(values.values()) <= {"True", "False"}
        f = {k: v == "True" for k, v in values.items()}
        assert f["domain_valid"]
        for route in routes:
            assert f[route + "_checked"] == f[route + "_valid"]
            assert not f[route + "_valid"] or f[route + "_generated"]
        for metric in ("generated", "valid"):
            assert f["either_" + metric] == any(f[r + "_" + metric] for r in routes)
        for route in routes + ("either", "mixed_queries"):
            assert not f[route + "_with_dependencies"] or f[route + "_valid"]
        for suffix in ("_valid", "_with_dependencies"):
            assert not f["either" + suffix] or f["mixed_queries" + suffix]
        assert f["one_route_with_dependencies"] == any(f[r + "_with_dependencies"] for r in routes)
        flags.append(f)
    counts[phase] = Counter(k for f in flags for k, yes in f.items() if yes)

chart = [
    ("Z3 native", "z3_valid", (180, 180)),
    ("Alethe", "alethe_valid", (0, 0)),
    ("Alethe with retry", "adaptive_valid", (77, 224)),
    ("CPC", "cpc_valid", (128, 283)),
    ("One format per obligation", "either_valid", (225, 284)),
    ("With dependencies", "either_with_dependencies", (223, 278)),
    ("Mixed formats", "mixed_queries_valid", (282, 284)),
    ("With dependencies", "mixed_queries_with_dependencies", (278, 278)),
]
for label, key, expected in chart:
    pair = tuple(counts[p][key] for p in phases)
    assert pair == expected, (key, pair)
    print(key, *pair)
for i, phase in enumerate(phases):
    assert [counts[phase][r + "_generated"] for r in routes] == (
        [368, 137, 137, 233], [370, 292, 292, 319])[i]
    assert [counts[phase][r + "_with_dependencies"] for r in routes] == (
        [179, 0, 77, 127], [179, 0, 224, 278])[i]

groups = index("groups", "group", "route")
sizes = dict(same=(401, 401), unaffected=(441, 410), dead=(151, 124), bridge=(1091, 1091))
assert len(groups) == 16
for (group, route), row in groups.items():
    assert route in routes
    assert (int(row["original"]), int(row["unique"])) == sizes[group]
    a, b, gained, lost = (int(row[k]) for k in ("valid_before", "valid_after", "gained", "lost"))
    assert a - lost == b - gained and 0 <= lost <= a and 0 <= gained <= b
    if group == "bridge":
        assert a == b == 0
print("Original queries by group", {g: v[0] for g, v in sizes.items()})

for i, phase in enumerate(phases):
    times = index(("previous-timings", "timings")[i], "route", "sample")
    for route, valid in zip(routes, ([448, 7, 390, 500], [391, 7, 401, 540])[i]):
        assert int(times[route, "all"]["count"]) == (2084, 2025)[i]
        assert int(times[route, "valid"]["count"]) == valid
        if i == 0:
            assert sum(int(groups[g, route]["valid_before"]) for g in sizes) == valid
    # Check per-query medians before computing the median across queries.
    runs = [index("speed_" + phase + s, "id") for s in ("", "_2", "_3", "_median")]
    ref = runs.pop()
    assert len(ref) == int(times["z3", "valid"]["count"])
    assert all(run.keys() == ref.keys() for run in runs)
    summary = {}
    for field in ("verify", "warm", "cold"):
        values = [median(float(run[h][field]) for run in runs) for h in ref]
        assert values == [float(row[field]) for row in ref.values()]
        summary[field] = round(1000 * median(values), 2)
    wins = sum(float(r["verify"]) < float(r["warm"]) for r in ref.values())
    assert wins == (287, 206)[i]
    print(phase, len(ref), "queries, median ms", summary, "faster than warm Z3", wins)

svg = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 686" role="img">',
       '<title>Accepted libm obligations before and after query rewriting</title>',
       '<desc>One format per obligation covers 225 before and 284 after. With dependencies, '
       'mixed formats cover 278 of 388 in both runs.</desc>',
       '<rect width="960" height="686" fill="white"/>',
       '<g font-family="DejaVu Sans, sans-serif" fill="#152e41" font-size="16">',
       '<text x="30" y="40" font-size="25" font-weight="bold">libm proof coverage</text>',
       f'<text x="30" y="70">Accepted obligations out of {n}</text>']
colors = ("#64748b", "#00756b")
for x, label, color in zip((650, 788), ("Before", "After"), colors):
    svg.append(f'<rect x="{x}" y="43" width="24" height="13" fill="{color}"/>'
               f'<text x="{x+32}" y="56">{label}</text>')
for i, (label, key, _) in enumerate(chart):
    y = 108 + i * 70 + (12 if i >= 4 else 0) + (12 if i >= 6 else 0)
    if i in (4, 6):
        svg.append(f'<path d="M30 {y-33}h900" stroke="#b5c6d1"/>')
    x = 50 if i in (5, 7) else 30
    weight = "bold" if i in (4, 6) else "normal"
    svg.append(f'<text x="{x}" y="{y+11}" font-weight="{weight}">{label}</text>')
    for j, phase in enumerate(phases):
        count = counts[phase][key]
        top = y - 14 + 23*j
        width = count * 570 / n
        svg.append(f'<rect x="290" y="{top}" width="570" height="16" fill="#edf2f6"/>'
                   f'<rect x="290" y="{top}" width="{width:.2f}" height="16" fill="{colors[j]}"/>'
                   f'<text x="914" y="{top+14}" text-anchor="end">{count}</text>')
svg.append('</g></svg>')
Path("coverage.svg").write_text("\n".join(svg) + "\n", encoding="utf-8")
