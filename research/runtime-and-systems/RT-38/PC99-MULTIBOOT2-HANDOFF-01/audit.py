"""Recompute observed Multiboot2 receipt facts without importing the replay parser."""

import argparse
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def word(raw, offset, size=4):
    """Read one little-endian field from the archived block."""
    return int.from_bytes(raw[offset:offset + size], "little")


def audit_profile(name, row, load):
    """Connect raw tag bytes, earlier exact PT_LOAD intervals and module identity."""
    raw = bytes.fromhex(row["boot_info_hex"])
    assert word(raw, 0) == len(raw) == 1256
    assert word(raw, 4) == 0
    assert sha256(raw).hexdigest() == row["boot_info_sha256"]
    tags = []
    for tag in row["metadata"]["tags"]:
        offset = tag["offset"]
        assert offset == (8 if not tags else (tags[-1][0] + tags[-1][2] + 7) & ~7)
        assert offset % 8 == 0
        kind, size = word(raw, offset), word(raw, offset + 4)
        assert (kind, size) == (tag["type"], tag["bytes"])
        tags.append((offset, kind, size))
    assert len(tags) == 12
    assert tags[-1] == (len(raw) - 8, 0, 8)
    module, = [offset for offset, kind, size in tags if kind == 3 and size == 17]
    module_interval = [word(raw, module + 8), word(raw, module + 12)]
    assert raw[module + 16] == 0
    map_start, map_size = next((offset, size) for offset, kind, size in tags if kind == 6)
    assert word(raw, map_start + 8) == 24 and word(raw, map_start + 12) == 0
    by_offset = range(map_start + 16, map_start + map_size, 24)
    map_rows = []
    for offset in by_offset:
        first, count, kind = word(raw, offset, 8), word(raw, offset + 8, 8), word(raw, offset + 16)
        assert count and word(raw, offset + 20) == 0
        map_rows.append({"start": first, "end": first + count, "type": kind})
    assert len(map_rows) == 6
    assert map_rows == row["metadata"]["memory_map"]
    usable = [(entry["start"], entry["end"]) for entry in map_rows if entry["type"] == 1]
    assert row["entry"] == load["registers"]
    assert row["media"] == load["media"]
    start = row["entry"]["rbx"]
    info_interval = [start, start + len(raw)]
    assert start % 8 == 0
    segments = [[segment["physical"], segment["physical"] + segment["memory_bytes"]]
                for segment in load["segments"]]
    regions = [info_interval, module_interval, *segments]
    for left, right in combinations(regions, 2):
        assert min(left[1], right[1]) <= max(left[0], right[0]), (name, left, right)
    assert all(any(lo <= start < stop <= hi for lo, hi in usable) for start, stop in regions)
    module_bytes = module_interval[1] - module_interval[0]
    assert module_bytes == 12 * 1024**2 == row["module_ram"]["matched_bytes"] == row["media"]["probe_bytes"]
    assert row["module_ram"]["sha256"] == row["media"]["probe_sha256"]
    assert set(row["offline_refusals"]) == {"information extent", "missing terminator", "module extent", "load overlap"}
    return {"tags": len(tags), "memory_entries": len(map_rows), "info": info_interval,
            "module": module_interval, "module_bytes": module_bytes, "ranges_checked": len(regions),
            "offline_refusals": len(row["offline_refusals"])}


def main():
    """Check archive binding and emit independently recomputed figures."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", nargs="?", type=Path, default=HERE / "evidence.json")
    receipt = json.loads(parser.parse_args().receipt.read_text())
    load_path = HERE.parent / "SEL4-X64-LOADER-MATERIAL-01/evidence.json"
    assert sha256(load_path.read_bytes()).hexdigest() == receipt["research_inputs_sha256"][
        "SEL4-X64-LOADER-MATERIAL-01/evidence.json"]
    load = json.loads(load_path.read_text())["profiles"]
    audited = {name: audit_profile(name, row, load[name]) for name, row in receipt["profiles"].items()}
    assert len({row["boot_info_sha256"] for row in receipt["profiles"].values()}) == 2
    print(json.dumps(audited, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
