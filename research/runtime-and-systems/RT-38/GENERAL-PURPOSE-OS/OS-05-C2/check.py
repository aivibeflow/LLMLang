"""Compare archived postconditions with an ordinal ledger, without invoking host.py."""
import copy
import json
from pathlib import Path
import sys
from pin import provenance

# First observed step, object, Linux descriptor access mode.
GRANTS = {"old": (1, "original", 2), "peer": (2, "sibling", 0),
          "reader": (7, "replacement", 0), "peer2": (8, "sibling", 0),
          "writer": (13, "replacement", 2)}


def verify(rows, meta):
    requests = json.loads(Path("fixture.json").read_text())["steps"]
    if len(rows) != 16 or len(requests) != 16:
        raise ValueError("count")
    results = [0, 0, 0, "EACCES", 0, "EACCES", 0, 0, 1, "EBADF", 0, "EBADF", 0, 1, 1, "EBADF"]
    ids = {}
    for n, row in enumerate(rows, 1):
        expected = {}
        for h, (begin, obj, access) in GRANTS.items():
            if n < begin:
                continue
            key = row["handles"][h][:2]
            if len(key) != 2 or any(type(x) != int or x < 0 for x in key):
                raise ValueError("identity")
            ids.setdefault(obj, key)
            if obj == "original":
                mode = 0o600 if n < 3 else 0o400
                links = int(n < 5)
                data = "ABC" if n < 9 else ("LBC" if n < 15 else "QBC")
            elif obj == "replacement":
                mode, links = (0o400 if n < 11 else 0o600), 1
                data = "DEF" if n < 14 else "PEF"
            else:
                mode, links, data = 0o600, 1, "XYZ"
            expected[h] = ids[obj] + [mode, links, access, data]
        if len({tuple(v) for v in ids.values()}) != len(ids):
            raise ValueError("collapsed objects")
        want = dict(meta, step=n, request=requests[n-1], result=results[n-1], handles=expected)
        if json.dumps(row, sort_keys=True) != json.dumps(want, sort_keys=True):
            raise ValueError(f"step {n}")


def controls(rows):
    yield "omit", rows[:-1]
    yield "duplicate", rows + rows[-1:]
    yield "order", rows[1:2] + rows[:1] + rows[2:]
    edits = [
        ("revision", 1, ["revision"], "0"*40),
        ("client", 8, ["request", 2], "A"),
        ("denial", 6, ["result"], 0),
        ("old-retarget", 7, ["handles", "old"], rows[6]["handles"]["reader"]),
        ("lost-write", 9, ["result"], "EBADF"),
        ("rights-gain", 11, ["handles", "reader", 4], 2),
        ("false-success", 12, ["result"], 1),
        ("sibling", 14, ["handles", "peer2", 5], "PEF"),
        ("stale-read", 14, ["handles", "reader", 5], "DEF"),
    ]
    for label, n, path, value in edits:
        changed = copy.deepcopy(rows)
        dest = changed[n-1]
        for key in path[:-1]:
            dest = dest[key]
        dest[path[-1]] = value
        yield label, changed


if __name__ == "__main__":
    meta = provenance()
    rows = [json.loads(s) for s in Path(sys.argv[1]).read_text().splitlines()]
    verify(rows, meta)
    print(json.dumps({"clean": "accepted", "steps": len(rows)}), flush=True)
    missed = []
    for label, changed in controls(rows):
        try:
            verify(changed, meta)
        except ValueError as exc:
            reason = str(exc)
        else:
            reason = "accepted"
            missed.append(label)
        print(json.dumps({"control": label, "result": reason}), flush=True)
    if missed:
        raise SystemExit(str(missed))
