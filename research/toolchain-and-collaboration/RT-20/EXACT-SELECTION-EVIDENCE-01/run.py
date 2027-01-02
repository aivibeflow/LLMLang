"""Audit pinned archived selections; do not call the Toolchain or write Git."""
from copy import deepcopy
from hashlib import sha1
import json
from pathlib import Path
import sys

POLICY = ("status", "graph", "toolchain", "git", "full")


def canonical(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"))


def app_views(row):
    return (
        row["selected"]["entry"],
        tuple(sorted(canonical(e) for e in row["selected"]["exports"])),
    )


def git_views(row):
    return (
        row["git"]["selected_entry"],
        tuple(sorted(canonical(e) for e in row["git"]["bindings"])),
    )


def decide(row, reference):
    status = (row["verification"]["report_ok"]
              and row["verification"]["status"] == row["commit"]["status"] == "VERIFIED")
    graph = status and (
        sorted(map(canonical, row["verification"]["calls"]))
        == sorted(map(canonical, reference["verification"]["calls"]))
    )
    app = graph and app_views(row) == app_views(reference)
    git = graph and git_views(row) == git_views(reference)
    full = app and git and (
        row["operations"] == reference["operations"]
        and row["commit"]["snapshot"] == row["git"]["snapshot"] == reference["git"]["snapshot"]
        and row["commit"]["revision"] == reference["commit"]["revision"]
        and row["git"]["head"] == reference["git"]["head"]
        and row["git"]["tree"] == reference["git"]["tree"]
    )
    return dict(zip(POLICY, (status, graph, app, git, full), strict=True))


def observe(data, protocol):
    cases = data["cases"]
    reference = cases["complete"]
    assert set(protocol["controls"]["real"]) <= set(cases)
    trials = {name: cases[name] for name in protocol["controls"]["real"]}
    edited = deepcopy(reference)
    edited["selected"]["entry"] = cases["set_entry_point"]["selected"]["entry"]
    trials["toolchain-entry-only"] = edited
    edited = deepcopy(reference)
    edited["git"]["bindings"] = cases["bind"]["git"]["bindings"]
    trials["git-binding-only"] = edited
    edited = deepcopy(reference)
    edited["git"]["head"] = cases["bind"]["git"]["head"]
    trials["same-tree-different-commit"] = edited
    edited = deepcopy(reference)
    edited["operations"][-2:] = reversed(edited["operations"][-2:])
    trials["action-reordered"] = edited
    edited = deepcopy(reference)
    edited["verification"]["calls"].pop()
    trials["verification-edge-missing"] = edited
    assert set(trials) == set(protocol["controls"]["real"] + protocol["controls"]["synthetic"])
    return {
        name: {"kind": "archived" if name in cases else "synthetic",
               "verdicts": decide(row, reference)}
        for name, row in trials.items()
    }


def report(protocol, inputs):
    result = {}
    for name, blob in inputs.items():
        assert sha1(("blob %d\0" % len(blob)).encode() + blob).hexdigest() == protocol["evidence_inputs"][name]
        data = json.loads(blob)
        assert data["fixture"] == int(name.removeprefix("evidence-").removesuffix(".json"))
        result[str(data["fixture"])] = observe(data, protocol)
    assert set(inputs) == set(protocol["evidence_inputs"])
    return {"study": protocol["id"], "cohorts": result}


if __name__ == "__main__":
    protocol = json.loads(Path(sys.argv[1]).read_bytes())
    inputs = {path.name: path.read_bytes() for path in map(Path, sys.argv[2:])}
    print(json.dumps(report(protocol, inputs), indent=2, sort_keys=True))
