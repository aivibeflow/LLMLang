"""Recompute guest coverage, timings and executable identity comparisons."""
import argparse
import json
from pathlib import Path

MODES = ("aot_O0", "aot_O3", "orc_O3")


def validate(rows):
    stable = ("baseline", "case_sha256", "reference_sha256", "tool_hashes", "common_driver_sha256",
              "guest_loader_sha256", "qemu_version", "emulated_abi", "guest_llvm_sha256")
    assert all(all(row[k] == rows[0][k] for k in stable) for row in rows)
    assert rows[0]["emulated_abi"] == "aarch64-unknown-linux-gnu"
    result = {}
    for mode in MODES:
        runtime = [row["runtimes"][mode] for row in rows]
        deps = runtime[0]["dependencies"]
        assert all(row["dependencies"] == deps for row in runtime)
        assert deps["libc.so.6"] and (("libLLVM.so.19.1" in deps) == (mode == "orc_O3"))
        runs = [row["samples"][mode] for row in rows]
        for run in runs:
            assert run["retained_reference_cases"] == 4596 and run["reversed_effect_mismatches"] == 3661
            assert run["warm_checksum"] == 82724185366951500 and run["timed_checksum"] == 165448370733903000
            assert ("materialization_ns" in run) == (mode == "orc_O3")
        result[mode] = {
            "distinct_elf_identities": len({row["binary_sha256"] for row in runtime}),
            "runtime_dependencies": len(deps),
            "sample_elapsed_ns": [r["warm_elapsed_ns"] for r in runs],
            "orc_materialization_ns": [r["materialization_ns"] for r in runs if "materialization_ns" in r],
        }
    return result


def plot(data):
    """Render the two emulated durations for each mode on a common scale."""
    xml = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 690 201" width="690" height="201">',
           '<title>AArch64 emulated warm-loop elapsed milliseconds</title>',
           '<rect width="690" height="201" fill="white"/>',
           '<g font-family="sans-serif" font-size="14" fill="#172b41">']
    for i, name in enumerate(MODES):
        y = 32 + 44 * i
        a, b = [t / 1000000 for t in data[name]["sample_elapsed_ns"]]
        x1, x2 = 150 + 0.8 * a, 150 + 0.8 * b
        xml.extend([f'<text x="12" y="{y+4}">{name}</text>',
                    f'<line x1="150" y1="{y-5}" x2="{x1:.2f}" y2="{y-5}" stroke="#234262" stroke-width="6"/>',
                    f'<line x1="150" y1="{y+5}" x2="{x2:.2f}" y2="{y+5}" stroke="#a03a27" stroke-width="6"/>',
                    f'<text x="{max(x1,x2)+7:.2f}" y="{y+4}">{a:.0f}, {b:.0f} ms</text>'])
    xml.append('<text x="12" y="177">QEMU emulated warm-loop milliseconds. Blue is seed 37, red is seed 91.</text>')
    return "\n".join(xml + ["</g></svg>"]) + "\n"


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("ledger", nargs=4, type=Path)
    cli.add_argument("--chart", type=Path)
    args = cli.parse_args()
    rows = [json.loads(p.read_text()) for p in args.ledger]
    validate(rows)
    raw, normalized = validate(rows[:2]), validate(rows[2:])
    if args.chart:
        args.chart.write_text(plot(raw))
    print(json.dumps({"baseline": rows[0]["baseline"], "original": raw, "normalized": normalized,
                      "original_timed_calls": 27576000, "normalized_timed_calls": 27576000},
                     sort_keys=True, indent=2))
