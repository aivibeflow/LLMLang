"""Post-run cross-check of client-visible results. No protocol code imports."""
from pathlib import Path
from collections import Counter
import json
import struct

rows = [json.loads(line) for line in (Path(__file__).parent / "raw/attempts.jsonl").read_text().splitlines()]


def events(row, tag):
    return [e[2:] for e in row["events"] if e[1] == tag]


def decode(raw):
    data, *rc = struct.unpack("<8s11q", bytes.fromhex(raw))
    if rc[6] != -9 or rc[9] != 3 or data[4:7] != b"XYZ":
        raise ValueError("ELF close or fresh read")
    return [rc[3], data[1:2].decode() if rc[3] > 0 else ""]


if len(rows) != 21:
    raise ValueError("roster")
print("case q0 q1 native_leases elf_leases")
for native, elf in zip(rows[:10], rows[10:20]):
    left = {i: result[1] for i, result, _ in events(native, "done")}
    right = {i: decode(result[1]) for i, result, _ in events(elf, "done")}
    if left != right or native["case"] != elf["case"]:
        raise ValueError("profile mismatch")
    for row in (native, elf):
        settled = events(row, "settle") + events(row, "refusal")
        if len(settled) != 2 or any(pos != 1 or left[i] != res for i, res, pos in settled):
            raise ValueError("settlement")
        if Counter(e[0] for e in events(row, "release")) != Counter("q"+str(e[0]) for e in events(row, "lease")):
            raise ValueError("lease")
    print(native["case"], *(left[i][1] or left[i][0] for i in (0, 1)),
          len(events(native, "lease")), len(events(elf, "lease")))
direct = {i: raw for i, raw in events(rows[-1], "stdout")}
normal = {i: result[1] for i, result, _ in events(rows[10], "done")}
if direct != normal or len(direct) != 2:
    raise ValueError("direct ELF mismatch")
print("direct Linux matched", len(direct))
