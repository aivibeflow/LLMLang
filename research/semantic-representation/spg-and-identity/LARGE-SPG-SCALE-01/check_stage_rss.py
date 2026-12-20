#!/usr/bin/env python3
"""Recompute stage RSS summaries from independent marker and sample journals."""

import argparse
from collections import defaultdict
import json
from pathlib import Path

PROTOCOL = "d8022779e8649387e1790dddb062dd1e2df56d93"
ROSTER = {
    "library": (
        "fixture_authoring", "fixture_stamp_publication", "graph_admission",
        "closure_projection", "closure_validation", "version_hash", "body_index_build",
        "body_index_rebuild", "package_save", "package_load", "package_equality",
    ),
    "migration": (
        "server_open", "authoring_create", "authoring_apply", "verification",
        "authoring_commit", "migration", "migrated_load",
    ),
}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def integer(value, label):
    require(type(value) is int and value >= 0, f"invalid {label}")
    return value


def read_journal(path):
    with path.open(encoding="utf-8") as stream:
        return [json.loads(line) for line in stream]


def read_markers(markers, roster):
    require(tuple(item["stage"] for item in markers) == tuple(roster), "unexpected stage roster")
    previous_end = 0
    for marker in markers:
        start = integer(marker["start_ns"], "stage start")
        end = integer(marker["end_ns"], "stage end")
        require(previous_end <= start < end, "stage overlap or duration")
        previous_end = end
    return markers


def process(record):
    fields = tuple(integer(record[name], name) for name in ("pid", "parent_pid", "start_ticks"))
    require(fields[0] > 0, "invalid PID")
    return fields


def stage_for(reading, markers):
    before = integer(reading["before_ns"], "bracket start")
    after = integer(reading["after_ns"], "bracket end")
    require(before <= after, "reversed read bracket")
    for marker in markers:
        if marker["start_ns"] < before and after < marker["end_ns"]:
            return marker["stage"]
    return None


def validate_claim(reading, markers, claim):
    require(stage_for(reading, markers) == claim, "sample crossing or outside its claimed stage")


def summary(marker, readings):
    start, end = marker["start_ns"], marker["end_ns"]
    result = {"stage": marker["stage"], "duration_ns": end - start, "sample_count": len(readings)}
    if not readings:
        return result | {"status": "unsampled", "maximum_gap_ns": end - start}
    first, last = readings[0], readings[-1]
    gaps = [first["after_ns"] - start, end - last["before_ns"]]
    gaps.extend(current["after_ns"] - previous["before_ns"]
                for previous, current in zip(readings, readings[1:]))
    return result | {
        "status": "sampled",
        "first_rss_kib": first["rss_kib"],
        "first_delay_ns": first["before_ns"] - start,
        "first_after_delay_ns": first["after_ns"] - start,
        "last_rss_kib": last["rss_kib"],
        "maximum_sampled_rss_kib": max(sample["rss_kib"] for sample in readings),
        "maximum_gap_ns": max(gaps),
    }


def reading_identity(record, root, run):
    role = record["role"]
    leaf = process(record["process"])
    ancestry = [process(item) for item in record["ancestry"]]
    if role == "test":
        require(not ancestry and leaf == root and record["role_match"] == "direct-child",
                "test process identity mismatch")
        require(record["exe"] == run["executable"]["file_identity"], "test executable mismatch")
    else:
        require(role in ("boogie", "z3") and run["tools"], "unconfigured helper")
        require(ancestry and ancestry[-1] == root, "helper is outside the observed tree")
        chain = [leaf, *ancestry]
        require(len({item[0] for item in chain}) == len(chain), "invalid helper ancestry cycle")
        require(all(child[1] == parent[0] for child, parent in zip(chain, chain[1:])),
                "broken helper parent identity")
        if record["role_match"] == "dotnet-target":
            require(role == "boogie" and run["tools"]["boogie_target"], "unconfigured managed helper")
            expected = run["tools"]["dotnet"]
        else:
            require(record["role_match"] == "executable", "unknown helper matching mode")
            expected = run["tools"][role]
        require(expected is not None and record["exe"] == expected["file_identity"],
                "helper executable mismatch")
    return role, leaf[0], leaf[2]


def recompute(markers, records, roster):
    markers = read_markers(markers, roster)
    require(len(records) >= 2, "missing journal records")
    run, done = records[0], records[-1]
    require(run["kind"] == "run" and run["protocol"] == PROTOCOL and done["kind"] == "done",
            "incomplete journal or wrong protocol")
    require(done["exit_status"] == 0 and done["stopped"] is None, "unsuccessful attempt")
    finished = integer(done["at_ns"], "attempt completion")
    require(markers[-1]["end_ns"] <= finished, "markers after attempt completion")
    require(run["parent_period_ns"] == 2_000_000, "wrong test sampling period")
    require(run["helper_period_ns"] == (10_000_000 if run["tools"] else None),
            "wrong helper sampling period")
    root = process(run["process"])
    assigned = defaultdict(lambda: defaultdict(list))
    outside = defaultdict(int)
    gaps = defaultdict(int)
    unavailable = []
    roles = set()
    last_read = 0
    for record in records[1:-1]:
        kind = record["kind"]
        if kind == "unavailable":
            require(integer(record["at_ns"], "missing event time") <= finished, "late missing event")
            unavailable.append(record)
            continue
        if kind == "gap":
            schedule = record["schedule"]
            period = run["parent_period_ns"] if schedule == "test" else run["helper_period_ns"]
            require(schedule in ("test", "helpers") and period, "unknown sampling schedule")
            due = integer(record["due_ns"], "deadline")
            actual = integer(record["finished_ns"], "finish time")
            missed = integer(record["missed_deadlines"], "missed deadline count")
            require(due < actual <= finished and missed == (actual - due) // period and missed,
                    "inconsistent missed deadlines")
            gaps[schedule] += missed
            continue
        require(kind == "reading", f"unexpected event kind {kind}")
        identity = reading_identity(record, root, run)
        name = stage_for(record, markers)
        before, after = record["before_ns"], record["after_ns"]
        require(last_read <= before <= after <= finished, "unordered brackets")
        last_read = after
        integer(record["rss_kib"], "resident memory")
        roles.add(identity[0])
        if name is None:
            outside[identity] += 1
        else:
            assigned[identity][name].append(record)

    unseen = {item["role"] for item in unavailable if item["category"] == "unseen"}
    require(unseen == ({"boogie", "z3"} - roles if run["tools"] else set()),
            "missing or inconsistent helper coverage status")
    parent = ("test", root[0], root[2])
    helper_results = []
    for identity in sorted((assigned.keys() | outside.keys()) - {parent}):
        role, pid, start_ticks = identity
        helper_results.append({
            "role": role, "pid": pid, "start_ticks": start_ticks,
            "unassigned_reads": outside[identity],
            "stages": [summary(marker, assigned[identity][marker["stage"]]) for marker in markers],
        })
    return {
        "protocol": PROTOCOL,
        "parent": {
            "pid": root[0], "start_ticks": root[2], "unassigned_reads": outside[parent],
            "stages": [summary(marker, assigned[parent][marker["stage"]]) for marker in markers],
        },
        "helpers": helper_results,
        "missed_deadlines": dict(gaps),
        "unavailable": unavailable,
    }


def controls(data):
    """Validate raw pipe-held control reads without using the observer."""
    expected_sizes = {"earlier": 64, "later": 8, "helper": 48, "pulse": 16}
    require(data["protocol"] == PROTOCOL and data["sizes_mib"] == expected_sizes,
            "wrong control protocol or mapping sizes")
    page_size = integer(data["page_size"], "page size")
    require(page_size and all(size * 1024**2 % page_size == 0 for size in expected_sizes.values()),
            "control mapping is not an exact page count")
    markers = read_markers(data["markers"], expected_sizes)
    by_stage = {marker["stage"]: marker for marker in markers}
    readings = data["readings"]
    independent = data["independent"]
    events = data["events"]
    root = process(readings["earlier_baseline"]["process"])
    helper = process(readings["helper_baseline"]["process"])

    def verify_sample(name, stage, role):
        reading = readings[name]
        require(reading["kind"] == "reading" and reading["role"] == role, "wrong control sample role")
        validate_claim(reading, markers, stage)
        identity = process(reading["process"])
        ancestry = [process(item) for item in reading["ancestry"]]
        if role == "test":
            require(identity == root and not ancestry, "wrong control parent identity")
        else:
            require(identity == helper and ancestry == [root] and helper[1] == root[0],
                    "wrong control helper identity")
        return integer(reading["rss_kib"], "control sampled RSS")

    def delta(stage, baseline, held, role="test"):
        low = verify_sample(baseline, stage, role)
        high = verify_sample(held, stage, role)
        bounds = by_stage[stage]
        touch = integer(events[stage + "_touch"], "touch completion")
        release = integer(events[stage + "_release"], "release completion")
        require(readings[baseline]["after_ns"] < touch < readings[held]["before_ns"] and
                readings[held]["after_ns"] < release < bounds["end_ns"],
                "invalid control hold order")
        return high - low

    def verify_independent(stage, pid, base):
        reading = independent[stage]
        validate_claim(reading, markers, stage)
        require(reading["pid"] == pid, "independent reading used another PID")
        require(events[stage + "_touch"] < reading["before_ns"] <= reading["after_ns"] <
                events[stage + "_release"], "independent reading outside the hold")
        return integer(reading["rss_kib"], "control independent RSS") - base

    earlier = delta("earlier", "earlier_baseline", "earlier_held")
    later = delta("later", "later_baseline", "later_held")
    first_peak = max(readings[name]["rss_kib"] for name in ("earlier_baseline", "earlier_held"))
    second_peak = max(readings[name]["rss_kib"] for name in ("later_baseline", "later_held"))
    require(earlier >= 56 * 1024 and later >= 4 * 1024 and first_peak - second_peak >= 32 * 1024,
            "previous stage peak separation failed")

    parent_growth = delta("helper", "parent_baseline", "parent_held")
    helper_growth = delta("helper", "helper_baseline", "helper_held", "control-helper")
    live_helper_growth = verify_independent("helper", helper[0], readings["helper_baseline"]["rss_kib"])
    require(helper_growth >= 40 * 1024 and parent_growth < 8 * 1024 and
            abs(live_helper_growth - helper_growth) <= 4 * 1024, "helper isolation failed")

    pulse_before = verify_sample("pulse_before", "pulse", "test")
    pulse_after = verify_sample("pulse_after", "pulse", "test")
    live_pulse = verify_independent("pulse", root[0], pulse_before) + pulse_before
    require(readings["pulse_before"]["after_ns"] < events["pulse_touch"] <
            events["pulse_release"] < readings["pulse_after"]["before_ns"],
            "pulse was not completed between scheduled reads")
    require(live_pulse - pulse_before >= 12 * 1024 and
            live_pulse - max(pulse_before, pulse_after) >= 8 * 1024,
            "short-lived peak was not distinguished")

    border = by_stage["earlier"]["end_ns"]
    crossing = readings["earlier_held"] | {"before_ns": border - 1, "after_ns": border + 1}
    for sample, claimed in ((readings["earlier_held"], "later"), (crossing, "earlier")):
        try:
            validate_claim(sample, markers, claimed)
        except ValueError:
            continue
        raise ValueError("accepted an invalid synthetic stage assignment")

    return {
        "pass": True,
        "protocol": PROTOCOL,
        "page_size": page_size,
        "expected_mapped_pages": {name: size * 1024**2 // page_size
                                  for name, size in expected_sizes.items()},
        "earlier_growth_kib": earlier,
        "later_growth_kib": later,
        "separation_kib": first_peak - second_peak,
        "parent_growth_during_helper_kib": parent_growth,
        "helper_growth_kib": helper_growth,
        "helper_independent_growth_kib": live_helper_growth,
        "pulse_missed_kib": live_pulse - max(pulse_before, pulse_after),
        "rejected_claims": ["previous_stage_reading", "crossing_read_bracket"],
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--markers", type=Path)
    parser.add_argument("--samples", type=Path)
    parser.add_argument("--suite", choices=ROSTER)
    parser.add_argument("--controls", type=Path)
    args = parser.parse_args()
    attempt = (args.markers, args.samples, args.suite)
    if args.controls and any(attempt):
        parser.error("--controls is a separate checker mode")
    if not args.controls and not all(attempt):
        parser.error("an attempt requires --markers, --samples and --suite")
    try:
        if args.controls:
            result = controls(json.loads(args.controls.read_text(encoding="utf-8")))
        else:
            result = recompute(read_journal(args.markers), read_journal(args.samples), ROSTER[args.suite])
    except (KeyError, TypeError, ValueError, OSError) as error:
        parser.exit(1, f"stage RSS check failed: {error}\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
