#!/usr/bin/env python3
"""Recompute stage RSS summaries from independent marker and sample journals."""

import argparse
from copy import deepcopy
from collections import defaultdict
import json
from pathlib import Path

PROTOCOL = "d8022779e8649387e1790dddb062dd1e2df56d93"
FIRST_DISCOVERY_AMENDMENT = "f342682f6afb8a8f84a28a97fc9e5b262611ce33"
AMENDMENT = "47367616e4207f134737f23616bcd06d8aefc708"
CAPS = {"entries": 1024, "pids": 768, "edges": 16, "candidates": 16, "elapsed_ns": 12_000_000}
CAPS_BY_REVISION = {
    FIRST_DISCOVERY_AMENDMENT: {"entries": 1024, "pids": 256, "edges": 16,
                                "candidates": 16, "elapsed_ns": 4_000_000},
    AMENDMENT: CAPS,
}
ENUMERATION_STOPS = {"entry_limit", "pid_limit", "duplicate_pid", "enumeration_time",
                     "namespace_unreadable", "root_mismatch"}
OMISSIONS = {"unreadable_stat", "missing_ancestor", "cycle", "depth_limit", "root_mismatch",
             "changed_ancestry", "changed_role", "missing_rss", "unavailable_candidate"}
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


def valid_discovery_mode(mode):
    revision = mode.get("revision")
    return revision in CAPS_BY_REVISION and mode == {
        "mode": "proc-stat", "revision": revision, "caps": CAPS_BY_REVISION[revision],
    }


def check_sweep(sweep, prior_end, finished, limits=CAPS):
    exact_keys = {"kind", "start_ns", "end_ns", "entries", "pids", "indexed", "candidates",
                  "reads", "limited", "omissions"}
    require(sweep.keys() == exact_keys, "unexpected discovery sweep fields")
    start = integer(sweep["start_ns"], "sweep start")
    end = integer(sweep["end_ns"], "sweep end")
    require(prior_end <= start <= end <= finished, "invalid sweep clock order")
    entries, pids, indexed, candidates, reads = (
        integer(sweep[name], "sweep " + name)
        for name in ("entries", "pids", "indexed", "candidates", "reads")
    )
    require(0 <= reads <= candidates <= indexed <= pids <= entries <= limits["entries"] and
            pids <= limits["pids"] and candidates <= limits["candidates"], "discovery caps exceeded")
    limited = sweep["limited"]
    require(limited is None or limited in ENUMERATION_STOPS | {"candidate_time", "candidate_limit"},
            "unknown discovery limit")
    if limited in ENUMERATION_STOPS:
        require(not candidates and not reads, "samples from incomplete process enumeration")
    if limited in {"pid_limit", "entry_limit", "candidate_limit"}:
        counter = {"pid_limit": "pids", "entry_limit": "entries", "candidate_limit": "candidates"}[limited]
        require(sweep[counter] == limits[counter], "inconsistent discovery cap report")
    require(sweep["omissions"].keys() <= OMISSIONS, "unknown or identifying discovery omission")
    require(all(integer(value, "omission count") > 0 for value in sweep["omissions"].values()),
            "empty omission count")
    require(indexed + sweep["omissions"].get("unreadable_stat", 0) == pids
            or limited == "duplicate_pid", "inconsistent stat index count")
    return end


def check_discovery_read(record, root, sweep, role, limits=CAPS):
    evidence = record["discovery"]
    require(evidence.keys() == {"sweep_start_ns", "before", "after"}, "invalid discovery evidence fields")
    require(evidence["sweep_start_ns"] == sweep["start_ns"], "sample bound to a different sweep")
    require(all(record[key] == role[key] for key in ("role", "role_match", "exe")),
            "wrong role attached to discovery reading")
    chain = [process(record["process"]), *[process(item) for item in record["ancestry"]]]
    require(2 <= len(chain) <= limits["edges"] + 1 and chain[-1] == root,
            "discovery chain has wrong depth or root identity")
    require(len(set(item[0] for item in chain)) == len(chain), "discovery chain contains a cycle")
    require(all(child[1] == parent[0] for child, parent in zip(chain, chain[1:])),
            "discovery parent identity disagrees")
    for key in ("before", "after"):
        phase = evidence[key]
        require(phase.keys() == {"start_ns", "end_ns", "chain", "role"}, "unknown phase evidence")
        require([process(item) for item in phase["chain"]] == chain,
                "discovery chain changed across the read")
        require(phase["role"] == role, "discovery role changed across the read")
        integer(phase["start_ns"], "phase start")
        integer(phase["end_ns"], "phase end")
    before, after = evidence["before"], evidence["after"]
    start = sweep["start_ns"]
    end = min(sweep["end_ns"], start + limits["elapsed_ns"])
    require(start <= before["start_ns"] <= before["end_ns"] <= record["before_ns"]
            <= record["after_ns"] <= after["start_ns"] <= after["end_ns"] <= end,
            "discovery read did not complete inside its sweep")


def configured_role(record, tools):
    expected = {key: record[key] for key in ("role", "role_match", "exe")}
    if record["role_match"] == "dotnet-target":
        target = tools["boogie_target"]
        expected["target"] = {key: target[key] for key in ("path", "file_identity")}
    return expected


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
    mode = run.get("helper_discovery")
    if mode is not None:
        require(valid_discovery_mode(mode) and run["tools"] and tuple(roster) == ROSTER["migration"],
                "unexpected fallback protocol or suite")
    root = process(run["process"])
    assigned = defaultdict(lambda: defaultdict(list))
    outside = defaultdict(int)
    gaps = defaultdict(int)
    unavailable = []
    roles = set()
    last_read = 0
    sweep = None
    sweep_reads = 0
    discovery_counts = defaultdict(int)
    limited_counts = defaultdict(int)
    omission_counts = defaultdict(int)
    for record in records[1:-1]:
        kind = record["kind"]
        if kind == "discovery_sweep":
            require(mode is not None, "fallback data in historical observation")
            if sweep:
                require(sweep_reads == sweep["reads"], "discovery sweep reading count differs")
            check_sweep(record, sweep["end_ns"] if sweep else 0, finished, mode["caps"])
            sweep = record
            sweep_reads = 0
            discovery_counts["sweeps"] += 1
            discovery_counts["candidates"] += record["candidates"]
            if record["limited"]:
                limited_counts[record["limited"]] += 1
            for reason, count in record["omissions"].items():
                omission_counts[reason] += count
            continue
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
        if identity[0] == "test" or mode is None:
            require("discovery" not in record, "unexpected discovery evidence")
        else:
            require(sweep is not None, "helper reading without a discovery sweep")
            check_discovery_read(record, root, sweep, configured_role(record, run["tools"]), mode["caps"])
            sweep_reads += 1
        before, after = record["before_ns"], record["after_ns"]
        require(last_read <= before <= after <= finished, "unordered brackets")
        last_read = after
        integer(record["rss_kib"], "resident memory")
        roles.add(identity[0])
        if name is None:
            outside[identity] += 1
        else:
            assigned[identity][name].append(record)

    if sweep:
        require(sweep_reads == sweep["reads"], "discovery sweep reading count differs")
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
    result = {
        "protocol": PROTOCOL,
        "parent": {
            "pid": root[0], "start_ticks": root[2], "unassigned_reads": outside[parent],
            "stages": [summary(marker, assigned[parent][marker["stage"]]) for marker in markers],
        },
        "helpers": helper_results,
        "missed_deadlines": dict(gaps),
        "unavailable": unavailable,
    }
    if mode is not None:
        result["helper_discovery"] = {**mode, **discovery_counts, "limited": dict(limited_counts),
                                      "omissions": dict(omission_counts)}
    return result


def check_discovery_caps(data, limits=CAPS):
    require(data.keys() == {"namespace_limit", "inaccessible_ancestor"}, "missing discovery cap controls")
    limit, missing = data["namespace_limit"], data["inaccessible_ancestor"]
    for sweep in (limit, missing):
        check_sweep(sweep, 0, sweep["end_ns"], limits)
        require(not sweep["reads"] and not sweep["candidates"], "bounded control attributed a helper")
    require(limit["limited"] == "pid_limit" and limit["pids"] == limits["pids"],
            "namespace limit control did not reach registered cap")
    require(missing["limited"] is None and missing["omissions"].get("unreadable_stat") == 1 and
            missing["omissions"].get("missing_ancestor"), "missing ancestor control did not fail closed")


def discovery_negative_claims(reading, root, sweep, role, markers, limits=CAPS):
    def chain(before, node, field, value):
        mutation = deepcopy(reading)
        edited = mutation["discovery"][before]["chain"]
        edited[node] = edited[node] | {field: value}
        return mutation

    absent = deepcopy(reading)
    absent["ancestry"].pop(0)
    wrong_role = deepcopy(reading)
    wrong_role["discovery"]["after"]["role"] = role | {"exe": [123, 456]}
    crossing = deepcopy(reading)
    crossing_markers = [{"stage": "discovery_control", "start_ns": crossing["before_ns"] - 1,
                         "end_ns": crossing["after_ns"]}]
    mutations = {
        "leaf_start": chain("after", 0, "start_ticks", reading["process"]["start_ticks"] + 1),
        "intermediate_start": chain("after", 1, "start_ticks", reading["ancestry"][0]["start_ticks"] + 1),
        "broken_ppid": chain("before", 0, "parent_pid", root[0]),
        "wrong_root_generation": chain("before", 2, "start_ticks", root[2] + 1),
        "missing_ancestor": absent,
        "cycle": chain("after", 1, "pid", reading["process"]["pid"]),
        "wrong_role": wrong_role,
        "crossing_bracket": crossing,
    }
    for name, mutation in mutations.items():
        try:
            check_discovery_read(mutation, root, sweep, role, limits)
            validate_claim(mutation, crossing_markers if name == "crossing_bracket" else markers,
                           "discovery_control")
        except ValueError:
            continue
        raise ValueError(f"discovery accepted an invalid synthetic claim: {name}")
    return list(mutations)


def synthetic_discovery_checks():
    root = {"pid": 11, "parent_pid": 10, "start_ticks": 1}
    middle = {"pid": 12, "parent_pid": 11, "start_ticks": 2}
    leaf = {"pid": 13, "parent_pid": 12, "start_ticks": 3}
    role = {"role": "control-helper", "role_match": "executable", "exe": [42, 43]}
    sweep = {"start_ns": 1000, "end_ns": 1040}
    reading = {"kind": "reading", **role, "process": leaf, "ancestry": [middle, root],
               "rss_kib": 9, "before_ns": 1020, "after_ns": 1021,
               "discovery": {"sweep_start_ns": 1000,
                             "before": {"start_ns": 1010, "end_ns": 1015, "role": role,
                                        "chain": [leaf, middle, root]},
                             "after": {"start_ns": 1025, "end_ns": 1030, "role": role,
                                       "chain": [leaf, middle, root]}}}
    markers = [{"stage": "discovery_control", "start_ns": 990, "end_ns": 1050}]
    check_discovery_read(reading, process(root), sweep, role)
    validate_claim(reading, markers, "discovery_control")
    discovery_negative_claims(reading, process(root), sweep, role, markers)


def check_discovery_controls(data):
    """Validate the real discovery-path control independently of its collector."""
    require(valid_discovery_mode({key: data[key] for key in ("mode", "revision", "caps")}),
            "unregistered discovery control")
    require(data["decoy"] == {"same_executable": True, "same_role": True, "outside_test_root": True,
                             "alive_through_sweeps": True, "retained": False},
            "off-tree decoy isolation was not established")
    root, middle, leaf = (process(data[key]) for key in ("root", "middle", "leaf"))
    require(len({root[0], middle[0], leaf[0]}) == 3 and leaf[1] == middle[0] and middle[1] == root[0],
            "discovery control did not use the declared two-edge chain")
    limits = data["caps"]
    check_discovery_caps(data["synthetic_caps"], limits)
    role = data["role"]
    require(role.keys() == {"role", "role_match", "exe"} and
            role["role"] == "control-helper" and role["role_match"] == "executable" and
            len(role["exe"]) == 2, "wrong control executable evidence")
    require(all(type(value) is int and value >= 0 for value in role["exe"]),
            "invalid control executable file identity")
    start, touch, release, end = (integer(data[key + "_ns"], key)
                                  for key in ("start", "touch", "release", "end"))
    require(start < touch < release < end, "discovery control allocation order")
    marker = [{"stage": "discovery_control", "start_ns": start, "end_ns": end}]

    def helper_phase(name, earliest, latest):
        sweeps = data[name]
        require(len(sweeps) >= 3, "control live for fewer than three discovery deadlines")
        prior_end = earliest
        first = None
        previous_deadline = None
        for item in sweeps:
            sweep, readings = item["sweep"], item["readings"]
            deadline = integer(item["deadline_ns"], "control discovery deadline")
            require(earliest <= deadline <= sweep["start_ns"], "control started before its deadline")
            if previous_deadline is not None:
                delta = deadline - previous_deadline
                require(delta > 0 and delta % 10_000_000 == 0, "wrong control discovery deadline spacing")
            previous_deadline = deadline
            prior_end = check_sweep(sweep, prior_end, latest, limits)
            require(len(readings) == sweep["reads"], "control sweep reading count")
            for reading in readings:
                check_discovery_read(reading, root, sweep, role, limits)
                require(process(reading["process"]) == leaf and
                        [process(ancestor) for ancestor in reading["ancestry"]] == [middle, root],
                        "control discovered a process other than the exact helper")
                validate_claim(reading, marker, "discovery_control")
                integer(reading["rss_kib"], "helper control RSS")
                if first is None:
                    first = reading, sweep
        require(first is not None, "discovery control did not observe helper RSS")
        return first

    def parent(name, earliest, latest):
        reading = data[name]
        require(process(reading["process"]) == root and reading["ancestry"] == [] and
                reading["role"] == "test" and reading["role_match"] == "direct-child" and
                reading["exe"] == role["exe"], "discovery control parent identity mismatch")
        validate_claim(reading, marker, "discovery_control")
        require(earliest < reading["before_ns"] <= reading["after_ns"] < latest,
                "parent reading outside the control phase")
        return integer(reading["rss_kib"], "parent control RSS")

    base_reading, _ = helper_phase("baseline", start, touch)
    held_reading, held_sweep = helper_phase("held", touch, release)
    negative_claims = discovery_negative_claims(held_reading, root, held_sweep, role, marker, limits)
    baseline = base_reading["rss_kib"]
    helper_growth = held_reading["rss_kib"] - baseline
    parent_growth = parent("parent_held", touch, release) - parent("parent_baseline", start, touch)
    live = data["live"]
    live_rss = integer(live["rss_kib"], "live helper control RSS")
    require(live["pid"] == leaf[0] and touch < live["before_ns"] <= live["after_ns"] < release,
            "independent live read outside the held helper")
    require(helper_growth >= 40 * 1024 and parent_growth < 8 * 1024 and
            abs(live_rss - baseline - helper_growth) <= 4 * 1024, "discovered helper isolation failed")
    return {"mode": "proc-stat", "revision": data["revision"], "caps": limits,
            "helper_growth_kib": helper_growth, "parent_growth_kib": parent_growth,
            "live_helper_growth_kib": live_rss - baseline, "off_tree_decoy_excluded": True,
            "baseline_sweeps": len(data["baseline"]), "held_sweeps": len(data["held"]),
            "rejected_claims": negative_claims, "synthetic_caps": True}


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

    result = {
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
    if "helper_discovery" in data:
        result["helper_discovery"] = check_discovery_controls(data["helper_discovery"])
    return result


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
