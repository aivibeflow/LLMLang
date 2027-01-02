"""Inspect an exact linked ESP-IDF application and its DMA buffer placement."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import struct
import subprocess


def identify(path):
    """Record exact bytes without retaining the whole build directory."""
    return {"bytes": path.stat().st_size, "sha256": sha256(path.read_bytes()).hexdigest()}


def load_regions(data):
    """Read 32-bit little-endian ESP32 ELF program headers independently."""
    assert data[:7] == b"\x7fELF\x01\x01\x01"
    _, kind, machine, _, entry, table, _, _, _, stride, count, _, _, _ = struct.unpack_from(
        "<16sHHIIIIIHHHHHH", data
    )
    assert kind == 2 and machine == 94 and stride == 32
    rows = []
    for index in range(count):
        kind, file_offset, address, physical, file_bytes, memory_bytes, flags, alignment = struct.unpack_from(
            "<8I", data, table + index * stride
        )
        if kind == 1:
            content = data[file_offset:file_offset + file_bytes]
            assert memory_bytes >= file_bytes and len(content) == file_bytes
            rows.append({"address": address, "physical": physical, "file_bytes": file_bytes,
                         "memory_bytes": memory_bytes, "flags": flags, "alignment": alignment,
                         "file_sha256": sha256(content).hexdigest()})
    return entry, rows


def buffer_symbol(symbols, sections):
    """Check the exact local object spelling and find its owning section."""
    matches = re.findall(
        r"(?m)^\s*\d+:\s+([a-fA-F0-9]+)\s+(\d+)\s+OBJECT\s+LOCAL\s+DEFAULT\s+(\d+)\s+buffers\s*$",
        symbols,
    )
    (address_hex, width, section_index), = matches
    address, length = int(address_hex, 16), int(width)
    assert length == 72 and address % 4 == 0
    section = re.search(rf"(?m)^\s*\[\s*{section_index}\]\s+(\S+)", sections).group(1)
    return {"name": "buffers", "address": address, "bytes": length, "section": section}


def map_region(layout, symbol):
    """Check the linked map's internal DRAM region and fixture symbol range."""
    header = layout.split("Memory Configuration", 1)[1].split("Linker script and memory map", 1)[0]
    match = re.search(r"(?m)^\s*dram0_0_seg\s+(0x[0-9a-f]+)\s+(0x[0-9a-f]+)\b", header)
    origin, length = (int(value, 16) for value in match.groups())
    address, size = symbol["address"], symbol["bytes"]
    assert origin <= address and address + size <= origin + length
    assert symbol["section"].startswith(".dram0.")
    return {"name": "dram0_0_seg", "origin": origin, "bytes": length,
            "selection": match.group(0).strip(), "buffer_last_address": address + size - 1}


def main():
    """Bind ordinary output files to independent ELF and link-map observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("config", type=Path)
    parser.add_argument("readelf", type=Path)
    args = parser.parse_args()
    build = args.build
    image = build / "mcu_dma_replay.elf"
    maps = build / "mcu_dma_replay.map"
    symbols = subprocess.check_output([args.readelf, "-W", "-s", image], text=True)
    sections = subprocess.check_output([args.readelf, "-W", "-S", image], text=True)
    symbol = buffer_symbol(symbols, sections)
    entry, regions = load_regions(image.read_bytes())
    covering = [row for row in regions if row["address"] <= symbol["address"] and
                symbol["address"] + symbol["bytes"] <= row["address"] + row["memory_bytes"]]
    region, = covering
    assert region["flags"] & 2
    description = json.loads((build / "project_description.json").read_text())
    assert description["target"] == "esp32"
    files = (image, maps, args.config, build / "mcu_dma_replay.bin", build / "bootloader/bootloader.bin",
             build / "partition_table/partition-table.bin", build / "flasher_args.json")
    artifacts = {path.name: identify(path) for path in files}
    print(json.dumps({"target": "esp32", "entry": entry, "artifacts": artifacts, "buffer": symbol,
                      "map_region": map_region(maps.read_text(), symbol), "containing_load_region": region,
                      "load_segments": regions, "readelf": identify(args.readelf.resolve())},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
