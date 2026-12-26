"""Capture every direct solver input across the actual provider and framing imports."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path

from framing_certificates_target import comparable, CSTRING, FRAMING, INVENTORY, LANE, LINKED, PACKAGES, PROVIDERS, SEARCH, TRIM, inspect, session, validate
from package_certificates_target import queries_sent, traced_z3
from stdlib_certificates_target import ROOT, files, witnesses
from verification_maintained_cache import digest


def run(binary, root, source, store):
    root.mkdir(parents=True)
    journal = root / "events"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    wrapper, logs = traced_z3(root)
    os.environ["Z3"] = str(wrapper)
    result = dict(store=store, server=sha256(binary.read_bytes()).hexdigest(),
                  source=digest(files(source)), imports=[])
    sent = set()
    with session(binary, root / "state", store) as (client, _):
        for name in (*PROVIDERS, FRAMING):
            path = source if name == "stdlib" else (PACKAGES if name == FRAMING else ROOT) / name
            journal.write_text("")
            reply = client.call("import_package", {"path": str(path)})
            events = Counter()
            for row in map(json.loads, journal.read_text().splitlines()):
                if row["category"] in ("solver", "certificate"):
                    events[(row["category"], row["step"], row["status"])] += row.get("count", 1)
            version = reply["version_hash"]
            assert version == INVENTORY[name]["version"]
            runs = inspect(client, name)
            if name == "stdlib":
                result["proofs"] = witnesses(runs)
                manifest = client.call("inspect_spg", {"package_name": name})["manifest"]
            current = queries_sent(logs, manifest) if name in ("stdlib", FRAMING) else set()
            started = sum(n for (category, _, _), n in events.items() if category == "solver")
            assert started == len(current - sent) == events["solver", "Z3", "passed"]
            result["imports"].append(dict(name=name, version=version, starts=started,
                                          queries=sorted(current - sent),
                                          events={"/".join(k): v for k, v in events.items()}))
            sent = current
            print(name, result["imports"][-1], flush=True)
    (root / "capture.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


def compare(directory):
    captures = {}
    for mode in ("prior", "fresh", "damaged"):
        pair = []
        for store in ("file", "sqlite"):
            data = json.loads((directory / f"{mode}-{store}/capture.json").read_bytes())
            assert data.pop("store") == store
            pair.append(data)
        assert pair[0] == pair[1]
        captures[mode] = pair[0]
    previous, intact, damaged = captures.values()
    assert previous["server"] != intact["server"] == damaged["server"]
    assert previous["source"] == intact["source"] != damaged["source"]
    assert previous["proofs"] == intact["proofs"]
    changed, = (k for k, row in intact["proofs"].items() if damaged["proofs"][k] != row)
    after, before = damaged["proofs"][changed], intact["proofs"][changed]
    assert after["query"] == before["query"] == SEARCH and after["obligation"] == before["obligation"]
    assert before["digest"] != after["digest"]
    # A refreshed stdlib adds the trim proof. The pre-linked reader
    # still solves that exact query while importing the provider.
    trim = int(any(p["query"] == TRIM for p in intact["proofs"].values()))
    owned = int(any(p["query"] == CSTRING for p in intact["proofs"].values()))
    if trim:
        assert previous["imports"][:2] == intact["imports"][:2]
        assert set(previous["imports"][2]["queries"]) == set(intact["imports"][2]["queries"]) | ({TRIM, CSTRING} if owned else {TRIM})
    else:
        assert previous["imports"][:3] == intact["imports"][:3]
    old = set(previous["imports"][-1]["queries"])
    assert old == LINKED
    assert old <= {p["query"] for p in intact["proofs"].values()}
    assert set(damaged["imports"][2]["queries"]) == set(intact["imports"][2]["queries"]) | {SEARCH}
    assert not intact["imports"][-1]["queries"] and not damaged["imports"][-1]["queries"]
    assert [sum(r["starts"] for r in c["imports"]) for c in captures.values()] == [7, 2 - trim - owned, 3 - trim - owned]
    key = "certificate/llmlang-sequence-fragments/v1/"
    for mode, passed, failed in (("prior", 8, trim), ("fresh", 16 + trim + 2 * owned, 0), ("damaged", 14 + trim + 2 * owned, 2)):
        events = captures[mode]["imports"][-1]["events"]
        assert events[key + "passed"] == passed and events.get(key + "failed", 0) == failed
    result = dict(stores=["file", "sqlite"], versions={r["name"]: r["version"] for r in previous["imports"]},
                  avoided={k: v for k, v in intact["proofs"].items() if v["query"] in old},
                  damaged_run=changed, imports={}, workspace={})
    for mode, capture in captures.items():
        result["imports"][mode] = dict(
            reader=capture["server"], source=capture["source"],
            phases=[{k: r[k] for k in ("name", "queries", "starts", "events")} for r in capture["imports"]])
    semantics = set()
    for mode, label in (("base", "owner-only"), ("final", "consume")):
        pair = []
        for store in ("file", "sqlite"):
            rows = json.loads((directory / f"{mode}-{store}/observations.json").read_bytes())
            validate(rows, label)
            assert rows[0]["server"] == (previous if mode == "base" else intact)["server"]
            assert [r["direct"] for r in rows[4:]] == [int(mode == "base"), 0, 0, 0]
            for row in rows[4:]:
                if row["phase"] == "commit":
                    continue
                semantics.add(comparable(row))
                linked = row.get("linked_proofs", {})
                if mode == "final":
                    assert set(linked) == ({CSTRING} if owned else set()) | {SEARCH, "0564c2d5ea55615a4c6d8867550386d088423abc5ad67861c116af88efaba627"}
                    for query, witness in linked.items():
                        assert intact["proofs"][witness["run"]]["query"] == query
                else:
                    assert not linked
            pair.append([dict(r, store=None) for r in rows])
        assert pair[0] == pair[1]
        result["workspace"][mode] = dict(
            cold_solved=rows[4]["solved"], linked=rows[4].get("linked_proofs", {}),
            status=rows[4]["status"], projection=rows[4]["projection"], checks=rows[4]["checks"],
            phases=[dict(phase=r["phase"], direct=r["direct"], history=r["cache"]["verification_runs"],
                         certificates=r["cache"]["certificates"]) for r in rows[4:]])
    assert len(semantics) == 1
    assert result["workspace"]["base"]["cold_solved"] == [LANE]
    assert result["workspace"]["final"]["cold_solved"] == []
    (directory / "downstream.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path, nargs="?")
    parser.add_argument("work", type=Path)
    parser.add_argument("--source", type=Path, default=ROOT / "stdlib")
    parser.add_argument("--store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    if args.binary is None:
        compare(args.work)
    elif args.store:
        run(args.binary.resolve(), args.work.resolve(), args.source.resolve(), args.store)
    else:
        parser.error("capture requires --store")
