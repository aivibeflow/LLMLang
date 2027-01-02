"""Reconstruct owner roles, scoped memory and pipe disposition from native rows."""

import argparse
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path

OWNER_PAGES = {1: 3, 2: 2}
TOUCHED = {1: 1, 2: 2}


def one(items, name, owner):
    """Return a unique event with its declared logical owner."""
    matches = [row for row in items if row[:2] == [name, owner]]
    assert len(matches) == 1, (name, owner)
    return matches[0]


def check_case(name, case):
    """Reconstruct live capacity from events instead of trusting printed totals."""
    mode, guard_value = name.split("/")
    guard = guard_value == "1"
    opened = mode.startswith("open")
    rows = case["mapping_observations"]
    events = case["event_order"]
    initial = one(rows, "mapping_setup", 0)
    assert initial[5:] == [int(guard), 0, 0, 0, 0, 4096]
    source = one(rows, "mapping_a_origin", 1)[2]
    destination = one(rows, "mapping_reserved", 1)[2]
    controller = initial[2]
    assert len({source, destination, controller}) == 3
    assert [row[0] for row in rows] == [event for event in events if event.startswith("mapping_")]
    live = {}
    resident = {}
    peak_virtual = peak_guarded_span = peak_resident = 0
    samples = 0
    for event, owner, thread, start, end, pages, printed_held, resident_pages, rss, pss, size in rows:
        assert 0 <= start <= end
        if event == "mapping_reserved":
            assert owner not in live and pages == OWNER_PAGES[owner]
            live[owner] = pages
            assert resident_pages == rss == pss == 0
        if event in ("mapping_reserved", "mapping_touched", "mapping_cancellation_hold", "mapping_a_during_b"):
            samples += 1
            assert live[owner] == pages and size == pages * 4
            assert rss == pss == resident_pages * 4
            if event != "mapping_reserved":
                assert resident_pages == TOUCHED[owner]
            resident[owner] = resident_pages
        if event == "mapping_cap_refused":
            assert guard and owner == 2 and owner not in live and sum(live.values()) + pages > 4
            assert thread == source and not any((resident_pages, rss, pss, size))
        if event == "mapping_released":
            assert live.pop(owner) == pages
            del resident[owner]
            assert not any((resident_pages, rss, pss, size))
        if event in ("mapping_reserved", "mapping_touched", "mapping_released"):
            assert thread == ({1: destination, 2: source}[owner])
        assert printed_held == sum(live.values())
        peak_virtual = max(peak_virtual, sum(live.values()))
        peak_guarded_span = max(peak_guarded_span, sum(live.values()) + 2 * len(live))
        peak_resident = max(peak_resident, sum(resident.values()))
    assert not live and one(rows, "mapping_final", 0)[2] == controller
    assert one(rows, "mapping_cancellation_hold", 1)[2] == controller
    assert one(rows, "mapping_cancellation_hold", 1)[6] == 3
    if opened:
        if guard:
            one(rows, "mapping_cap_refused", 2)
        else:
            both = one(rows, "mapping_a_during_b", 1)
            assert both[2] == source and both[6] == 5
        assert (events.index("mapping_cap_refused" if guard else "mapping_a_during_b") <
                events.index("mapping_cancellation_hold")) == (mode == "open-before-ack")
    else:
        assert not any(row[1] == 2 for row in rows)
    logical = {row[0]: row[1] for row in case["pipe_observations"] if row[0] in {"a_read", "b_read"}}
    assert logical == ({"a_read": 2, "b_read": 3} if opened else {"a_read": 2})
    expected_peak = 5 if opened and not guard else 3
    assert (peak_virtual, peak_resident, peak_guarded_span) == (
        expected_peak, 3 if expected_peak == 5 else 1, 9 if expected_peak == 5 else 5)
    return {"accessible_virtual_pages": peak_virtual, "full_virtual_pages_with_guards": peak_guarded_span,
            "joint_sampled_resident_pages": peak_resident, "accessible_overshoot_pages": max(peak_virtual - 4, 0),
            "pipe_copy_bytes": sum(logical.values()), "pipe_dequeue_bytes": sum(logical.values()),
            "mapping_samples": samples, "native_threads_in_roles": 3,
            "provider_mapping_refusal": opened and guard, "executor_b_admitted": opened}


def audit(receipt):
    """Challenge complete observation rows before comparing different processes."""
    assert len(receipt["cases"]) == 6
    result = {name: check_case(name, case) for name, case in receipt["cases"].items()}
    case = receipt["cases"]["open-before-ack/0"]
    bad_owner = deepcopy(case)
    one(bad_owner["mapping_observations"], "mapping_released", 2)[2] += 10000
    lost_release = deepcopy(case)
    victim = one(lost_release["mapping_observations"], "mapping_released", 2)
    lost_release["mapping_observations"].remove(victim)
    position = lost_release["event_order"].index("mapping_released")
    lost_release["event_order"].pop(position)
    for changed in (bad_owner, lost_release):
        try:
            check_case("open-before-ack/0", changed)
        except AssertionError:
            continue
        raise AssertionError("invalid observation accepted")
    return result


def chart(results):
    """Draw exact peak scoped page counts for guard and observe-only runs."""
    rows = sorted(results.items())
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" role="img" viewBox="0 0 670 295">',
           '<title>Mapped and sampled resident pages in ordinary movable child runs</title>',
           '<rect width="670" height="295" fill="white"/>',
           '<g font-family="sans-serif" font-size="13" fill="#222">',
           '<text x="18" y="24" font-size="17">Overlapping mappings by fixture authority</text>',
           '<text x="18" y="46">Blue: accessible virtual pages. Green: sampled resident pages. Cap: 4 accessible pages.</text>',
           '<path d="M 460,58 V 270" stroke="#555" stroke-dasharray="4 3"/>']
    for index, (name, row) in enumerate(rows):
        y = 65 + index * 34
        pages = row["accessible_virtual_pages"]
        resident = row["joint_sampled_resident_pages"]
        mode, guard = name.split("/")
        label = mode + (" / enforced" if guard == "1" else " / observe only")
        svg.extend([f'<text x="18" y="{y+12}">{label}</text>',
                    f'<rect x="260" y="{y}" width="{50*pages}" height="9" fill="#245a98"/>',
                    f'<rect x="260" y="{y+10}" width="{50*resident}" height="9" fill="#24784b"/>',
                    f'<text x="{266+50*pages}" y="{y+8}">{pages}</text>',
                    f'<text x="{266+50*resident}" y="{y+20}">{resident}</text>'])
    return "\n".join(svg + ['</g>', '</svg>']) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", nargs=2, type=Path)
    parser.add_argument("--svg", type=Path)
    args = parser.parse_args()
    first, second = (json.loads(path.read_bytes()) for path in args.raw)
    assert first["pins"] == second["pins"] and first["provider_sha256"] == second["provider_sha256"]
    derived = audit(first)
    assert derived == audit(second)
    if args.svg:
        args.svg.write_text(chart(derived))
    print(json.dumps({"cases_per_seed": derived, "two_seed_count": len(derived) * 2,
                      "detached_controls_refused_per_seed": 2}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
