"""Summarize scoped retrieval and draw timed query and index-update results."""

import argparse
from collections import defaultdict
import io
import json
from pathlib import Path
from statistics import median

import matplotlib
matplotlib.use("Agg")
from matplotlib import pyplot as plt


def summarize(data):
    """Aggregate compatible-pair recall and false unique decisions per context."""
    metrics = defaultdict(lambda: {"found": 0, "total": 0, "false_unique": 0, "contexts": 0})
    query_ns = defaultdict(list)
    update_ns = defaultdict(list)
    for catalog in data["runs"]:
        size = catalog["size"]
        query = catalog["queries"]
        for key, row in query.items():
            family, wording, channel, cutoff = key.split("/")
            exact = query[f"{family}/{wording}/exact/0"]
            if channel == "exact" or cutoff == "3":
                query_ns[(size, channel)].extend(row["samples_ns"])
            if channel == "exact":
                continue
            section = metrics[(size, channel, cutoff)]
            section["found"] += len(row["compatible"])
            section["total"] += len(exact["compatible"])
            section["false_unique"] += row["status"] == "bound" and exact["status"] != "bound"
            section["contexts"] += 1
        for pair in catalog["updates"]:
            for method, row in pair.items():
                update_ns[(size, method)].append(row["ns"])
    return metrics, query_ns, update_ns


def plot(sizes, query_ns, update_ns, output):
    """Use the recorded samples to draw medians and observed ranges."""
    fig, (queries, updates) = plt.subplots(1, 2, figsize=(10.7, 4.4), layout="constrained")
    panels = (
        (queries, query_ns, ("exact", "structured", "text", "union"), "Query and exact scope check", "ms per query"),
        (updates, update_ns, ("full", "delta"), "Index update and projection validation", "ms per update"),
    )
    for axes, groups, categories, title, units in panels:
        for position, category in enumerate(categories):
            sampled = [groups[(size, category)] for size in sizes]
            values = [median(group) / 1e6 for group in sampled]
            errors = [[(median(group) - min(group)) / 1e6 for group in sampled],
                      [(max(group) - median(group)) / 1e6 for group in sampled]]
            x = [i + (position - (len(categories) - 1) / 2) * 0.12 for i in range(len(sizes))]
            axes.errorbar(x, values, yerr=errors, fmt=("o", "s", "^", "D")[position],
                          capsize=3, label=category.title())
        axes.set(xticks=range(len(sizes)), xticklabels=sizes, yscale="log",
                 xlabel="Catalog rows per tenant", ylabel=units, title=title)
        axes.grid(axis="y", alpha=0.25)
        axes.legend(loc="upper left")
    svg = io.StringIO()
    with matplotlib.rc_context({"svg.hashsalt": "rt35-local-scale-01"}):
        fig.savefig(svg, format="svg", metadata={"Date": None})
    output.write_text("\n".join(line.rstrip() for line in svg.getvalue().splitlines()) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    data = json.loads(args.evidence.read_bytes())
    metrics, queries, updates = summarize(data)
    for key, counts in sorted(metrics.items()):
        print(*key, counts)
    for phase, groups in (("query", queries), ("update", updates)):
        for key, values in sorted(groups.items()):
            print(phase, *key, len(values), *(round(statistic(values) / 1e6, 3)
                                              for statistic in (min, median, max)))
    plot(sorted({row["size"] for row in data["runs"]}), queries, updates, args.output)


if __name__ == "__main__":
    main()
