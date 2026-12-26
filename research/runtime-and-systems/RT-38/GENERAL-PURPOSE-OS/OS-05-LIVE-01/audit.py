"""Finite reference paths and handle ledger. No producer imports or live IPC."""
from copy import deepcopy
from pathlib import Path
import hashlib
import json
import sys

HERE = Path(__file__).resolve().parent
GRAPH = json.loads((HERE / "graph.json").read_bytes())
PIN = json.loads((HERE / "setup.json").read_bytes())
# Exact node, unconsumed path and reply. Parent steps are local to the broker.
DATA = [("root", "data/report", "dir:store"), ("store", "report", "FILE")]
ROUTES = {
    "/data/report": (DATA, "FILE"),
    "/sub/../data/report": ([("root", "sub/../data/report", "dir:sub")] + DATA, "FILE"),
    "/../data/report": ([], "EXDEV"),
    "/alias": ([("root", "alias", "link:data/report")] + DATA, "FILE"),
    "/absolute": ([("root", "absolute", "link:/data/report")] + DATA, "FILE"),
    "/sub/up": ([("root", "sub/up", "dir:sub"), ("sub", "up", "link:../data/report")] + DATA, "FILE"),
    "/sub/outside": ([("root", "sub/outside", "dir:sub"),
                      ("sub", "outside", "link:../../data/report")], "EXDEV"),
    "/other/go": ([("root", "other/go", "dir:left"), ("left", "go", "redirect:right/go"),
                   ("right", "go", "redirect:left/go")], "ELOOP"),
    "/loop": ([("root", "loop", "link:loop")], "ELOOP"),
    "/missing": ([("root", "missing", "missing")], "ENOENT"),
    "/denied": ([("root", "denied", "deny")], "EACCES"),
    "/over": ([("root", "over", "grant:rw")], "EPERM"),
    "@rebind": ([], "rebound"),
}


def reference(i, who, path, right, services):
    # The cut is fixed at position 14. B never moves.
    generation = int(who == "A" and i >= 14)
    obj = "B0" if who == "B" else ("A1" if generation else "A0")
    maximum = "rw" if obj == "A0" else "r"
    route, status = ROUTES[path]
    hops = []
    for node, remaining, response in route:
        word, *tail = remaining.split("/")
        if response == "FILE":
            response = f"file:{obj}:{maximum}"
        hops.append([dict(index=i, principal=who, generation=generation, node=node, word=word,
                          suffix=tail, rights=right), response, services.get("central") or services[node]])
    if status == "FILE":
        status = "EACCES" if right == "rw" and maximum == "r" else "ok"
    return hops, status, obj


def audit(rows, revision, label):
    head = rows[0]
    assert head["revision"] == revision and head["label"] == label
    assert head["environment"] == PIN["identity"] and head["gid"] == PIN["credentials"][2]
    assert head["hashes"] == {n: hashlib.sha256((HERE / n).read_bytes()).hexdigest()
                              for n in ("graph.json", "run.py", "setup_check.py", "setup.json")}
    assert len(rows) == 57 and len(GRAPH["schedule"]) == 26
    results = {}
    for kind, offset in [("central", 1), ("delegated", 29)]:
        meta = rows[offset]
        assert meta["kind"] == kind
        services, clients, files = (meta[k] for k in ("services", "clients", "objects"))
        assert set(services) == ({"central"} if kind == "central" else {"root", "sub", "store", "left", "right"})
        assert set(clients) == {"A", "B"}
        pids = list(services.values()) + list(clients.values())
        assert len(set(pids)) == len(pids) and min(pids) > 0
        assert set(files) == {"A0", "A1", "B0"} and len(set(map(tuple, files.values()))) == 3
        live = {"A": {}, "B": {}}
        results[kind] = []
        for i, (who, path, need) in enumerate(GRAPH["schedule"]):
            e = rows[offset + 1 + i]
            assert e["request"] == [i, who, path, need]
            assert e["creds"] == e["sender"] == [clients[who], PIN["identity"]["uid"], head["gid"]]
            assert e["generation"] == {"A": int(i >= 14), "B": 0}
            hops, status, obj = reference(i, who, path, need, services)
            assert e["hops"] == hops and e["elapsed_ns"] > 0
            if status == "ok":
                body = {"A0": "ABC", "A1": "DEF", "B0": "XYZ"}[obj]
                live[who][str(i)] = files[obj] + [body] + ([2, 1] if need == "rw" else [0, "EBADF"])
            assert e["response"] == [status, live[who]]
            results[kind].append([status, obj if status == "ok" else None, len(hops)])
        assert rows[offset + 27] == dict(closed={k: [list(v), 0] for k, v in live.items()},
                                         exits={name: 0 for name in services})
    assert results["central"] == results["delegated"]
    return results["central"]


def controls(original, revision):
    def reject(name, change):
        rows = deepcopy(original)
        change(rows)
        try:
            audit(rows, revision, "first")
        except AssertionError:
            return name
        raise ValueError(name)

    # Delegated requests start at row 30.
    return [
        reject("omission", lambda r: r.pop(33)),
        reject("duplicate", lambda r: r.__setitem__(32, r[31])),
        reject("order", lambda r: r.__setitem__(slice(30, 32), [r[31], r[30]])),
        reject("pin", lambda r: r[0]["hashes"].update({"graph.json": "stale"})),
        reject("credential", lambda r: r[30].update(creds=r[31]["creds"])),
        reject("generation", lambda r: r[46]["generation"].update(A=0)),
        reject("subject", lambda r: r[46]["request"].__setitem__(2, "/alias")),
        reject("verdict", lambda r: r[45]["response"].__setitem__(0, "ok")),
        reject("cycle", lambda r: r[38]["hops"].pop()),
        reject("parent", lambda r: r[34]["response"].__setitem__(0, "ENOENT")),
        reject("link", lambda r: r[37]["hops"][1].__setitem__(1, "link:../data/report")),
        reject("overgrant", lambda r: r[42]["response"].__setitem__(0, "ok")),
        reject("retarget", lambda r: r[46]["response"][1].update({"0": r[46]["response"][1]["16"]})),
        reject("write", lambda r: r[46]["response"][1]["16"].__setitem__(4, 1)),
        reject("leak", lambda r: r[-1]["closed"]["B"][0].pop()),
    ]


if __name__ == "__main__":
    _, revision, first, clean = sys.argv
    assert __debug__
    raw = [Path(f).read_bytes() for f in (first, clean)]
    a, b = [[json.loads(line) for line in blob.splitlines()] for blob in raw]
    primary = audit(a, revision, "first")
    assert primary == audit(b, revision, "clean")
    print(json.dumps(dict(revision=revision, decisions=primary, rejected=controls(a, revision),
                          sha256=[hashlib.sha256(b).hexdigest() for b in raw]), indent=2))
