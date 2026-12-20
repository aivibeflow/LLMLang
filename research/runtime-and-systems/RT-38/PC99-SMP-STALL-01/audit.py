"""Independently check both physical arrivals in a bounded ordinary PC99 stall."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import struct

HERE = Path(__file__).resolve().parent
MARKER = 0x534D50535553504E
KERNEL = "2cae6ab55a9951860c28317e9c76de60ded3d6095d4595aaa68875d4b4cfbbba"
FIELDS = {"rdi", "rsi", "rdx", "rip", "r15", "cs"}
NAMES = {1: "before_suspend", 2: "setup_failed", 3: "dispatch", 4: "receiver",
         5: "callback", 6: "arrival", 7: "after_suspend"}


def parse(run, linked):
    """Decode physical memory and both CPU register views at each actual breakpoint."""
    samples = []
    selected = None
    for text in run["trace"]:
        stop = re.fullmatch(r"\(([01])\) Breakpoint (\d+), (0x[0-9a-f]+) in .+", text)
        if stop:
            samples.append({"cpu": int(stop[1]), "name": NAMES[int(stop[2])], "pc": int(stop[3], 16),
                            "regs": {}, "memory": {}})
            selected = None
            continue
        assert samples
        current = samples[-1]
        words = re.fullmatch(r"(0x[0-9a-f]+) <bogus\+\s+\d+>:\s*((?:0x[0-9a-f]{8}[ \t]*)+)", text)
        if words:
            base = int(words[1], 16)
            for i, datum in enumerate(words[2].split()):
                address = base + 4 * i
                assert address not in current["memory"]
                current["memory"][address] = int(datum, 16)
            continue
        core = re.fullmatch(r"CPU([01]):", text)
        if core:
            cpu = int(core[1])
            assert cpu not in current["regs"]
            selected = current["regs"][cpu] = {}
            continue
        register = re.match(r"^(rdi|rsi|rdx|rip|r15|cs):\s*(?:0x)?([0-9a-f_]+)", text)
        assert register and selected is not None and register[1] not in selected
        selected[register[1]] = int(register[2].replace("_", ""), 16)
    names = linked | run["user"]
    for sample in samples:
        name, cpu = sample["name"], sample["cpu"]
        assert sample["regs"].keys() == {0, 1}
        assert all(reg.keys() == FIELDS for reg in sample["regs"].values())
        regs = sample["regs"][cpu]
        assert sample["pc"] == regs["rip"] == names[name]
        assert regs["cs"] & 3 == (0 if name in linked else 3)
        start = linked["count_physical"]
        assert set(sample["memory"]) == set(range(start, start + 24, 4))
        raw = b"".join(struct.pack("<I", sample["memory"][ptr]) for ptr in range(start, start + 24, 4))
        sample["barrier"] = list(struct.unpack("<3Q", raw))
    return samples


def fixture_state(run, label, stage):
    """Require actual successful normal setup and synchronization with the running child."""
    raw = run["statuses"]
    numeric = {key: int.from_bytes(bytes.fromhex(raw[f"{label}-{key}"]), "little")
               for key in ("probe_stage", "probe_assertion_line", "child_ready")}
    assert numeric == {"probe_stage": stage, "probe_assertion_line": 0, "child_ready": 1}
    assert struct.unpack("<7Q", bytes.fromhex(raw[f"{label}-probe_status"]))[:stage] == (0,) * stage


def running_child(sample, child_loop):
    """Check actual secondary register state in the benign user probe's own loop."""
    regs = sample["regs"][1]
    assert regs["cs"] & 3 == 3 and regs["r15"] == MARKER
    assert regs["rip"] in (child_loop, child_loop + 2)


def normal_flow(samples, vector, child_loop):
    """Directly compare sender, receiver, arrival counts and successful return."""
    labels = [item["name"] for item in samples]
    assert labels[:2] == ["before_suspend", "dispatch"] and labels[-1] == "after_suspend"
    assert sorted(labels[2:-1]) == ["arrival", "arrival", "callback", "receiver"]
    assert labels.index("receiver") < labels.index("callback")
    assert samples[0]["cpu"] == samples[1]["cpu"] == samples[-1]["cpu"] == 0
    peer = {item["name"]: item for item in samples if item["name"] in ("callback", "receiver")}
    assert all(item["cpu"] == 1 for item in peer.values())
    assert peer["callback"]["regs"][1]["rdi"] == 1
    running_child(samples[0], child_loop)
    send = samples[1]["regs"][0]
    assert (send["rdi"], send["rsi"], send["rdx"]) == (vector, 2, 1)
    arrivals = [item for item in samples if item["name"] == "arrival"]
    assert {item["cpu"] for item in arrivals} == {0, 1}
    assert samples.index(peer["callback"]) < samples.index(next(item for item in arrivals if item["cpu"] == 1))
    sense = samples[0]["barrier"][1]
    assert samples[0]["barrier"][0] == 0
    assert samples[1]["barrier"] == [0, sense, 1]
    assert [item["barrier"] for item in arrivals] == [[0, sense, 1], [1, sense, 1]]
    assert samples[-1]["barrier"] == [0, sense + 1, 1]
    end = samples[-1]["regs"][1]
    return {"vector": vector, "sender": 0, "receiver": 1, "arrival_cpus": [item["cpu"] for item in arrivals],
            "arrival_counts": [item["barrier"][0] for item in arrivals], "sense_before": sense,
            "sense_after": sense + 1, "count_after": 0, "target_count": 1,
            "cpu1_after_root_return_pc": hex(end["rip"]), "cpu1_after_root_return_cpl": end["cs"] & 3,
            "order": labels}


def negative(samples, vector, child_loop):
    """Require refusal of four independent scope or barrier mismatches."""
    refusals = []
    for case in ("wrong-vector", "wrong-participant", "stale-sense", "wrong-count"):
        bad = deepcopy(samples)
        if case == "wrong-vector":
            bad[1]["regs"][0]["rdi"] += 1
        elif case == "wrong-participant":
            arrivals = [sample for sample in bad if sample["name"] == "arrival"]
            arrivals[0]["cpu"] = arrivals[1]["cpu"]
        elif case == "stale-sense":
            bad[-1]["barrier"][1] -= 1
        else:
            bad[-1]["barrier"][0] = 1
        try:
            normal_flow(bad, vector, child_loop)
        except AssertionError:
            refusals.append(case)
        else:
            raise AssertionError(f"accepted {case}")
    return refusals


def audit(record):
    """Bind the repeated exact ELF, real blocking flow and the matched no-call run."""
    assert record["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert record["source"]["regular_files"] == 1010 and record["vector"] == 158
    assert record["runs"].keys() == {"suspend", "no-suspend"}
    kernel = record["kernel"]
    op = bytes.fromhex(kernel["arrival_bytes"])
    assert op[:5] == b"\xf0\x48\x0f\xc1\x0d" and len(op) == 9
    assert kernel["arrival"] + 9 + int.from_bytes(op[5:], "little", signed=True) == kernel["count_virtual"]
    assert kernel["count_virtual"] - 0xFFFFFFFF80000000 == kernel["count_physical"]
    actual, control = (record["runs"][key] for key in ("suspend", "no-suspend"))
    assert actual["media"]["image"] != control["media"]["image"]
    for run in (actual, control):
        assert run["media"]["kernel"] == KERNEL and run["nodes"] == [[0, 0], [1, 1]]
        fixture_state(run, "before", 6)
    fixture_state(actual, "after", 7)
    fixture_state(control, "after", 6)
    actual_stops, control_stops = (parse(run, kernel) for run in (actual, control))
    assert [sample["name"] for sample in control_stops] == ["before_suspend", "after_suspend"]
    assert all(sample["cpu"] == 0 for sample in control_stops)
    for sample in control_stops:
        running_child(sample, control["user"]["child_loop"])
    assert control_stops[0]["barrier"] == control_stops[1]["barrier"]
    outcome = normal_flow(actual_stops, record["vector"], actual["user"]["child_loop"])
    ap_arrival = next(sample for sample in actual_stops if sample["name"] == "arrival" and sample["cpu"] == 1)
    sender_rip = ap_arrival["regs"][0]["rip"]
    low, high = kernel["sender_wait_loop"]
    outcome["sender_wait_pc_at_ap_arrival"] = hex(sender_rip)
    outcome["sender_in_wait_loop_at_ap_arrival"] = low <= sender_rip <= high
    outcome["secondary_idle_at_return"] = (outcome["cpu1_after_root_return_cpl"] == 0 and
                                          int(outcome["cpu1_after_root_return_pc"], 16)
                                          in (kernel["idle"], kernel["idle"] + 1))
    return {"kernel_sha256": KERNEL, "blocking": outcome,
            "no_call_barrier": control_stops[1]["barrier"],
            "refusals": negative(actual_stops, record["vector"], actual["user"]["child_loop"])}


def comparable(record):
    """Ignore ISO metadata timestamps while preserving other exact raw comparisons."""
    stable = deepcopy(record)
    for run in stable["runs"].values():
        del run["media"]["iso"]
    return stable


def main():
    """Regenerate the independent verdict and optionally compare both runs."""
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    p.add_argument("--compare", type=Path)
    args = p.parse_args()
    record = json.loads(args.raw.read_bytes())
    result = audit(record)
    if args.compare:
        assert comparable(record) == comparable(json.loads(args.compare.read_bytes()))
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
