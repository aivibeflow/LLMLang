"""Independently compare the observations to a binary64 integer oracle."""
import argparse
import hashlib
import json
from pathlib import Path

ARCHES = {"x86_64": "Advanced Micro Devices X86-64", "aarch64": "AArch64", "riscv64": "RISC-V"}
LEVELS = ("O0", "O2")
SEEDS = (37, 91)


def rounded_bits(negative, mode):
    # The lower magnitude is exactly 1 and its significand has an even low bit.
    # Both exact results are halfway to the next larger magnitude.
    unit = 0x3FF0000000000000 | (negative << 63)
    outward_rounding = 2 if negative else 1
    return unit + int(mode == outward_rounding)


def verify(path):
    source = Path(__file__).resolve().parent
    receipt = json.loads((path / "receipts.json").read_text())
    for name, expected in receipt["files"].items():
        assert hashlib.sha256((source / name).read_bytes()).hexdigest() == expected, name
    result = {}
    corresponding_rows = {}
    for arch, machine in ARCHES.items():
        for opt in LEVELS:
            cell = receipt["profiles"][arch]["cells"][opt]
            assert cell["machine"] == machine, cell
            ir = path / f"{arch}-{opt}.ll"
            assert hashlib.sha256(ir.read_bytes()).hexdigest() == cell["ir_sha256"], ir
            assert 'metadata !"round.dynamic", metadata !"fpexcept.strict"' in ir.read_text(), ir
            for seed in SEEDS:
                raw = path / f"{arch}-{opt}-{seed}.txt"
                content = raw.read_bytes()
                assert hashlib.sha256(content).hexdigest() == cell["raw_sha256"][str(seed)], raw
                name = raw.name
                rows = {}
                for line in content.decode("ascii").splitlines():
                    columns = line.split()
                    assert len(columns) == 11, (name, line)
                    key, *rest = [int(value, 16 if index in (5, 9) else 10)
                                  for index, value in enumerate(columns)]
                    assert 0 <= key < 192 and key not in rows, (name, key)
                    rows[key] = tuple(rest)
                assert len(rows) == 192, name

                for key, actual in rows.items():
                    policy, case = divmod(key, 64)
                    negative = case >= 32
                    initial = 2 if case & 16 else 0
                    outer = case & 3
                    inner = (case >> 2) & 3
                    restored_mask = (initial, initial | 16, 16)[policy]
                    expected = (initial, 0, outer, inner, rounded_bits(negative, inner),
                                16, outer, restored_mask, rounded_bits(negative, outer),
                                restored_mask | 16)
                    assert actual == expected, (name, key, actual, expected)
                    assert corresponding_rows.setdefault(key, actual) == actual, (name, key)

                controls = [(rows[case], rows[case + 64], rows[case + 128]) for case in range(64)]
                stats = {
                    "normal_rows": 128,
                    "control_rows": 64,
                    "control_round_and_bits_match_discard": sum(
                        (normal[4], normal[6], normal[8]) == (control[4], control[6], control[8])
                        for normal, _, control in controls
                    ),
                    "control_immediate_flags_differ_from_discard": sum(
                        normal[7] != control[7] for normal, _, control in controls
                    ),
                    "control_post_sentinel_flags_differ_from_discard": sum(
                        normal[9] != control[9] for normal, _, control in controls
                    ),
                    "control_immediate_flags_differ_from_merge": sum(
                        merge[7] != control[7] for _, merge, control in controls
                    ),
                }
                assert tuple(stats.values()) == (128, 64, 64, 64, 32, 32), (name, stats)
                result[f"{arch}/{opt}/{seed}"] = stats
    return result


def chart(summary):
    rows = [
        ("Matching inner and outer result bits and modes", "control_round_and_bits_match_discard"),
        ("Different flags immediately after close", "control_immediate_flags_differ_from_discard"),
        ("Different flags after outer sentinel", "control_post_sentinel_flags_differ_from_discard"),
    ]
    maximum = sum(stats["control_rows"] for stats in summary.values())
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" width="760" height="240"'
           ' viewBox="0 0 760 240" role="img" aria-labelledby="title">',
           '<title id="title">Round-only restore compared with full discard</title>',
           '<rect width="760" height="240" fill="#fff"/>',
           '<g font-family="sans-serif" font-size="15" fill="#172033">',
           '<text x="20" y="30" font-size="19">Round-only restore compared with full discard</text>']
    for index, (label, key) in enumerate(rows):
        value = sum(stats[key] for stats in summary.values())
        y = 64 + 49 * index
        width = (value * 500) // maximum
        svg.extend([
            f'<text x="20" y="{y}">{label}</text>',
            f'<rect x="20" y="{y + 8}" width="500" height="16" fill="#e4ebf3"/>',
            f'<rect x="20" y="{y + 8}" width="{width}" height="16" fill="#215582"/>',
            f'<text x="536" y="{y + 21}">{value} / {maximum} rows</text>',
        ])
    svg.extend([
        '<text x="20" y="221">Six target and optimization cells, two case orderings per cell.</text>',
        '</g></svg>',
    ])
    return "\n".join(svg) + "\n"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("captured", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    summary = verify(args.captured)
    if args.chart:
        args.chart.write_text(chart(summary))
    print(json.dumps(summary, indent=2, sort_keys=True))
