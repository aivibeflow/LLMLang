"""Independently audit archived settlement phases and render byte observations."""

import argparse
import json
from pathlib import Path


def audit(path):
    """Recompute the exact observations and separate only raw run identities."""
    receipt = json.loads(path.read_text())
    build = receipt["build"]
    assert build["snapshot"] == build["built_snapshot"] == build["reimport_snapshot"]
    artifact = {name: build.pop(name) for name in (
        "snapshot", "built_snapshot", "reimport_snapshot", "builtin_snapshot", "artifact")}
    assert build["verify_status"] == "ASSUMPTIONS_RECORDED" and build["build_status"] == "unchecked"
    summary = {}
    for label, record in receipt["cases"].items():
        raw = record["observed"]
        by_phase = {}
        events = raw.pop("events")
        for phase, raw_identity in events:
            by_phase.setdefault(phase, []).append(raw_identity)
        assert len(set(by_phase[2] + by_phase[7])) == 1
        caller = by_phase[0][0]
        assert caller not in by_phase[2]
        assert all({caller} == set(ids) for phase, ids in by_phase.items() if phase not in (2, 7))
        event_kinds = [phase for phase, _ in events]
        assert event_kinds.index(2) < event_kinds.index(4) < event_kinds.index(6)
        assert event_kinds.index(6) < event_kinds.index(7) < event_kinds.index(9) < event_kinds.index(10)
        assert by_phase[3] == [caller, caller] and raw["competition"] == [[3, 0, 0, 0]] * 2
        acknowledged = bool(raw["ack"])
        copied_frame = raw["worker_word"].to_bytes(4, "little")
        copied, removed = raw["copied"], raw["dequeued"]
        assert copied_frame[0] == copied and copied_frame[1:1+copied] == b"ABCDEFG"[:copied]
        delivered = 0 if raw["task_terminal"] == -1 else raw["task_terminal"] & 255
        assert raw["task_terminal"] == raw["delivered"] and (8 in by_phase) == (delivered > 0)
        assert acknowledged == (delivered == 0)
        held, charged, available = raw["final_credit"]
        assert held == (3 if acknowledged else 0)
        assert charged == delivered and held + charged + available == 5
        assert raw["reads"] == 1
        start, finish = raw.pop("cpu_ns")
        assert finish > start >= 0
        raw["event_kinds"] = event_kinds
        summary[label] = {"cancelled": acknowledged, "dequeued_bytes": removed, "copied_bytes": copied,
                          "delivered_bytes": delivered, "retained_hold": held, "confirmed_spend": charged,
                          "available": available, "delegate_cpu_ns": finish - start}
    return receipt, summary, artifact


def draw(summary):
    """Show the three byte boundaries for each actual case using one common scale."""
    paths = [
        '<svg xmlns="http://www.w3.org/2000/svg" width="745" height="430" viewBox="0 0 745 430" role="img" aria-labelledby="title desc">',
        '<title id="title">Delegated bytes across four ordinary task cases</title>',
        '<desc id="desc">Datagrams dequeue two or seven bytes, copy two or three bytes and deliver those bytes only when the ordinary task resumes.</desc>',
        '<rect width="745" height="430" fill="#fff"/>',
        '<g fill="#142b3c" font-family="sans-serif" font-size="14">',
        '<text x="20" y="27" font-size="18" font-weight="bold">Datagram bytes removed, copied and delivered</text>',
        '<text x="20" y="50">The worker executes one receive per case. Both replays agree.</text>',
    ]
    for tick in range(8):
        x = 261 + 59 * tick
        paths.append(f'<line x1="{x}" x2="{x}" y1="65" y2="394" stroke="#c9d5df"/>')
        paths.append(f'<text x="{x}" y="413" text-anchor="middle">{tick}</text>')
    for index, row in enumerate(summary.values()):
        y = 71 + 80 * index
        outcome = "cancelled" if row["cancelled"] else "ordinary return"
        paths.append(f'<text x="20" y="{y+14}" font-weight="bold">{row["dequeued_bytes"]} bytes · {outcome}</text>')
        for lane, (label, key) in enumerate((("Dequeued", "dequeued_bytes"), ("Copied", "copied_bytes"),
                                            ("Delivered", "delivered_bytes"))):
            line = y + 22 * lane
            value = row[key]
            paths.append(f'<text x="180" y="{line+14}">{label}</text>')
            paths.append(f'<rect x="261" y="{line}" width="{59*value}" height="17" fill="#276b89"/>')
            paths.append(f'<text x="{269+59*value}" y="{line+14}">{value}</text>')
    return "\n".join([*paths, "</g>", "</svg>"]) + "\n"


def main():
    """Compare stable boundaries and preserve exact per-run timing observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    first, summary, original = audit(args.first)
    second, replay, repeated = audit(args.second)
    assert first == second
    cores = {}
    for mode, row in summary.items():
        deltas = [row.pop("delegate_cpu_ns"), replay[mode].pop("delegate_cpu_ns")]
        cores[mode] = {"samples": deltas, "minimum": min(deltas), "maximum": max(deltas)}
    assert summary == replay
    if args.chart:
        args.chart.write_text(draw(summary))
    print(json.dumps({"cases_per_replay": len(summary), "stable": summary, "delegate_cpu_ns": cores,
                      "replay_builds": [original, repeated]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
