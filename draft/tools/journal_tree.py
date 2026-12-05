#!/usr/bin/env python3
"""Print a nested timing tree for an LLMLang integration timing journal.

Timing journals are written by ``draft/build/server/run_timing.py`` as JSONL
records of ``{category, step, start_ns, elapsed_ns, status}``. Records use the
system-wide monotonic clock, so the interval of a nested measurement is fully
contained in the interval of its parent (a scenario contains MCP operations,
which contain solver, compiler, and backend-detail stages). This tool rebuilds
that containment forest, aggregates siblings that share the same
category/step, and prints the tree with inclusive times and each node's share
of its parent.

Usage::

    python3 draft/tools/journal_tree.py JOURNAL.jsonl [--min-seconds S]
        [--max-depth N] [--max-children N]

Example::

    python3 draft/tools/journal_tree.py \\
        draft/build/server/target/timings/mcp-e2e-20261205T170727Z-gxzhtcsb.jsonl \\
        --min-seconds 1.0
"""

import argparse
import json
import sys
from collections import defaultdict


SKIPPED_CATEGORIES = ("start", "summary", "suite")


def load(path):
    """Read timing records from a journal.

    ``path`` is a JSONL file written by run_timing.py. Returns a list of
    ``{name, start, end}`` intervals sorted by start, then by decreasing
    duration, so containment rebuild is deterministic. Journal bookkeeping
    records (``start``, ``summary``, ``suite``) are skipped.
    """
    rows = []
    with open(path) as stream:
        for line in stream:
            record = json.loads(line)
            if record["category"] in SKIPPED_CATEGORIES:
                continue
            rows.append({
                "name": f"{record['category']}/{record['step']}",
                "start": record["start_ns"],
                "end": record["start_ns"] + record["elapsed_ns"],
            })
    rows.sort(key=lambda row: (row["start"], -row["end"]))
    return rows


def forest(rows):
    """Group intervals into a containment forest.

    ``rows`` are sorted intervals from load(). Each interval becomes a child
    of the innermost previously seen interval that still encloses it; a
    non-enclosed interval starts a new root. Returns the list of root
    intervals; every node carries a ``children`` list.
    """
    roots, stack = [], []
    for row in rows:
        row.setdefault("children", [])
        while stack and stack[-1]["end"] < row["end"]:
            stack.pop()
        target = stack[-1]["children"] if stack else roots
        target.append(row)
        stack.append(row)
    return roots


def aggregate(nodes):
    """Merge sibling intervals that share the same category/step.

    Returns nodes sorted by decreasing total time; each node reports the
    call ``count``, the summed ``total`` nanoseconds, and the recursively
    aggregated ``children``.
    """
    merged = {}
    for node in nodes:
        entry = merged.get(node["name"])
        if entry is None:
            entry = {"name": node["name"], "count": 0, "total": 0,
                     "children": []}
            merged[node["name"]] = entry
        entry["count"] += 1
        entry["total"] += node["end"] - node["start"]
        entry["children"].extend(node["children"])
    result = sorted(merged.values(), key=lambda node: -node["total"])
    for entry in result:
        entry["children"] = aggregate(entry["children"])
    return result


def render(nodes, parent_total, depth, options, out):
    """Append tree lines for ``nodes`` to ``out``.

    Nodes below ``options.min_seconds`` or deeper than ``options.max_depth``
    are skipped. At most ``options.max_children`` entries are printed per
    level, with the remainder summarized on one line. Percentages are shares
    of ``parent_total``.
    """
    shown = 0
    for node in nodes:
        seconds = node["total"] / 1e9
        if seconds < options.min_seconds or depth > options.max_depth:
            continue
        share = 100.0 * node["total"] / parent_total if parent_total else 0.0
        label = node["name"]
        if node["count"] > 1:
            label = f"{label}  x{node['count']}"
        out.append(f"{'  ' * depth}{seconds:9.2f}s  {share:5.1f}%  {label}")
        shown += 1
        render(node["children"], node["total"], depth + 1, options, out)
        if options.max_children and shown >= options.max_children \
                and len(nodes) > shown:
            rest = nodes[shown:]
            rest_seconds = sum(node["total"] for node in rest) / 1e9
            out.append(f"{'  ' * depth}      ...  +{len(rest)} more steps, "
                       f"{rest_seconds:.2f}s")
            break


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("journal", help="path to a run_timing.py JSONL journal")
    parser.add_argument("--min-seconds", type=float, default=1.0,
                        help="skip nodes below this inclusive time (default 1.0)")
    parser.add_argument("--max-depth", type=int, default=12,
                        help="stop descending below this depth (default 12)")
    parser.add_argument("--max-children", type=int, default=0,
                        help="print at most this many entries per level "
                             "(0 keeps all, default 0)")
    options = parser.parse_args(argv)
    rows = load(options.journal)
    tree = aggregate(forest(rows))
    suite_total = sum(node["total"] for node in tree)
    out = [f"journal: {options.journal}",
           f"total measured: {suite_total / 1e9:.1f}s", ""]
    render(tree, suite_total, 0, options, out)
    print("\n".join(out))
    return 0


if __name__ == "__main__":
    sys.exit(main())
