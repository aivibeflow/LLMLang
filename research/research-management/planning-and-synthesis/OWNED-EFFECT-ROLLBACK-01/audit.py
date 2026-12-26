"""Recompute raw fault observations and render an exact count chart."""

import argparse
from hashlib import sha256
import json
from pathlib import Path

CONTROLS = (("c2_omit_release_event", "C2 omission of release event"),
            ("c4_omit_release_event", "C4 omission of release event"),
            ("c4_discard_failed_owner", "C4 discarded owner on failure"))


def audit(path):
    """Independently recover the relevant field distinctions from raw output."""
    data = path.read_bytes()
    rows = [json.loads(line) for line in data.splitlines()]
    receipt = json.loads(path.with_name("evidence.json").read_text())
    assert len(rows) == len({tuple(row["input"]) for row in rows}) == 784
    assert sha256(data).hexdigest() == receipt["raw_sha256"]
    for profile, result in receipt["outcomes"].items():
        actual = [row[profile] for row in rows]
        canonical = json.dumps(actual, separators=(",", ":")).encode()
        assert sha256(canonical).hexdigest() == result["trace_sha256"]
        restricted = [row for row in rows if row[profile] != row["independent"]]
        assert len(restricted) == result["mismatches"]
        for row in restricted:
            observed, expected = row[profile], row["independent"]
            if "omit_release" in profile:
                assert row["input"][2] and observed == expected[:-1] and expected[-1] in (50, 51)
            else:
                assert row["input"][2] and not row["input"][5] and observed[4] == 0 and expected[4] == 1
                assert observed[:4] + observed[5:] == expected[:4] + expected[5:]
    for row in rows:
        assert row["c2_native_owned_state"] == row["c4_resuming_handler"] == row["independent"]
        assert row["c2_omit_release_event"] == row["c4_omit_release_event"]
    return receipt


def chart(outcomes):
    """Chart the mismatch counts using the same scale for all controls."""
    parts = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 675 232" width="675" height="232" role="img" aria-labelledby="title desc">',
        '<title id="title">Mismatches under the full rollback observation</title>',
        '<desc id="desc">Both event omissions change 392 rows. The failed-owner omission changes 196 rows.</desc>',
        '<rect width="675" height="232" fill="#fff"/>',
        '<g font-family="sans-serif" font-size="14" fill="#172838">',
        '<text x="19" y="28" font-size="18" font-weight="bold">Rows distinguished by the full observation</text>',
        '<text x="19" y="50">Each control receives the same 784 inputs.</text>',
    ]
    for tick in (0, 196, 392, 588, 784):
        x = 267 + 360 * tick / 784
        parts.append(f'<line x1="{x:g}" y1="66" x2="{x:g}" y2="188" stroke="#d3dce4"/>')
        parts.append(f'<text x="{x:g}" y="210" text-anchor="middle">{tick}</text>')
    for index, (profile, label) in enumerate(CONTROLS):
        y = 75 + 38 * index
        count = outcomes[profile]["mismatches"]
        width = 360 * count / 784
        parts.append(f'<text x="19" y="{y+15}">{label}</text>')
        parts.append(f'<rect x="267" y="{y}" width="{width:g}" height="20" fill="#265e82"/>')
        parts.append(f'<text x="{277 + width:g}" y="{y+15}">{count}</text>')
    return "\n".join([*parts, "</g>", "</svg>"]) + "\n"


def main():
    """Check observation rows and optionally regenerate their plot."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observations", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    results = audit(args.observations)
    if args.chart:
        args.chart.write_text(chart(results["outcomes"]))
    print(f'{results["cases"]} inputs and {results["checked_observations"]} executed observation rows audited')


if __name__ == "__main__":
    main()
