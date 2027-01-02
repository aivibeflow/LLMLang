"""Rebuild row memberships from the historical tree, using GNU gzip and numeric CSV."""
import csv
import io
import json
import struct
import subprocess
import sys
from collections import Counter, defaultdict
from copy import deepcopy
from hashlib import sha256
from pathlib import Path

if not __debug__:
    raise RuntimeError("checks required")


def unique(pairs):
    obj = dict(pairs)
    assert len(obj) == len(pairs)
    return obj


def read(data):
    return json.loads(data, object_pairs_hook=unique)


def git(*args):
    return subprocess.check_output(["git", "--no-lazy-fetch", *args])


def rows(data):
    for fields in csv.reader(io.TextIOWrapper(io.BytesIO(data), encoding="ascii"), strict=True):
        numbers = list(map(int, fields))
        assert list(map(str, numbers)) == fields
        yield numbers


pin = read(Path(__file__).with_name("pins.json").read_bytes())
rev = pin["source"]
assert git("rev-parse", rev + ":research").decode().strip() == pin["tree"]
meta = pin["previous"] + ":research/research-management/RT-00/"
inventory = git("show", meta + "CLAIM-INVENTORY-01/inventory.jsonl")
ledger = read(git("show", meta + "LANGUAGE-RESIDUAL-01/ledger.json"))
assert ledger["base"] == rev
paths = {p for p in git("ls-tree", "-r", "--full-tree", "--name-only", rev, "research")
         .decode().splitlines() if p.endswith(".csv.gz")}
assert len(paths) == 16 and paths == set(pin["tables"])
assert {r[1]: r[2] for r in map(read, inventory.splitlines())
        if r[4] == "artifact-pending" and r[1] in paths} == pin["tables"]
expected = {}
summary = {}
for t, number in zip(("T07", "T08", "T10", "T20"), (88, 90, 94, 110)):
    s = pin["studies"][t]
    doc = ledger["documents"][number - 1]
    assert s["number"] == number and doc["path"] == s["report"]
    assert s["inputs"][doc["path"]] == doc["blob"]
    for p, oid in s["inputs"].items():
        assert git("rev-parse", rev + ":" + p).strip().decode() == oid
    hashes, tables = {}, {}
    for path in sorted(paths):
        if "/" + t + "-" not in path:
            continue
        assert path.startswith(s["folder"] + "/generated/")
        name = Path(path).name.split(".")[0]
        packed = git("show", rev + ":" + path)
        raw = subprocess.check_output(["/usr/bin/gzip", "-dc"], input=packed)
        oid = git("rev-parse", rev + ":" + path).strip().decode()
        assert oid == pin["tables"][path]
        hashes[name] = [oid, sha256(packed).hexdigest(), sha256(raw).hexdigest()]
        tables[name] = raw
    ref = tables.pop("reference")
    inp = None if t == "T07" else tables.pop("inputs" if t == "T08" else "input")
    assert len(tables) == (3 if t == "T10" else 2)
    claims = {}
    for variant, data in tables.items():
        found, members = {}, defaultdict(bytearray)
        summary[t + "/" + variant] = stats = Counter()
        reply = {"T07": 1, "T08": 2, "T10": 2, "T20": 4}[t]
        for i, (a, b, c) in enumerate(zip(rows(inp or ref), rows(ref), rows(data), strict=True), 1):
            if t == "T07":
                assert a[:6] == c[:6]
                a, b, c = a[:6], b[6:], c[6:]
            if t == "T20":
                assert len(a) in (42, 120) and len(b) == len(a) - 3
            else:
                assert len(a) in {"T07": [6], "T08": [23], "T10": [5, 7, 9, 11]}[t]
                assert len(b) == {"T07": 5, "T08": 18, "T10": 22}[t]
            assert len(b) == len(c)
            changes = [j + 1 for j in range(len(b)) if b[j] - c[j]]
            stats["equal" if not changes else "hidden" if b[:reply] == c[:reply] else "visible"] += 1
            k = "%d/%s" % (len(a), ",".join(map(str, changes)))
            if k not in found:
                found[k] = [i, [a, b, c]]
            members[k].extend(struct.pack(">Q", i))
        claims[variant] = {k: [len(v) // 8, found[k][0], sha256(v).hexdigest(), found[k][1]]
                           for k, v in members.items()}
    expected[t] = dict(rows=ref.count(b"\n"), claims=claims, hashes=hashes, number=number)


def check(obj):
    assert json.dumps(obj, sort_keys=True) == json.dumps(expected, sort_keys=True)


for path in sys.argv[1:]:
    check(read(Path(path).read_bytes()))
assert len(sys.argv) == 3
for change in range(9):
    bad = deepcopy(expected)
    study = bad["T07"]
    claims = study["claims"]["sale_restock"]
    key = next(iter(claims))
    v = claims[key]
    if change == 0:
        del bad["T20"]
    elif change == 1:
        del claims[key]
    elif change == 2:
        claims[key + ",999"] = claims.pop(key)
    elif change == 3:
        v[0] += 1
    elif change == 4:
        v[1] += 1
    elif change == 5:
        v[2] = "0" * 64
    elif change == 6:
        v[3][2][0] += 1
    elif change == 7:
        study["number"] = 90
    else:
        study["hashes"]["reference"] = study["hashes"]["sale_restock"]
    try:
        check(bad)
    except AssertionError:
        continue
    raise RuntimeError(change)
print(json.dumps(dict(controls=9, outcomes=summary), sort_keys=True))
