"""Decode PC99 boot capabilities and check the source-independent two-core event ordering."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re
import struct

HERE = Path(__file__).resolve().parent
MARKER = 0x534D50524553554D
ORIGINAL = "60cee20b52506dea17826329f74380a636d3eb8498b68966a0d831e449e3e914"
FIELDS = {"rdi", "rsi", "rdx", "rip", "r15", "cs"}


def word(raw):
    """Decode a raw little-endian machine word."""
    return int.from_bytes(bytes.fromhex(raw), "little")


def stages(record):
    """Bind actual CPU-prefixed breakpoints and register blocks to exact linked addresses."""
    observed = []
    selected = None
    for line in record["trace"]:
        match = re.fullmatch(r"\(([01])\) Breakpoint (\d+), (0x[0-9a-f]+) in .+", line)
        if match:
            observed.append({"cpu": int(match[1]), "number": int(match[2]), "address": int(match[3], 16),
                             "views": {}})
            selected = None
            continue
        core = re.fullmatch(r"CPU([01]):", line)
        if core:
            read_cpu = int(core[1])
            assert observed and read_cpu not in observed[-1]["views"]
            selected = observed[-1]["views"][read_cpu] = {"read_cpu": read_cpu}
            continue
        reg = re.match(r"^(rdi|rsi|rdx|rip|r15|cs):\s*(?:0x)?([0-9a-f_]+)", line)
        assert reg and selected is not None and reg[1] not in selected, line
        selected[reg[1]] = int(reg[2].replace("_", ""), 16)
    names = {1: "_start", 2: "setup_failed", 3: "before_resume", 4: "mask", 5: "dispatch",
             6: "receiver", 7: "after_resume", 8: "child_marker"}
    addresses = record["user_symbols"] | record["kernel_sites"]
    named = {}
    for stop in observed:
        name = names[stop["number"]]
        assert name not in named and stop["views"].keys() == {0, 1}
        assert all(FIELDS <= view.keys() for view in stop["views"].values())
        actual = stop["views"][stop["cpu"]]
        assert stop["address"] == actual["rip"] == addresses[name]
        assert actual["cs"] & 3 == (0 if name in record["kernel_sites"] else 3)
        named[name] = {"cpu": stop["cpu"], **actual, "other": stop["views"][1 - stop["cpu"]]}
    return named


def bootinfo(record, limit):
    """Count ordinary, TCB-sized descriptors from the raw BootInfo page."""
    header = bytes.fromhex(record["raw"]["bootinfo"])
    empty, untyped, start, stride, bits, device, tcb, capacity = struct.unpack(
        "<8Q", bytes.fromhex(record["bootinfo_layout"]))
    assert (empty, untyped, start, stride, bits, device, tcb, capacity) == (40, 152, 168, 16, 8, 9, 11, limit)
    assert len(header) == 4096
    first, end = struct.unpack_from("<2Q", header, untyped)
    empty_first, empty_end = struct.unpack_from("<2Q", header, empty)
    assert 0 < first < end <= empty_first < empty_end and end - first <= limit
    ordinary, eligible = 0, 0
    for index in range(end - first):
        offset = start + stride * index
        size, kind = header[offset + bits], header[offset + device]
        assert size < 64 and kind in (0, 1)
        ordinary += kind == 0
        eligible += kind == 0 and size >= tcb
    return {"descriptors": end - first, "ordinary_ram": ordinary, "fits_tcb": eligible}


def status(record, boot, name, required):
    """Check the ordinary API's setup outcome separately from the interrupt evidence."""
    raw = record["raw"]
    assert word(raw[f"{name}-probe_stage"]) == required
    assert word(raw[f"{name}-probe_assertion_line"]) == 0
    assert word(raw[f"{name}-ram_untypeds"]) == boot["ordinary_ram"]
    assert word(raw[f"{name}-tcb_sized_ram_untypeds"]) == boot["fits_tcb"]
    outcome = struct.unpack("<6Q", bytes.fromhex(raw[f"{name}-probe_status"]))
    assert outcome[:required] == (0,) * required


def remote_flow(stops, vector):
    """Require CPU0 publication, CPU1 delivery and CPU1 user execution in causal order."""
    names = list(stops)
    assert names[:4] == ["_start", "before_resume", "mask", "dispatch"]
    assert set(names[4:]) == {"receiver", "child_marker", "after_resume"}
    assert names.index("receiver") < names.index("child_marker")
    primary = {"_start", "before_resume", "mask", "dispatch", "after_resume"}
    for name, sample in stops.items():
        assert sample["cpu"] == sample["read_cpu"] == (0 if name in primary else 1)
    assert stops["mask"]["rsi"] == 2
    dispatch = stops["dispatch"]
    assert (dispatch["rdi"], dispatch["rsi"], dispatch["rdx"]) == (vector, 2, 0)
    assert stops["child_marker"]["r15"] == MARKER
    return {"send_mask": 2, "vector": vector, "sender_cpu": 0,
            "receiver_cpu": 1, "child_cpu": 1, "observed_order": names}


def refusal_controls(stops, vector):
    """Reject three falsifying changes to archived evidence without changing the target."""
    refused = []
    for site, field, replacement in (("dispatch", "rsi", 1), ("receiver", "cpu", 0), ("child_marker", "r15", 0)):
        changed = deepcopy(stops)
        changed[site][field] = replacement
        try:
            remote_flow(changed, vector)
        except AssertionError:
            refused.append(f"{site}-{field}")
        else:
            raise AssertionError(f"accepted corrupted {site}.{field}")
    return refused


def audit(record):
    """Require exact profile identity, an original setup refusal, and a matched local control."""
    assert record["protocol_sha256"] == sha256((HERE / "protocol.json").read_bytes()).hexdigest()
    assert record["source"]["regular_files"] == 1010 and record["vector"] == 159
    assert record["runs"].keys() == {"original", "local", "remote"}
    cfg50, cfg128 = (record["kernel_settings"][str(limit)] for limit in (50, 128))
    assert len(cfg50) == len(cfg128) == 180 and cfg50["MAX_NUM_BOOTINFO_UNTYPED_CAPS"] == "50"
    assert cfg128 == cfg50 | {"MAX_NUM_BOOTINFO_UNTYPED_CAPS": "128"}
    assert cfg128["MAX_NUM_NODES"] == "2" and cfg128["NUM_DOMAINS"] == "1" and cfg128["ENABLE_SMP_SUPPORT"]
    original, local, remote = (record["runs"][name] for name in ("original", "local", "remote"))
    assert original["media"]["kernel"] == ORIGINAL
    assert local["media"]["kernel"] == remote["media"]["kernel"] != ORIGINAL
    assert local["media"]["image"] != remote["media"]["image"]
    assert all(run["nodes"] == [[0, 0], [1, 1]] for run in (original, local, remote))
    original_boot = bootinfo(original, 50)
    status(original, original_boot, "before", 0)
    assert original_boot == {"descriptors": 50, "ordinary_ram": 0, "fits_tcb": 0}
    old_stops = stages(original)
    assert list(old_stops) == ["_start", "setup_failed"] and all(s["cpu"] == 0 for s in old_stops.values())
    local_boot, remote_boot = (bootinfo(run, 128) for run in (local, remote))
    assert local_boot == remote_boot and remote_boot["fits_tcb"] > 0
    for run in (local, remote):
        status(run, remote_boot, "before", 5)
        status(run, remote_boot, "after", 6)
    local_stops = stages(local)
    assert list(local_stops) == ["_start", "before_resume", "mask", "after_resume"]
    assert all(stop["cpu"] == 0 for stop in local_stops.values()) and local_stops["mask"]["rsi"] == 0
    assert local["kernel_sites"] == remote["kernel_sites"]
    remote_stops = stages(remote)
    observed_idle = []
    for run, stops in ((remote, remote_stops), (local, local_stops)):
        peer = stops["before_resume"]["other"]
        idle = run["kernel_sites"]["ap_idle"]
        assert peer["read_cpu"] == 1 and peer["cs"] & 3 == 0 and peer["rip"] in (idle, idle + 1)
        observed_idle.append(hex(peer["rip"]))
    result = remote_flow(remote_stops, record["vector"]) | {"ap_before_resume_rip": observed_idle[0]}
    return {"original": original_boot, "capacity128": remote_boot, "local_mask": 0, "remote": result,
            "remote_refusals": refusal_controls(remote_stops, record["vector"]),
            "kernel_sha256": remote["media"]["kernel"]}


def comparable(record):
    """Allow media directory timestamps while comparing all execution and payload facts."""
    copy = deepcopy(record)
    for run in copy["runs"].values():
        del run["media"]["iso"]
    return copy


def main():
    """Audit the checkpoints and optionally compare a second full ordinary boot."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    parser.add_argument("--compare", type=Path)
    args = parser.parse_args()
    record = json.loads(args.raw.read_bytes())
    result = audit(record)
    if args.compare:
        assert comparable(record) == comparable(json.loads(args.compare.read_bytes()))
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
