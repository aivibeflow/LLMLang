"""Audit raw observations and reproduce the per-profile control chart."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path


def audit(observations, evidence):
    """Compare each mutant with its own preserving row and reconstruct scope counts."""
    data = observations.read_bytes()
    assert sha256(data).hexdigest() == evidence["raw_observations"]["sha256"]
    reports = {}
    across = {}
    for line in data.splitlines():
        row = json.loads(line)
        across.setdefault(row.pop("profile"), []).append(row)
    common = None
    for profile, rows in across.items():
        primary = {}
        alternate = {}
        assert len(rows) == 80
        expected_hash = sha256(json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        assert expected_hash == evidence["profiles"][profile]["trace_sha256"]
        for row in rows:
            phase, mask, write_failed, mutation = row["input"]
            assert row["remaining_after_retry"] == 0
            (alternate if mutation else primary)[(phase, mask, write_failed)] = row
        assert len(primary) == len(alternate) == 40
        counts = Counter()
        for case, normal in primary.items():
            mutant = alternate[case]
            phase, mask, _ = case
            normal_events = normal["events"]
            attempted = [owner for kind, owner, _, _ in normal_events if kind == 5]
            assert attempted == {1: [], 2: [1]}.get(phase, [2, 1])
            assert [event[1] for event in normal_events if event[0] == 6] == [
                item[0] for item in normal["retained"]]
            variants = [key for key in ("primary", "cleanup", "retained", "events") if normal[key] != mutant[key]]
            skipped = phase in (0, 3, 4) and mask >= 2
            assert bool(variants) == skipped
            if skipped:
                assert variants == (["retained", "events"] if mask == 2 else ["cleanup", "events"])
                assert [event[1] for event in mutant["events"] if event[0] == 5] == [2]
            counts["preserving_success"] += normal["primary"] == 0
            counts["preserving_cancelled"] += normal["primary"] == 1
            counts["preserving_write_failure"] += normal["primary"] == 2
            counts["control_differences"] += bool(variants)
            counts["same_primary_and_cleanup"] += variants == ["retained", "events"]
        assert dict(counts) == {"preserving_success": 8, "preserving_cancelled": 20,
                                "preserving_write_failure": 12, "control_differences": 12,
                                "same_primary_and_cleanup": 6}
        reports[profile] = {"observations": len(rows), **counts}
        if common is None:
            common = rows
        else:
            assert rows == common
    assert set(across) == set(evidence["profiles"])
    return reports


def chart(summary):
    """Render all control cases and the part hidden from scalar observation."""
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="710" height="276" viewBox="0 0 710 276" role="img" aria-labelledby="title desc">',
        '<title id="title">Skipped outer cleanup mismatches across hosted profiles</title>',
        '<desc id="desc">Each profile has 12 mismatches out of 40, of which six preserve the primary and cleanup scalars.</desc>',
        '<rect width="710" height="276" fill="#fff"/>',
        '<g fill="#18304a" font-family="sans-serif" font-size="14">',
        '<text x="16" y="27" font-size="18" font-weight="bold">Skipped outer cleanup mismatches</text>',
        '<text x="16" y="49">All affected rows, with scalar-preserving rows marked inside each bar</text>',
    ]
    for i, label in enumerate(("native-O0", "native-O2", "wasm-O0", "wasm-O2")):
        y = 72 + 38 * i
        row = summary[label]
        full = row["control_differences"]
        scalar = row["same_primary_and_cleanup"]
        parts.append(f'<text x="16" y="{y+14}">{label}</text>')
        parts.append(f'<rect x="122" y="{y}" width="{full*13}" height="20" fill="#275a7c"/>')
        parts.append(f'<rect x="122" y="{y+5}" width="{scalar*13}" height="9" fill="#fff" stroke="#102a45"/>')
        parts.append(f'<text x="{132+full*13}" y="{y+14}">{full} affected · {scalar} identical scalar results</text>')
    parts.append('<text x="122" y="242">40 control cases per compiled profile</text>')
    return "\n".join([*parts, "</g>", "</svg>"]) + "\n"


def main():
    """Recalculate the machine-readable summary and optional chart."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observations", type=Path)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--chart", type=Path)
    opts = parser.parse_args()
    summary = audit(opts.observations, json.loads(opts.evidence.read_text()))
    if opts.chart:
        opts.chart.write_text(chart(summary))
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
