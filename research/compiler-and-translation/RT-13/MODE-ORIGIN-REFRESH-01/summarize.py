"""Recompute observed carrier and output counts and render a categorical chart."""

import argparse
from html import escape
import json
from pathlib import Path

LABELS = {"shared-llvm-debug-O0": "LLVM Debug AOT", "gcc-cpp-debug-Og": "GCC C++ Debug",
          "shared-llvm-release-O3": "LLVM Release AOT", "rust-release-O3": "Rust Release"}


def summarize(receipt):
    """Count changed exact output identities and verify observed source-site endpoints."""
    assert receipt["expected_positions"] == {"base": [2, 7], "edit": [2, 9]}
    source_edit = receipt["source"]["edit"]["canonicalBody"].splitlines()
    source_base = receipt["source"]["base"]["canonicalBody"].splitlines()
    assert source_edit[:6] + source_edit[8:] == source_base
    assert source_edit[7] == "" and source_edit[6].lstrip().startswith("#")
    compared = 0
    native = {}
    trace_ids = set()
    for mode in LABELS:
        row = receipt["aot"][mode]
        base, edit = (row["builds"][side] for side in ("base", "edit"))
        assert base["text"] == edit["text"] and [loc["pc"] for loc in base["locations"]] == [
            loc["pc"] for loc in edit["locations"]]
        assert [loc["origin"] for loc in base["locations"]] == row["stale_positions"] == [2, 7]
        assert [loc["origin"] for loc in edit["locations"]] == [2, 9]
        detached = "detached"
        changed = [item for item in ("object", "elf", detached) if base[item] != edit[item]]
        carrier = receipt["generated_carrier_diff"][mode]
        assert all(record["operation"] == "replace" for record in carrier)
        carrier_lines = sum(len(record["old_lines"]) for record in carrier)
        maps = row["reuse_with_refreshed_map"]
        map_rows = 0 if maps is None else maps["source_map_rows_replaced"]
        count = sum(build["observations"]["cases"] for build in (base, edit))
        trace_ids.update(build["observations"]["trace_sha256"] for build in (base, edit))
        assert count == 9192
        compared += count
        native[mode] = {"changed_identities": changed, "carrier_lines_replaced": carrier_lines,
                        "external_map_rows_replaced": map_rows, "common_text_bytes": edit["text"]["bytes"],
                        "elf_bytes": [base["elf"]["bytes"], edit["elf"]["bytes"]],
                        "detached_bytes": [None if build[detached] is None else build[detached]["sidecar"]["bytes"]
                                           for build in (base, edit)]}
    assert receipt["generated_carrier_diff"]["shared-llvm-debug-O0"] == receipt[
        "generated_carrier_diff"]["shared-llvm-release-O3"]
    unique_changed_carriers = sum(native[mode]["carrier_lines_replaced"] +
                                  native[mode]["external_map_rows_replaced"] for mode in LABELS
                                  if mode != "shared-llvm-release-O3")
    jit = receipt["jit"]
    for side in jit:
        for engine in ("orc", "cranelift"):
            kernel = jit[side][engine]
            assert kernel["cases"] == 4596
            compared += kernel["cases"]
            trace_ids.add(kernel["trace_sha256"])
    assert len(trace_ids) == 1 and compared == 55152
    assert jit["base"]["cranelift_outputs"] == jit["edit"]["cranelift_outputs"]
    assert jit["base"]["orc_input_sha256"] != jit["edit"]["orc_input_sha256"]
    return {"source_lines_inserted": 2, "unique_origin_carrier_replacements": unique_changed_carriers,
            "native": native, "checked_observations_per_replay": compared,
            "changed_aot_outputs": sum(len(row["changed_identities"]) for row in native.values()),
            "trace_sha256": trace_ids.pop()}


def chart(summary):
    """Render the count of changed final AOT artifacts; preserve explicit zero labels."""
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="620" height="274" viewBox="0 0 620 274" role="img" aria-labelledby="title desc">',
        '<title id="title">AOT artifact identities changed by a two-line source edit</title>',
        '<desc id="desc">LLVM Debug and GCC Debug two, LLVM Release three, Rust Release zero.</desc>',
        '<rect width="620" height="274" fill="#fff"/>',
        '<g font-family="sans-serif" font-size="14" fill="#192732">',
        '<text x="20" y="26" font-size="18" font-weight="bold">Changed AOT artifact identities</text>',
        '<text x="20" y="48">Object, executable and detached debug file · exact content hashes</text>',
    ]
    for step in range(4):
        x = 180 + 115 * step
        parts.append(f'<line x1="{x}" y1="63" x2="{x}" y2="229" stroke="#ced7de"/>')
        parts.append(f'<text x="{x}" y="250" text-anchor="middle">{step}</text>')
    for idx, (mode, label) in enumerate(LABELS.items()):
        y = 72 + 40 * idx
        changed = summary["native"][mode]["changed_identities"]
        count = len(changed)
        parts.append(f'<text x="20" y="{y + 15}">{escape(label)}</text>')
        parts.append(f'<rect x="180" y="{y}" width="{115 * count}" height="20" fill="#286988"/>')
        parts.append(f'<text x="{189 + 115 * count}" y="{y + 15}">{count}</text>')
    return "\n".join([*parts, "</g>", "</svg>"]) + "\n"


def main():
    """Write an auditable summary and reproducible SVG from the measured ledger."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    summary = summarize(json.loads(args.evidence.read_text()))
    if args.chart:
        args.chart.write_text(chart(summary))
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
