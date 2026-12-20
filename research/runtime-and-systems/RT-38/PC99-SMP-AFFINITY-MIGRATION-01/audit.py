"""Independently check affinity transition and resumed user context on the expected CPU."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import struct

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
MARKER = 0x534d50535553504e


def registers(text):
    """Bind fields to the debugger-selected CPU in each captured register view."""
    views = []
    parts = re.split(r"(?m)^CPU([01]):\n", text)
    for cpu, body in zip(parts[1::2], parts[2::2], strict=True):
        row = {"cpu": int(cpu)}
        for name in ("rip", "rdi", "rsi", "rbx", "rbp", "r15", "rsp", "cs"):
            match = re.search(rf"(?m)^{name}:\s*(?:0x)?([0-9a-f_]+)", body)
            assert match, (name, body)
            row[name] = int(match[1].replace("_", ""), 16)
        views.append(row)
    return views


def checkpoints(trace):
    """Decode CPU-indexed breakpoint order and retain separate views around the store."""
    parts = re.split(r"(?m)^\(([01])\) Breakpoint (\d+), (0x[0-9a-f]+) in [^\n]+\n", "\n".join(trace))
    stages = []
    for cpu, hit, address, block in zip(parts[1::4], parts[2::4], parts[3::4], parts[4::4], strict=True):
        views = registers(block)
        number = int(hit)
        expected = [] if number in (1, 2) else ([0, 1, 0, 1] if number == 6 else [0, 1])
        assert [row["cpu"] for row in views] == expected, views
        if views:
            assert views[int(cpu)]["rip"] == int(address, 16)
        stages.append({"break_cpu": int(cpu), "number": number, "address": int(address, 16),
                       "views": views, "raw": block})
    return stages


def code(stage, cpu, linked):
    """Check the selected observed code location and exact linked opcode."""
    pc = linked["pc"]
    found = re.search(rf"(?m)^\({cpu}\) \[0x[0-9a-f]+\] [0-9a-f]+:{pc:016x} .*?; ([0-9a-f]+)$", stage["raw"])
    assert found and found[1] == linked["bytes"], (linked, stage["raw"])


def audit_run(observed, memory, user, linked, cpu):
    """Require real ordered continuation and resident TCB field values."""
    move = cpu == 0
    ids = [1, 2, 4, 5, 6, 7, 8] if move else [1, 2, 4, 5, 7, 8]
    assert [stage["number"] for stage in observed] == ids
    assert [stage["break_cpu"] for stage in observed] == ([0] * (len(ids) - 1) + [cpu])
    start_ap, pre_sipi, before, entry = observed[:4]
    code(start_ap, 0, linked["ap_start"])
    code(pre_sipi, 0, linked["pre_sipi"])
    returned, endpoint = observed[-2:]
    for stage, name in ((before, "before_affinity"), (returned, "after_affinity"), (endpoint, "child_continue")):
        assert stage["address"] == user[name] and stage["views"][stage["break_cpu"]]["cs"] & 3 == 3
    start = before["views"][1]
    assert start["cs"] & 3 == 3 and user["child_loop"] <= start["rip"] < user["child_continue"]
    assert start["r15"] == MARKER and start["rsp"] == user["child_stack_top"]
    code(entry, 0, linked["entry"])
    request = entry["views"][0]
    tcb = request["rbx"]
    assert tcb >> 48 == 0xffff and request["rbp"] == cpu
    assert struct.unpack("<Q", bytes.fromhex(memory["old"])) == (1,)
    assert request["cs"] & 3 == 0
    if move:
        store = observed[4]
        for phase, name in ((0, "write"), (2, "written")):
            code(store, 0, linked[name])
            here = store["views"][phase]
            assert here["rip"] == linked[name]["pc"] and here["rbx"] == tcb and here["rbp"] == cpu
        assert struct.unpack("<Q", bytes.fromhex(memory["new"])) == (cpu,)
    else:
        assert "new" not in memory
    actual = endpoint["views"][cpu]
    assert actual["r15"] == start["r15"] and actual["rsp"] == start["rsp"]
    assert struct.unpack("<7Q", bytes.fromhex(memory["status"])) == (0,) * 7
    return {"tcb": hex(tcb), "source_cpu": 1, "destination_argument": cpu, "old_affinity": 1, "after_store_affinity": cpu if move else None,
            "affinity_store": move,
            "end_cpu": endpoint["break_cpu"], "child_marker": hex(actual["r15"]), "carried_stack": hex(actual["rsp"])}


def refused(stages, memory, user, linked, cpu):
    """Refuse inconsistent identity, affinity and continuation claims offline."""
    labels = ("wrong-argument", "wrong-original-affinity", "wrong-endpoint-core", "wrong-inherited-register",
              "wrong-store-target" if cpu == 0 else "unexpected-store")
    refused_labels = []
    for label in labels:
        duplicated, words = deepcopy(stages), memory.copy()
        if label == "wrong-argument":
            duplicated[3]["views"][0]["rbp"] ^= 1
        elif label == "wrong-original-affinity":
            words["old"] = bytes(8).hex()
        elif label == "wrong-endpoint-core":
            duplicated[-1]["break_cpu"] ^= 1
        elif label == "wrong-inherited-register":
            duplicated[-1]["views"][cpu]["r15"] ^= 1
        elif label == "wrong-store-target":
            duplicated[4]["views"][0]["rbx"] ^= 0x800
        else:
            words["new"] = bytes(8).hex()
        try:
            audit_run(duplicated, words, user, linked, cpu)
        except AssertionError:
            refused_labels.append(label)
        else:
            raise AssertionError(f"accepted {label}")
    return refused_labels



def startup(log):
    """Check the final kernel AP episode separately from the firmware trampoline."""
    last = max(i for i, line in enumerate(log) if "Deliver INIT IPI" in line)
    kernel = log[last:]
    reset, = [i for i, line in enumerate(kernel) if "cpu software reset" in line]
    sipi, = [i for i, line in enumerate(kernel) if "Deliver Start Up IPI" in line]
    accepted, = [i for i, line in enumerate(kernel) if "CPU 1 started up at 0100:00000000 by APIC" in line]
    assert 0 <= reset < sipi < accepted
    return {"init_tick": int(kernel[0][:11]), "reset_tick": int(kernel[reset][:11]),
            "sipi_tick": int(kernel[sipi][:11])}


def audit(raw):
    """Check both ordinary requests on the same kernel subject."""
    assert raw["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert raw["startup_protocol_sha256"] == sha256((HERE / "startup-protocol.json").read_bytes()).hexdigest()
    assert set(raw["runs"]) == set(PLAN["cases"])
    results = {}
    for name, cpu in PLAN["cases"].items():
        run = raw["runs"][name]
        assert run["media"]["kernel"] == PLAN["kernel_sha256"]
        stages = checkpoints(run["trace"])
        result = audit_run(stages, run["memory"], run["user"], raw["linked"], cpu)
        result["observer_startup"] = startup(run["apic_log"])
        result["refusals"] = refused(stages, run["memory"], run["user"], raw["linked"], cpu)
        results[name] = result
    assert results["migrate"]["tcb"] == results["keep"]["tcb"]
    return results


def stable(raw):
    """Exclude only the ISO pack timestamp-dependent hash from repeat comparison."""
    scoped = deepcopy(raw)
    for run in scoped["runs"].values():
        del run["media"]["iso"]
    return scoped


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    parser.add_argument("--compare", type=Path)
    args = parser.parse_args()
    record = json.loads(args.raw.read_bytes())
    outcome = audit(record)
    if args.compare:
        other = json.loads(args.compare.read_bytes())
        assert stable(record) == stable(other) and outcome == audit(other)
    print(json.dumps(outcome, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
