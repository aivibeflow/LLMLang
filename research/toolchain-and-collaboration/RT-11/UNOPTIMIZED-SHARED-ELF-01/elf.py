"""Read ELF64 file extents and compare them against the GNU reader."""
from hashlib import sha256
from itertools import groupby
import re
from struct import unpack_from
import subprocess


def digest(content):
    return sha256(content).hexdigest()


def inspect(path, readelf):
    raw = path.read_bytes()
    assert raw[:7] == b"\x7fELF\x02\x01\x01"
    elf_type, machine, _, _, phpos, shpos, _, _, phsize, phcount, shsize, shcount, names = unpack_from(
        "<HHIQQQIHHHHHH", raw, 16,
    )
    assert (elf_type, machine, phsize, shsize) == (3, 62, 56, 64)
    sections = [unpack_from("<IIQQQQIIQQ", raw, shpos + i * shsize) for i in range(shcount)]
    names_pos = sections[names][4]
    sections = [{
        "name": raw[names_pos + entry[0]:raw.index(0, names_pos + entry[0])].decode("ascii"),
        "offset": entry[4], "size": entry[5], "nobits": entry[1] == 8,
        "allocated": bool(entry[2] & 2),
    } for entry in sections]
    extents = []
    for i in range(phcount):
        kind, flags, offset, virtual, _, size, memory, alignment = unpack_from(
            "<IIQQQQQQ", raw, phpos + i * phsize,
        )
        if kind == 1:
            extents.append([offset, size, virtual, memory, flags, alignment])
    independent = subprocess.check_output([readelf, "-W", "-S", "-l", "-n", str(path)], text=True)
    shown = re.findall(r"^\s*\[\s*([1-9][0-9]*)\]\s+(\S+)\s+\S+\s+[\da-f]+\s+([\da-f]+)\s+([\da-f]+)", independent, re.M)
    assert [(int(i), n, int(o, 16), int(s, 16)) for i, n, o, s in shown] == [
        (i, row["name"], row["offset"], row["size"]) for i, row in enumerate(sections) if i
    ]
    segments = re.findall(r"^\s+LOAD\s+(0x[\da-f]+)\s+(0x[\da-f]+)\s+0x[\da-f]+\s+(0x[\da-f]+)\s+(0x[\da-f]+)", independent, re.M)
    assert [[int(o, 16), int(s, 16), int(v, 16), int(m, 16)] for o, v, s, m in segments] == [
        entry[:4] for entry in extents
    ]
    note, = re.findall(r"Build ID: ([0-9a-f]+)", independent)
    assert bytes.fromhex(note) in raw
    return raw, {
        "bytes": len(raw), "sha256": digest(raw), "build_id": note, "load_extents": extents,
        "sections": [row | {"sha256": None if row["nobits"] else digest(
            raw[row["offset"]:row["offset"] + row["size"]]
        )} for row in sections],
    }


def literal_source_locations(binary, source):
    raw, artifact = binary
    needle = source.encode()
    offsets = [match.start() for match in re.finditer(re.escape(needle), raw)]
    return [{
        "offset": offset,
        "sections": [row["name"] for row in artifact["sections"]
                     if not row["nobits"] and row["offset"] <= offset
                     and offset + len(needle) <= row["offset"] + row["size"]],
    } for offset in offsets]


def sections_by_name(artifact):
    return {s["name"]: (s["size"], s["sha256"]) for s in artifact["sections"]}


def compare(left, right):
    left_raw, a = left
    right_raw, b = right
    changed = [[], []]
    for i, (x, y) in enumerate(zip(left_raw, right_raw)):
        if x != y:
            changed[0].append(i)
            changed[1].append(i)
    paired = len(changed[0])
    for points, raw in zip(changed, (left_raw, right_raw)):
        points.extend(range(min(len(left_raw), len(right_raw)), len(raw)))
    sections_a, sections_b = sections_by_name(a), sections_by_name(b)
    spans = []
    for _, group in groupby(enumerate(changed[0][:paired]), lambda item: item[1] - item[0]):
        _, start = next(group)
        stop = max((point for _, point in group), default=start) + 1
        spans.append({"offset": start, "left_hex": left_raw[start:stop].hex(),
                      "right_hex": right_raw[start:stop].hex()})
    ranges = [
        [sum(offset <= i < offset + size for i in points) for offset, size, *_ in obj["load_extents"]]
        for points, obj in zip(changed, (a, b))
    ]
    return {
        "equal": left_raw == right_raw, "paired_differing_bytes": paired, "paired_changed_spans": spans,
        "left_unpaired_bytes": len(changed[0]) - paired, "right_unpaired_bytes": len(changed[1]) - paired,
        "changed_sections": sorted(name for name in sections_a.keys() | sections_b.keys()
                                   if sections_a.get(name) != sections_b.get(name)),
        "changed_positions_by_load_segment": ranges,
        "same_load_extents": a["load_extents"] == b["load_extents"],
        "same_build_id": a["build_id"] == b["build_id"],
    }
