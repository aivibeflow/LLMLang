"""Locate reproducible T41 ELF content and per-build diagnostic path differences."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import struct

PATH = re.compile(rb"/tmp/\.tmp[A-Za-z0-9]{6}/package\.rs\x00")


def sections(raw):
    """Read selected ELF file extents using the original section table."""
    header = struct.unpack_from("<16sHHIQQQIHHHHHH", raw)
    assert header[0][:7] == b"\x7fELF\x02\x01\x01"
    offset, width, count, names = (header[index] for index in (6, 11, 12, 13))
    rows = [struct.unpack_from("<IIQQQQIIQQ", raw, offset + i * width) for i in range(count)]
    start = rows[names][4]
    return {raw[start + name:raw.index(0, start + name)].decode(): (begin, begin + size)
            for name, kind, _, _, begin, size, *_ in rows if kind != 8}


def main():
    """Compare exact images while checking the scope of any data difference."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("images", type=Path, nargs=2)
    args = cli.parse_args()
    left, right = (gzip.decompress(path.read_bytes()) for path in args.images)
    layout = sections(left)
    assert len(left) == len(right) and layout == sections(right)
    note = layout[".note.gnu.build-id"]
    rodata = layout[".rodata"]
    first, = PATH.finditer(left, *rodata)
    second, = PATH.finditer(right, *rodata)
    assert first.span() == second.span()
    path = first.span()
    regions = {".note.gnu.build-id": note, "diagnostic_source_path": path}
    changed = Counter()
    for offset, (a, b) in enumerate(zip(left, right, strict=True)):
        if a != b:
            section, = (name for name, (start, stop) in regions.items() if start <= offset < stop)
            changed[section] += 1
    print(json.dumps({
        "artifact_sha256": [sha256(image).hexdigest() for image in (left, right)],
        "bytes_per_artifact": len(left), "changed_bytes": changed,
        "allowed_site_offsets": regions, "other_byte_differences": 0,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
