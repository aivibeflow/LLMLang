"""Separate loaded STM32 bytes from checkout-dependent debug metadata."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import struct


def digest(data):
    """Encode an exact artifact or segment identity."""
    return sha256(data).hexdigest()


def loaded_segments(data):
    """Identify the file-backed image and memory extent of each ARM load segment."""
    header = struct.unpack_from("<16sHHIIIIIHHHHHH", data)
    assert header[0][:6] == b"\x7fELF\x01\x01" and header[2] == 40
    segments = []
    for index in range(header[10]):
        offset = header[5] + index * header[9]
        kind, start, virtual, physical, length, memory, flags, align = struct.unpack_from("<8I", data, offset)
        if kind == 1:
            segment = data[start:start + length]
            assert len(segment) == length and length <= memory
            segments.append({"virtual": virtual, "physical": physical, "file_bytes": length,
                             "memory_bytes": memory, "flags": flags, "alignment": align,
                             "sha256": digest(segment)})
    assert segments
    return segments


def compare(first, second):
    """Require identical mapped code and data and preserve raw identity differences."""
    observations = {}
    for target in ("f1", "f4"):
        images = [(root / target / "dma.elf").read_bytes() for root in (first, second)]
        maps = [(root / target / "dma.map").read_bytes() for root in (first, second)]
        left, right = map(loaded_segments, images)
        assert left == right
        non_debug_lines = [[line for line in content.splitlines() if b".debug_line_str" not in line]
                           for content in maps]
        assert non_debug_lines[0] == non_debug_lines[1]
        observations[target] = {"elf_sha256": [digest(data) for data in images],
                                "map_sha256": [digest(data) for data in maps],
                                "load_segments": left}
    return observations


def main():
    """Compare target directories built with the same pinned tools."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("isolated", type=Path)
    parser.add_argument("primary", type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(args.isolated, args.primary), sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
