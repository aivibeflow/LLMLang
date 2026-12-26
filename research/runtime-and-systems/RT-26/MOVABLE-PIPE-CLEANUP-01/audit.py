"""Validate exact observed order, byte visibility and independent wait clock intervals."""
import argparse
from collections import defaultdict
import json
from pathlib import Path


def trace(observed, mode):
    events = observed["events"]
    expected = [0, 10, 15, 20, 21, 22,
                *([24, 24] if mode else [23, 13]),
                14, 25, 26, 27, 28, 29, 30, 36, 31, 35, 32, 33, 37, 34]
    actual = [row[0] for row in events]
    if mode and actual[7:9] == [14, 24]:
        actual[7:9] = [24, 14]
    assert actual == expected, actual
    times = [row[3] for row in events]
    assert times == sorted(times)
    ledger = defaultdict(list)
    for code, tid, value, wall, cpu in events:
        assert tid > 0 and wall > 0 and cpu > 0
        ledger[code].append((tid, value, wall, cpu))
    caller, = {ledger[code][0][0] for code in (0, 34)}
    origin, = {ledger[code][0][0] for code in (10, 26)}
    destination, = {ledger[code][0][0] for code in ((15, 14, 35) if mode else (15, 13, 14, 35))}
    before_waiter, = {ledger[code][0][0] for code in (20, 21, 22, 25)}
    after_waiter, = {ledger[code][0][0] for code in (27, 28, 29, 30, 31, 32, 33, 36, 37)}
    assert len({caller, origin, destination}) == 3
    assert not {before_waiter, after_waiter} & {origin, destination}
    queue_bytes = 0 if mode else 2
    value = -1 if mode else queue_bytes
    assert observed["mode"] == mode and observed["eof"] is True
    assert observed["pipe_payload"] == ("OK" if queue_bytes else "")
    assert ledger[20][0][1] == 0
    assert ledger[14][0][1] == ledger[25][0][1] == 10 * queue_bytes
    assert ledger[35][0][1] == ledger[34][0][1] == 10 * queue_bytes + 1
    assert ledger[27][0][1] == 23
    assert ledger[30][0][1] == (not mode)
    assert ledger[36][0][1] == ledger[37][0][1] == 0
    assert ledger[32][0][1] == value and ledger[33][0][1] == 1
    if mode:
        assert [row[1] for row in ledger[24]] == [0, 1]
    waits = {}
    for phase, start, stop in (("before_cleanup", 21, 22), ("while_cleaning", 28, 29)):
        first, last = ledger[start][0], ledger[stop][0]
        assert first[0] == last[0], (first, last)
        wall, cpu = last[2] - first[2], last[3] - first[3]
        assert 0 < cpu < wall and wall >= 8_000_000, (phase, wall, cpu)
        waits[phase] = {"monotonic_elapsed_ns": wall, "observer_cpu_ns": cpu}
    return {"buffered_bytes_while_open": queue_bytes, "terminal_value": None if mode else value,
            "late_cancel_acknowledged": not mode, "native_thread_count": len({row[1] for row in events}),
            "wait": waits, "sibling_value": 23}


def chart(rows):
    wall = [wait["monotonic_elapsed_ns"] for case in rows for wait in case["wait"].values()]
    cpu = [wait["observer_cpu_ns"] for case in rows for wait in case["wait"].values()]
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" width="790" height="170" viewBox="0 0 790 170"'
           ' role="img" aria-labelledby="title">',
           '<title id="title">Observed wait intervals on two clocks</title>',
           '<rect width="790" height="170" fill="white"/>',
           '<g font-family="sans-serif" fill="#132031" font-size="14">',
           '<text x="15" y="25" font-size="18">Elapsed time and observer CPU at timed completion waits</text>']
    for index, (name, values) in enumerate((("Elapsed", wall), ("Observer CPU", cpu))):
        x = 15 + 395 * index
        maximum = max(values)
        bound = (maximum + 999) // 1000 * 1000
        svg.extend([f'<text x="{x}" y="54">{name} (µs, independent axis)</text>',
                    f'<path d="M{x} 102h340" fill="none" stroke="#132031"/>',
                    f'<text x="{x}" y="124">0</text>',
                    f'<text x="{x + 300}" y="124">{bound // 1000}</text>'])
        for sample, value in enumerate(values):
            location = x + value * 340 / bound
            y = 69 + 8 * (sample % 4)
            svg.append(f'<circle cx="{location:.2f}" cy="{y}" r="3.1" fill="#275d89" opacity=".55"/>')
    svg.extend([f'<text x="15" y="151">{len(wall)} waits per axis across two optimization levels and two replay seeds.</text>',
                '</g></svg>'])
    return "\n".join(svg) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs=2)
    parser.add_argument("--chart", type=Path)
    args = parser.parse_args()
    rows = []
    identities = []
    for seed, path in zip((37, 91), args.raw, strict=True):
        payload = json.loads(path.read_text())
        ids = payload["identity"]
        identities.append({key: value for key, value in ids.items() if key not in ("snapshot", "builtin_snapshot")})
        assert set(payload["matrix"]) == {"O0", "O3"}
        for opt, cell in payload["matrix"].items():
            for mode in (0, 1):
                source = cell["cases"][str(mode)]
                assert source["exit"] == 0
                rows.append({"seed": seed, "optimization": opt, "early_cancel": bool(mode),
                             **trace(source["observed"], mode)})
    assert identities[0] == identities[1]
    elapsed = [sample["monotonic_elapsed_ns"] for row in rows for sample in row["wait"].values()]
    cpu = [sample["observer_cpu_ns"] for row in rows for sample in row["wait"].values()]
    summary = {"cases": rows, "wait_count": len(elapsed),
               "monotonic_elapsed_ns_minmax": [min(elapsed), max(elapsed)],
               "observer_cpu_ns_minmax": [min(cpu), max(cpu)]}
    if args.chart:
        args.chart.write_text(chart(rows))
    print(json.dumps(summary, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
