"""Independently check the archived two-round PC99 witness and conditional model."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import struct

from ordering import evidence, traces

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "PC99-SMP-STALL-01/audit.py"
MARKER = 0x534D50535553504E


def phase(run, linked, which, parse):
    """Map actual local breakpoint numbers to the single-round readout decoder."""
    prior_ids = {1: 1, 3: 3, 4: 4, 5: 5, 6: 6, 7: 7}
    second_ids = {8: 1, 9: 3, 10: 4, 11: 5, 12: 6, 13: 7}
    ids = prior_ids if which == "first" else second_ids
    raw, keep = [], False
    for line in run["trace"]:
        stop = re.match(r"^(\([01]\) Breakpoint )(\d+)(, .+)$", line)
        if stop:
            original = int(stop[2])
            keep = original in ids
            if keep:
                raw.append(stop[1] + str(ids[original]) + stop[3])
        elif keep:
            raw.append(line)
    user = {"before_suspend": run["user"]["before_" + which], "after_suspend": run["user"]["after_" + which]}
    return parse({"trace": raw, "user": user}, linked)


def user_words(run, checkpoint, stage):
    """Recover independently the real API progress and heartbeat state."""
    values = {key: int.from_bytes(bytes.fromhex(run["statuses"][f"{checkpoint}-{key}"]), "little")
              for key in ("probe_stage", "probe_assertion_line", "child_beat", "resume_baseline")}
    assert values["probe_stage"] == stage and values["probe_assertion_line"] == 0
    raw = bytes.fromhex(run["statuses"][f"{checkpoint}-probe_status"])
    assert struct.unpack("<9Q", raw)[:stage] == (0,) * stage
    return values["child_beat"], values["resume_baseline"]


def running(sample, user):
    """Require a CPU1 ring-three sample inside the known heartbeat loop."""
    regs = sample["regs"][1]
    assert regs["cs"] & 3 == 3 and regs["r15"] == MARKER
    assert regs["rip"] in {user[label] for label in ("child_loop", "child_pause", "child_next")}


def blocking(samples, user):
    """Check one independently bounded and fully completed actual blocking phase."""
    labels = [sample["name"] for sample in samples]
    assert labels[:2] == ["before_suspend", "dispatch"] and labels[-1] == "after_suspend"
    assert sorted(labels[2:-1]) == ["arrival", "arrival", "callback", "receiver"]
    assert labels.index("receiver") < labels.index("callback")
    before, dispatch, after = samples[0], samples[1], samples[-1]
    assert before["cpu"] == dispatch["cpu"] == after["cpu"] == 0
    assert tuple(dispatch["regs"][0][field] for field in ("rdi", "rsi", "rdx")) == (158, 2, 1)
    running(before, user)
    points = {item["name"]: item for item in samples if item["name"] in ("receiver", "callback")}
    assert points["receiver"]["cpu"] == points["callback"]["cpu"] == 1
    assert points["callback"]["regs"][1]["rdi"] == 1
    arrivals = [item for item in samples if item["name"] == "arrival"]
    assert {item["cpu"] for item in arrivals} == {0, 1}
    assert samples.index(points["callback"]) < samples.index(next(item for item in arrivals if item["cpu"] == 1))
    count, sense, _ = before["barrier"]
    assert count == 0 and sense < 2**64 - 1
    assert dispatch["barrier"] == [0, sense, 1]
    assert [item["barrier"] for item in arrivals] == [[0, sense, 1], [1, sense, 1]]
    assert after["barrier"] == [0, sense + 1, 1]
    return {"arrivals": [item["cpu"] for item in arrivals], "arrival_counts": [0, 1],
            "sense_before": sense, "sense_after": sense + 1,
            "count_after": 0, "source_order": labels}


def separation(first, second, heartbeats, held_baseline):
    """Require phase progress independent of the per-round barrier checks."""
    assert first[-1]["barrier"] == second[0]["barrier"]
    old, fresh = heartbeats
    assert old == held_baseline < fresh


def refuse(first, second, user, beats, baseline):
    """Refuse stale, duplicated and CPU-progress-free evidence variants."""
    cases = {}
    for name in ("stale-second-sense", "duplicate-second-cpu", "no-renewed-child-progress"):
        changed = deepcopy(second)
        test_beats = beats
        if name == "stale-second-sense":
            changed[0]["barrier"][1] -= 1
        elif name == "duplicate-second-cpu":
            arrivals = [item for item in changed if item["name"] == "arrival"]
            arrivals[1]["cpu"] = arrivals[0]["cpu"]
        else:
            test_beats = (beats[0], beats[0])
        try:
            separation(first, changed, test_beats, baseline)
            blocking(changed, user)
        except AssertionError:
            cases[name] = "refused"
        else:
            raise AssertionError(f"accepted {name}")
    return cases


def audit(record):
    """Rebuild both real epochs and the independently enumerated conditional comparison."""
    protocol = (HERE / "protocol.json").read_bytes()
    assert record["protocol_sha256"] == sha256(protocol).hexdigest()
    assert record["vector"] == 158 and record["source"]["regular_files"] == 1010
    assert record["runs"].keys() == {"two-rounds", "one-round"}
    parse = runpy.run_path(str(PRIOR))["parse"]
    linked = record["kernel"]
    results = {}
    for name, run in record["runs"].items():
        assert run["media"]["kernel"] == json.loads(protocol)["kernel_sha256"] and run["nodes"] == [[0, 0], [1, 1]]
        first, second = (phase(run, linked, item, parse) for item in ("first", "second"))
        assert len(first) + len(second) == len([line for line in run["trace"] if re.match(r"^\([01]\) Breakpoint", line)])
        first_result = blocking(first, run["user"])
        assert first_result["sense_before"] == 0
        initial, _ = user_words(run, "before-first", 6)
        old, _ = user_words(run, "after-first", 7)
        fresh, baseline = user_words(run, "before-second", 8)
        assert 0 < initial <= old
        beats = old, fresh
        separation(first, second, beats, baseline)
        base = {"first": first_result, "heartbeats": {"after_first": old, "before_second": fresh}}
        if name == "two-rounds":
            result = blocking(second, run["user"])
            assert (result["sense_before"], result["sense_after"]) == (1, 2)
            user_words(run, "after-second", 9)
            base["second"] = result
            base["refusals"] = refuse(first, second, run["user"], beats, baseline)
        else:
            assert [sample["name"] for sample in second] == ["before_suspend", "after_suspend"]
            assert all(sample["cpu"] == 0 for sample in second)
            assert second[0]["barrier"] == second[1]["barrier"] == [0, 1, 1]
            assert user_words(run, "after-second", 8)[0] >= fresh
            running(second[-1], run["user"])
            base["second"] = {"state_unchanged": second[-1]["barrier"], "secondary_keeps_running": True}
        results[name] = base
    assert record["runs"]["two-rounds"]["media"]["image"] != record["runs"]["one-round"]["media"]["image"]
    model = evidence()
    arrivals = results["two-rounds"]
    actual_projection = tuple(token for i, name in enumerate(("first", "second"))
                              for token in [*((i, cpu) for cpu in arrivals[name]["arrivals"]), (i, "return")])
    assert actual_projection in traces()
    return {"experiment": results, "conditional_model": model,
            "observed_projection_is_admitted": True}


def comparable(record):
    """Compare substantive observations while ignoring timestamp-dependent ISO digests."""
    stable = deepcopy(record)
    for run in stable["runs"].values():
        del run["media"]["iso"]
    return stable


def main():
    """Audit both runs and compare exact repeated evidence when requested."""
    flags = argparse.ArgumentParser(description=__doc__)
    flags.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    flags.add_argument("--compare", type=Path)
    args = flags.parse_args()
    record = json.loads(args.raw.read_bytes())
    findings = audit(record)
    if args.compare:
        assert comparable(record) == comparable(json.loads(args.compare.read_bytes()))
    print(json.dumps(findings, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
