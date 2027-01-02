"""Derive the chain and recovery matrix without loading the producer."""
from base64 import b64decode
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import runpy
import sys
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
c = SimpleNamespace(**runpy.run_path(str(HERE.parents[1] / "RT-20/CHAIN-INTENT-01/audit.py")))
g = SimpleNamespace(**runpy.run_path(str(HERE.parent / "GIT-SPG-PUBLICATION-CUTS-01/audit.py")))
n = SimpleNamespace(**runpy.run_path(str(HERE.parent / "NARROWED-CONTRACT-RECOVERY-01/audit.py")))
base = c.chain(37, "base")
full, subset = (c.chain(38, case, base) for case in ("full", "subset"))
pkg = "ordinary_caller_revision"
apply, commit, imp, verify = "apply_change_set", "commit_workspace", "import_package", "verify_workspace"
conflict = "binding version already identifies another snapshot for this package"


def response(record, method, args, error=None):
    assert (record["tool"], record["args"]) == (method, args)
    wire = record["wire"]
    value = json.loads(wire["content"][0]["text"])
    assert wire.get("structuredContent", value) == value
    assert wire.get("isError", False) == (error is not None)
    if error:
        assert value == dict(code="Conflict", message=error)
    return value


def request(w, key, chain):
    return dict(workspace_id=w, expected_revision=0, idempotency_key=key, operations=chain["ops"])


def check_edit(row, req, chains, source):
    result = response(row, apply, req)
    z = chains[-1]
    assert result["base_snapshot"] == source and result["revision"] == 1
    assert result["workspace_id"] == req["workspace_id"] and result["identities"] == z["ids"]
    assert result["entry_point"] == z["entry"]
    assert result["exports"] == [dict(arch="", os="", name="main", impl_hash=z["main"],
                                      interface_hash=z["interface"]["interfaceHash"])]
    return result


def proof(row, scope, chains):
    value = response(row, verify, scope)
    assert value["revision"] == 1 and value["workspace_id"] == scope["workspace_id"]
    report = value["report"]["report"]
    assert report["status"] == "VERIFIED"
    c.exact(report["calls"], [dict(caller_impl_hash=e["caller"], callee_impl_hash=e["callee"],
                                   required_contract_hash=e["required_contract_hash"])
                              for z in chains for e in z["edges"]])
    return value["run_ids"]


def tree(data, parent, release):
    wire = g.verify_git(data, parent)
    assert wire.pop("payload/release.json") == release
    for path, row in data["files"].items():
        if path not in wire and path != "payload/release.json":
            blob = b64decode(row["binary"], validate=True)
            assert path.endswith(".dump") and g.oid("blob", blob) == row["oid"]
            assert sha256(blob).hexdigest() == row["sha256"]
    return {Path(k).stem: v for k, v in wire.items()}


def subject(program):
    # Rust serializes struct fields in declaration order and map keys in sorted order.
    return sha256(json.dumps(["llmlang-server-snapshot/v1", program], separators=(",", ":")).encode()).hexdigest()


def graph(record, sid, chains, tables):
    result = response(record, "inspect_spg", dict(snapshot_id=sid))
    c.exact(result["call_graph"]["edges"], [e for z in chains for e in z["edges"]])
    assert result["name"] == pkg and result["manifest"] == c.MANIFEST
    selection = dict(version=chains[-1]["version"], entry_point=chains[-1]["entry"]) if chains else None
    assert result["version"] == (selection and selection["version"])
    logical = {}
    for key, rows in sorted(result["tables"].items()):
        if chains:
            c.exact(rows.values(), tables[key])
        if key in ("constants", "exports"):
            assert not rows
            continue
        logical[key] = {}
        for identity, fields in sorted(rows.items()):
            row = c.logical(fields)
            if key == "contract_rules":
                row["predicate"] = row["predicate"]["expression"]
            if key == "contracts":
                row.update(review_records=[], user_request_texts=[])
            logical[key][identity] = dict(sorted(row.items()))
    manifest = {k: c.MANIFEST[k] for k in ("language_version", "language_component_registry_digest", "dependencies")}
    program = dict(name=pkg, selection=selection, manifest=manifest, tables=logical)
    if chains:
        assert subject(program) == sid


def audit(d):
    assert d["digests"][2] == "64bd70b45d382d3ebeb4645e08e4dcf8d75e1b5ed0373d7d31631fbbab0b29cc"
    tools = {t["name"]: set(t["inputSchema"]["properties"]) for t in d["tools"]["tools"]}
    assert len(tools) == 10 and not d["tools"].get("nextCursor")
    assert tools[commit] == {"workspace_id", "expected_revision", "run_process_cases"} and tools[imp] == {"path"}
    parent, child = (d[k]["view"] for k in ("parent", "child"))
    old = tree(d["parent"], None, 1)
    external = tree(d["child"], parent["commit"], 2)
    create, change, test, pub, opened, partial, test_b, pub_b = d["setup"]
    init = response(create, "create_package", dict(name=pkg, language_version="0.1.0.0.0"))
    empty = init["base_snapshot"]
    first = init["workspace_id"]
    check_edit(change, request(first, "base", base), [base], empty)
    scope = dict(workspace_id=first, expected_revision=1)
    root = response(pub, commit, scope)["snapshot_id"]
    c.tables(old, [base], root, proof(test, scope, [base]))
    w = response(opened, "open_workspace", dict(snapshot_id=root))["workspace_id"]
    scope = dict(workspace_id=w, expected_revision=1)
    check_edit(partial, request(w, "subset", subset), [base, subset], root)
    b = response(pub_b, commit, scope)["snapshot_id"]
    c.tables(external, [base, subset], b, proof(test_b, scope, [base, subset]))
    req = request(w, "full", full)
    assert [a["point"] for a in d["cells"]] == [*n.PLAN, *n.IMPORTS]
    summary = dict(parent=parent["commit"], child=child["commit"], base=root, subset=b,
                   required=full["ids"], actual_entry=subset["entry"], cells={})
    for a in d["cells"]:
        point = a["point"]
        method = point.split("/")[0]
        rev, journal, visibility, saved = n.PLAN.get(point, (1, False, "absent", False))
        published = visibility == "final"
        path = dict(path=a["root"] + "/payload/pkg")
        assert a["args"] == {apply: req, commit: scope, imp: path}[method]
        n.stopped_at(point, a["stop"])
        start, cut, restart, end = (a[k] for k in ("start", "killed", "restart", "end"))
        assert start["git"] == parent and cut["git"] == (child if method == imp else parent)
        assert restart["git"] == end["git"] == a["closed"] == child
        assert a["stop"]["catalog"] == cut["catalog"]
        imported, replay, *rest = a["after"]
        result = response(imported, imp, path, conflict if published else None)
        if not published:
            assert result["snapshot_id"] == b and result["verification_status"] == "unchecked"
        reply = check_edit(replay, req, [base, full], root)
        if method == apply:
            assert not a["before"]
            validation = rest.pop(0)
        else:
            initial, validation = a["before"]
            assert check_edit(initial, req, [base, full], root) == reply
        runs = proof(validation, scope, [base, full])
        response(rest.pop(0), commit, scope, "workspace already committed" if published else conflict)
        pending = cut["pending"]
        assert bool(pending) == journal
        target = b
        if visibility != "absent":
            files = cut["final"] if published else cut["staged"]
            names = {p.removeprefix("pkg/") for p in child["worktree"] if p.startswith("pkg/")}
            assert set(files) == names - ({"package.json"} if visibility == "tables" else set())
            tables = {Path(k).stem: json.loads(b64decode(v)) for k, v in files.items() if k.endswith(".json")}
            if visibility == "tables":
                tables["package"] = dict(name=pkg, selection=dict(version="2.0.0", entry_point=full["entry"]),
                                         snapshot_id=None)  # unobserved metadata excluded from claims
            sid = tables["package"]["snapshot_id"]
            c.tables(tables, [base, full], sid, runs)
            if journal:
                assert sid == pending["snapshot_id"] != b
                state = pending["state"]
                assert state["workspaces"][w]["committed"] == sid
                assert state["workspaces"][w]["program"] == state["snapshots"][sid]
                assert subject(state["snapshots"][sid]) == sid
            if published:
                target = sid
        assert bool(cut["staged"]) == (visibility in ("tables", "metadata"))
        assert not start["staged"] and not restart["staged"] and not end["staged"]
        assert not start["final"] and bool(cut["final"]) == published
        assert cut["final"] == restart["final"] == end["final"]
        for obs, revision, added in [(start, 0, False), (cut, rev, saved or n.IMPORTS.get(point)),
                                     (restart, rev, published or n.IMPORTS.get(point)), (end, 1, True)]:
            cat = obs["catalog"]
            assert cat["snapshots"] == sorted([empty, root] + ([target] if added else []))
            if obs is not cut:
                assert obs["pending"] is None
            assert cat["pending"] == (obs["pending"] and obs["pending"]["snapshot_id"])
            ws = cat["workspace"]
            assert ws["committed"] == (target if published and added else None)
            assert ws["revision"] == revision and list(ws["receipts"]) == (["full"] if revision else [])
            if revision:
                n.check_receipt(req, ws, reply)
        for record, key in zip(rest, sorted([empty, root, target]), strict=True):
            chains, expected = {empty: ([], {}), root: ([base], old),
                                target: ([base, full], tables) if published else ([base, subset], external)}[key]
            graph(record, key, chains, expected)
        summary["cells"][point] = dict(snapshot=target, entry=full["entry"] if published else subset["entry"],
                                       git_matches=target == b, full_selected=published)
    return summary


if __name__ == "__main__":
    original = json.load(gzip.open(sys.argv[1]))
    summary = audit(original)
    for fault in ("omit", "duplicate", "stale", "caller", "verdict"):
        sample = deepcopy(original)
        cells = sample["cells"]
        if fault == "omit":
            cells.pop()
        elif fault == "duplicate":
            cells[1] = cells[0]
        elif fault == "stale":
            cells[0]["restart"]["git"] = sample["parent"]["view"]
        else:
            wire = cells[5]["before"][1]["wire"]
            data = json.loads(wire["content"][0]["text"])
            report = data["report"]["report"]
            if fault == "caller":
                report["calls"][0]["caller_impl_hash"] = full["main"] if report["calls"][0]["caller_impl_hash"] != full["main"] else base["main"]
            else:
                report["status"] = "REJECTED"
            wire["content"][0]["text"] = json.dumps(data)
            wire["structuredContent"] = data
        try:
            audit(sample)
        except AssertionError:
            continue
        raise AssertionError(fault)
    print(json.dumps(summary, indent=2))
