"""Post-collection tabulation and SPG comparison. Reads archived outputs only."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

if not __debug__:
    raise RuntimeError("enable assertions")
base = Path(__file__).resolve().parent / "receipt"


def load(file):
    return json.loads((base / file).read_bytes())


def compare(source, stored):
    """Project source rows to the package wire for these scalar graphs."""
    assert source["name"] == stored["name"] and source["manifest"] == stored["manifest"]
    assert source["selection"] == dict(version=stored["version"], entry_point=None)
    wire = {}
    for table, rows in source["tables"].items():
        wire[table] = {}
        for key, row in rows.items():
            obj = {re.sub("_(.)", lambda m: m[1].upper(), k): v for k, v in row.items()}
            if table == "contracts":
                assert obj.pop("reviewRecords") == [] and obj.pop("userRequestTexts") == []
            if table == "contract_rules":
                obj["predicate"] = {"expression": obj["predicate"]}
            wire[table][key] = obj
    assert wire == {k: v for k, v in stored["tables"].items()
                    if k != "verification_runs" and (v or k not in ("constants", "exports"))}


raw = load("raw.json")
assert load("build.json")["server"] == raw["tools"]["llmlang-server"]
assert all(sha256(value.encode()).hexdigest() == key for key, value in raw["queries"].items())
counts, roster, cache, details, rebuilds = (Counter() for _ in range(5))
for trial in raw["trials"]:
    q, restart = trial["policy"]["quorum"], trial["restart"]
    targets = {}
    readback = False
    for event in trial["events"]:
        kind = event[0]
        roster[kind] += 1
        if kind == "create_package":
            name = event[1]["name"]
            preview = 0
        elif kind == "verify_workspace":
            preview += 1
            a = event[3]["issuer_admission"]
            details["preview", preview, event[3]["report"]["report"]["status"], a["closed"], a["allowed"]] += 1
        elif kind == "commit_workspace":
            success = not event[2]
            counts[q, "commit", success] += 1
            v = event[3] if success else event[3]["verification"]
            if success:
                targets[v["snapshot_id"]] = name
                source = v["issuer_admission"]["subject"]["source"]
            a = v["issuer_admission"]
            details[name, q, a["closed"], a["allowed"], success] += 1
        elif kind == "resource":
            v = event[2]
        elif kind == "inspect_spg" and event[1]:
            compare(source, event[3])
            roster["matched_spg"] += 1
        elif kind == "readback-pid":
            readback = True
        elif kind == "build_package":
            counts[q, "build", not event[2]] += 1
            if readback:
                rebuilds[q, targets[event[1]["snapshot_id"]], not event[2]] += 1
        if kind == "resource" or (kind == "commit_workspace" and event[2]):
            roster[v["report"]["report"]["status"]] += 1
            generation = v["cache_stats"]["generation"]
            cache[restart, name == "stale", generation["hits"], generation["misses"]] += 1
assert load("counts.json") == [list(k) + [v] for k, v in sorted(counts.items())]
for title, table in (("events", roster), ("outcomes", counts), ("details", details),
                     ("later builds", rebuilds), ("restart, edit, hits, misses", cache)):
    print(title)
    for key, number in sorted(table.items(), key=lambda x: str(x[0])):
        print(key, number)
print("queries", len(raw["queries"]))
print("outer seconds", sum(load(stage + ".json")["seconds"] for stage in ("build", "run", "audit")))
