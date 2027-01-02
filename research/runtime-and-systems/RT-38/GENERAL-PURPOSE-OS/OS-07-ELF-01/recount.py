"""Decode the saved wire records without launching the client or importing Unicorn."""

import json
from hashlib import sha256
from pathlib import Path


here = Path(__file__).resolve().parent
raw = here / "raw"
meta = json.loads((raw / "run.json").read_bytes())
assert meta["revision"] == "129eb1e810244126a747f33eb811eaa15c80a6ac"
assert len(meta["runs"]) == 3
for command in meta["runs"]:
    assert command["exit"] == 0 and not (raw / command["stderr"]).read_bytes()
    for name, digest in command["sha256"].items():
        assert sha256((raw / name).read_bytes()).hexdigest() == digest


def read(name):
    return list(map(json.loads, (raw / (name + ".jsonl")).read_bytes().splitlines()))


checks = read("checks")
assert len(checks) == 24 and len({x["control"] for x in checks[2:]}) == 22
elf = json.loads((here / "fixture.json").read_bytes())["image"]
elapsed = {"linux": 0, "service": 0}
for index, label in enumerate(("first", "clean")):
    lines = read(label)
    assert len(lines) == 9 and lines[0]["source"]["revision"] == meta["revision"]
    for name, digest in lines[0]["source"]["hashes"].items():
        assert sha256((here / name).read_bytes()).hexdigest() == digest
    assert lines[3]["image"] == elf and lines[-1] == {"cleanup": True}
    total = 0
    for start, specimen in ((4, "414243"), (6, "51005a")):
        pair = {x["arm"]: x for x in lines[start:start+2]}
        data = bytes.fromhex(specimen)
        packet = bytes.fromhex(pair["linux"]["result"]["stdout"])
        assert len(packet) == 176
        for arm in elapsed:
            obs = pair[arm]
            assert obs["image"] == obs["final"] == elf
            assert obs["specimen"] == obs["after"] == specimen
            assert obs["result"]["exits"] == [0] and obs["result"]["stderr"] == ""
            assert bytes.fromhex(obs["result"]["stdout"]) == packet
            elapsed[arm] += obs["elapsed"]
            total += obs["elapsed"]
        payload = bytearray(b"~"*8)
        for slot, offset in [(0, 0), (1, 2), (2, 1), (5, 2)]:
            payload[slot] = data[offset]
        assert packet[160:168] == payload
        assert int.from_bytes(packet[168:], "little") == 168
        returns = [int.from_bytes(packet[n:n+8], "little", signed=True) for n in range(0, 160, 8)]
        trace = pair["service"]["result"]["trace"]
        assert len(trace) == 23 and [x[2] for x in trace] == returns + [168, 8, None]
        assert [value for value in returns if value < 0] == [-2, -14, -9, -9, -9]
        position = 0
        for _, (nr, fd, *_), answer, slots in trace:
            if nr == 0 and answer > 0:
                position += answer
            if nr == 8:
                assert answer == position
            assert all(v == position for _, v in slots)
        assert position == 3 and not trace[-1][3]
        left, right = pair["linux"]["elapsed"], pair["service"]["elapsed"]
        print(label, specimen, payload.hex(), left, right, right-left)
    assert checks[index] == dict(label=label, pairs=2, elapsed_ns=total)
print("arm ns", elapsed, "command ns", sum(r["elapsed_ns"] for r in meta["runs"]))
