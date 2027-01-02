"""Recompute independent named models, admission counts and elapsed ranges."""

import argparse
from collections import Counter
import json
from pathlib import Path


def assess(row):
    """Verify named witnesses and exact SQLite state around the race."""
    serial = row["serial"]
    warm, parallel, race = row["warm"], row["parallel"], row["race_receipts"]
    current = row["current_isolated"]
    grant, audit = {"requestGranted": True, "auditWritten": False}, {"requestGranted": False, "auditWritten": True}
    assert serial["grant"]["source_witness"] == serial["grant-recheck"]["source_witness"] == grant
    assert serial["audit"]["source_witness"] == current["source_witness"] == audit
    assert len({entry["stdout"] for entry in (*serial.values(), current)}) == 1
    assert all(parallel[key] == serial[key] for key in ("grant", "audit"))
    for name in serial:
        assert warm[name] == ["published", serial[name]]
    assert race["grant"] == ["stale_revision", serial["grant"]]
    assert race["audit"] == ["published", serial["audit"]]
    before, after, now = (row["race_snapshots"][key] for key in ("before", "after", "current"))
    assert before["publications"] == []
    assert after["publications"] == [["audit", 1, after["head"][0][2], serial["audit"]]]
    assert now["publications"] == after["publications"] + [["grant", 2, now["head"][1][2], current]]
    assert {name: epoch for name, epoch, _ in now["head"]} == {"grant": 2, "grant-recheck": 1, "audit": 1}
    assert before["raw"] == after["raw"] == now["raw"] == [[row["cache_key"], serial["grant"]["payload_sha256"]]]
    outcomes = row["controls"]
    assert Counter(outcomes.values()) == {
        "miss": 1, "receipt_binding_mismatch": 2, "false_source_counterexample": 1}
    assert row["solver_calls"] == {"serial": 3, "parallel": 2, "warm": 0, "race": 2, "current_isolated": 1}
    return {"solver_calls": sum(row["solver_calls"].values()), "warm_revalidations": len(warm),
            "parallel_matches": len(parallel), "stale_refusals": 1, "committed_current": len(now["publications"]),
            "detached_refusals_or_misses": len(outcomes)}


def chart(summary):
    """Draw the observed two-point elapsed range for each solver and phase."""
    cells = [(engine, phase, times) for engine, phases in summary["timing_ns"].items()
             for phase, times in phases.items()]
    max_ns = max(max(values) for _, _, values in cells)
    x0, width, scale = 250, 810, 470 / max_ns
    data = [f'<svg xmlns="http://www.w3.org/2000/svg" role="img" viewBox="0 0 {width} 370">',
            '<title>SMT phase elapsed time</title>',
            '<desc>Each row shows two local elapsed observations and their range in milliseconds.</desc>',
            f'<rect width="{width}" height="370" fill="white"/>',
            '<g font-family="sans-serif" font-size="12" fill="#222">',
            '<text x="20" y="25" font-size="17">Detached SMT fixture phase time</text>',
            '<text x="20" y="46">Two observed repetitions per solver and phase, elapsed milliseconds</text>']
    for index, (engine, phase, samples) in enumerate(cells):
        y = 67 + index * 27
        lo = x0 + min(samples) * scale
        hi = x0 + max(samples) * scale
        title = engine + " / " + phase.removesuffix("_ns").replace("_", " ")
        data += [f'<text x="20" y="{y+5}">{title}</text>',
                 f'<path d="M {lo:.2f},{y} H {hi:.2f}" stroke="#1f5080" stroke-width="3"/>',
                 f'<circle cx="{lo:.2f}" cy="{y}" r="4" fill="#1f5080"/>',
                 f'<circle cx="{hi:.2f}" cy="{y}" r="4" fill="#1f5080"/>',
                 f'<text x="{hi+8:.2f}" y="{y+4}">{max(samples)/1e6:.1f}</text>']
    for ms in range(0, max_ns // 1_000_000 + 1, 10):
        x = x0 + ms * 1_000_000 * scale
        data += [f'<path d="M {x:.2f},322 v 5" stroke="#555"/>',
                 f'<text x="{x:.2f}" y="341" text-anchor="middle">{ms}</text>']
    data += ['</g>', '</svg>']
    return "\n".join(data) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("timing", nargs=2, type=Path)
    parser.add_argument("--svg", type=Path)
    args = parser.parse_args()
    raw = json.loads(args.evidence.read_bytes())["engines"]
    timings = [json.loads(path.read_bytes()) for path in args.timing]
    assert set(raw) == {"z3", "cvc5"}
    assert raw["z3"]["cache_key"] != raw["cvc5"]["cache_key"]
    assert raw["z3"]["exact_wire"] == raw["cvc5"]["exact_wire"]
    assert all(run["clock"] == "perf_counter_ns" for run in timings)
    summary = {"per_engine_per_seed": {engine: assess(row) for engine, row in raw.items()},
               "timing_ns": {engine: {phase: [run["phases"][engine][phase] for run in timings]
                                       for phase in timings[0]["phases"][engine]} for engine in raw}}
    assert all(type(t) is int and t > 0 for timings in summary["timing_ns"].values()
               for samples in timings.values() for t in samples)
    if args.svg:
        args.svg.write_text(chart(summary))
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
