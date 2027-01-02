"""Draw reproducible figures from the exact packet tokenization ledger."""

import argparse
from io import BytesIO
import json
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

HERE = Path(__file__).resolve().parent
ENCODINGS = ("cl100k_base", "o200k_base")
SCOPES = ("full", "mandatory", "incomplete", "recovered")


def main():
    """Show all paired public deltas and the four view costs on pinned contexts."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=HERE / "tokens.svg")
    args = parser.parse_args()
    ledger = json.loads((HERE / "evidence.json").read_text())
    matplotlib.rcParams.update({"svg.hashsalt": "llmlang-context-tokenization-01", "svg.fonttype": "none",
                                "font.family": "DejaVu Sans", "font.size": 10})
    figure, (paired, contexts) = plt.subplots(1, 2, figsize=(11, 4.6), layout="constrained")
    public = [row for row in ledger["packets"] if row["family"] == "public_packet"]
    for index, (encoding, marker) in enumerate(zip(ENCODINGS, ("o", "x"), strict=True)):
        delta = sorted(row["profiles"]["literal_text"]["tokens"][encoding] -
                       row["profiles"]["compact_json"]["tokens"][encoding] for row in public)
        ranks = list(range(1, len(public) + 1))
        paired.plot(ranks, delta, label=encoding, marker=marker, markevery=(index, 8), markersize=4,
                    linestyle="-" if index == 0 else "--", linewidth=1.4)
    paired.set(title="Public assignment packets (n=73)", xlabel="Packet rank by paired difference, per tokenizer",
               ylabel="Literal text minus compact JSON (tokens)")
    paired.legend()
    for index, (profile, label, marker) in enumerate((
        ("pretty_json", "Pretty JSON", "s"), ("compact_json", "Compact JSON", "o"), ("literal_text", "Literal text", "^"),
    )):
        x = [position + (index - 1) * 0.19 for position in range(len(SCOPES))]
        rows = [ledger["summary"][f"pinned_context/{scope}/o200k_base"]["token_counts"][profile] for scope in SCOPES]
        med = [row["median"] for row in rows]
        limits = [[row["median"] - row["min"] for row in rows], [row["max"] - row["median"] for row in rows]]
        contexts.errorbar(x, med, yerr=limits, label=label, fmt=marker, capsize=2, markersize=5)
    contexts.set(title="Pinned contexts, o200k_base (n=4 per view)", ylabel="Tokens, median and full range")
    contexts.set_xticks(range(len(SCOPES)), ("Full", "Required", "Incomplete", "Recovered"))
    contexts.legend()
    for axes in (paired, contexts):
        axes.grid(axis="y", alpha=0.25)
        axes.spines[["right", "top"]].set_visible(False)
    svg = BytesIO()
    figure.savefig(svg, format="svg", metadata={"Date": None, "Title": "Token costs by context rendering"})
    args.output.write_bytes(b"\n".join(line.rstrip() for line in svg.getvalue().splitlines()) + b"\n")


if __name__ == "__main__":
    main()
