"""Independent oracle over recorded Git, catalog, MCP and package observations."""
from copy import deepcopy
import gzip
from hashlib import sha1, sha256
from itertools import product
import json
from pathlib import Path
import runpy
import sys

HERE = Path(__file__).resolve().parent
a = runpy.run_path(str(HERE.parent / "SAME-VERSION-WORKTREE-RECOVERY-01/audit.py"))
deps = a["DEPENDENCIES"]
cuts = {"AFTER_PENDING": "write pending journal", "AFTER_EXPORT": "publish package"}
conflict = "binding version already identifies another snapshot for this package"


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def oid(kind, raw):
    return sha1(f"{kind} {len(raw)}\0".encode() + raw).digest()


def generation(g, parent=None):
    assert not g["status"] and g["tree"] == g["index"]
    assert g["head"] == oid("commit", g["commit"].encode()).hex()
    lines = g["commit"].splitlines()
    assert lines[0] == "tree " + g["tree"]
    assert [s for s in lines if s.startswith("parent ")] == (["parent " + parent] if parent else [])
    leaves = {"dependency": {}, "fixture": {}}
    for row in g["index_rows"]:
        info, path = row.split("\t")
        folder, name = path.split("/")
        mode, key, stage = info.split()
        assert mode == "100644" and stage == "0" and name not in leaves[folder]
        leaves[folder][name] = key
    tree = b""
    for folder, files in leaves.items():
        assert files.keys() == g[folder]["files"].keys()
        for name, raw in g[folder]["tables"].items():
            assert a["git_blob"](raw) == files[name]
        raw = b"".join(b"100644 " + n.encode() + b"\0" + bytes.fromhex(files[n]) for n in sorted(files))
        tree += b"40000 " + folder.encode() + b"\0" + oid("tree", raw)
    assert oid("tree", tree).hex() == g["tree"]
    for key, raw in g["tracked_fixture"].items():
        assert raw == g["fixture"]["tables"][key]


def check(c, inputs, backend, cut, client):
    late = cut == "AFTER_EXPORT"
    assert (c["backend"], c["client"]) == (backend, client)
    root = c["child"]["root"]
    assert root.endswith(f"/{backend}/{cut}-{client}/git") and root == c["initial"]["root"]
    generation(c["initial"])
    generation(c["child"], c["initial"]["head"])
    assert c["after"] == c["child"] and c["initial"]["dependency"] == c["child"]["dependency"]
    assert c["before_auth"] == [384, 401] and c["after_auth"] == [384, 401, 401]
    schema = {t["name"]: set(t["inputSchema"].get("properties", {})) for t in c["tools"]}
    assert schema["commit_workspace"] == {"workspace_id", "expected_revision", "run_process_cases"}
    assert schema["import_package"] == {"path"}
    assert not any(k.startswith(("git", "repository", "worktree", "mapping", "operation")) for k in schema)
    assert c["stop"]["step"] == "commit_workspace/" + cuts[cut] and c["stop"]["status"] == "passed"
    assert c["exit"] == -9 and c["paths"] == [not late, late] and not c["staging"]
    assert c["recovered"] == c["export"] == (c["candidate"] if late else None)
    before, restart, end = c["before"], c["restart"], c["end"]
    assert before == c["paused"] | {"pending": None} and end == c["closed"]
    assert restart["pending"] is None and end["pending"] is None
    j = c["paused"]["pending"]
    target = j["snapshot_id"]
    ext = inputs["external"]["snapshot_id"]
    old, dep = [inputs["publications"][k]["snapshot_id"] for k in ("fixture", "dependency")]
    assert target != ext and inputs["external_verified"] == "VERIFIED"
    selected, winner = (target, "a") if late else (ext, "b")
    assert c["verdict"] == winner
    original = before["snapshots"]
    assert not {target, ext}.intersection(original)
    assert not any(s["selection"].get("version") == "2.0.0" for s in original.values())
    assert set(j["state"]["snapshots"]) == set(original) | {target}
    assert restart == (end if late else before)
    assert end["snapshots"] == original | {selected: end["snapshots"][selected]}
    assert end["workspaces"] == restart["workspaces"]
    a["catalog_pin"](original[old], "fixture", "1.0.0", deps)
    a["catalog_pin"](original[dep], "dependency", "1.0.0", {})
    a["catalog_pin"](end["snapshots"][selected], "fixture", "2.0.0", deps)
    dependency = a["json_tables"](c["child"]["dependency"])
    assert dependency["package.json"]["snapshot_id"] == dep
    assert a["FIXTURE"]["dependency"]["canonicalBody"] in {f["canonicalBody"] for f in dependency["functions.json"]}

    rows = c["rows"]
    assert len(rows) == 27
    edits = inputs["edits"]
    assert edits["a"]["workspace_id"] != edits["b"]["workspace_id"]

    def call(index, step, tool, args, code=None):
        row = rows[index]
        assert (row["step"], row["tool"], row["arguments"]) == (step, tool, args)
        if code == "lost":
            assert row["transport"] == "RemoteDisconnected" and "response" not in row
            return
        assert row["error"] == bool(code)
        if code:
            assert row["response"]["code"] == code
        return row["response"]

    apply = "apply_change_set"
    for i in (2, 15):
        call(i, "stale", apply, edits["a"] | {"idempotency_key": "fresh-stale"}, "StaleRevision")
        assert "idempotency key" in call(i+1, "changed", apply, edits["a"] | {"expected_revision": 1},
                                         "Conflict")["message"]
    imp = call(17, "import", "import_package", {"path": root + "/fixture"}, "Conflict" if late else None)
    if late:
        assert imp["message"] == conflict
    else:
        assert imp["snapshot_id"] == ext and imp["verification_status"] == "unchecked"
    pins = {}
    for i, role in enumerate("ab"):
        edit = edits[role]
        ref = {"workspace_id": edit["workspace_id"]}
        scope = ref | {"expected_revision": 1}
        if not i:
            call(8, "lost", "commit_workspace", scope, "lost")
        refusal = call(18+i, "commit_" + role, "commit_workspace", scope, "Conflict")
        committed = late and not i
        assert refusal["message"] == ("workspace already committed" if committed else conflict)
        assert edit["expected_revision"] == 0 and edit["idempotency_key"] == "paired-edit"
        ops = edit["operations"]
        assert ops[1]["rules"][0]["predicate"] == f"result == {43+i}"
        assert ops[2]["canonical_body"] == [["return", ["i64", 43+i]]]
        accepted = call(i, role, apply, edit)
        assert accepted == call(13+i, "retry_" + role, apply, edit)
        if role == winner:
            assert accepted == call(26, "last", apply, edit)
        pin = pins[role] = a["pins"](accepted["identities"])
        a["check_view"](accepted, old, pin, edit, None)
        w = before["workspaces"][role]
        journal = j["state"]["workspaces"][edit["workspace_id"]]
        assert w["base_snapshot"] == journal["base_snapshot"] == old
        assert w["revision"] == journal["revision"] == 1 and w["committed"] is None
        assert w["dependencies"] == journal["program"]["manifest"]["dependencies"] == deps
        functions = journal["program"]["tables"]["functions"]
        for name in ("main", "add"):
            fn = functions[pin[name]]
            assert fn["impl_hash"] == pin[name] and fn["provided_contract_hash"] == pin["contract"]
            assert fn["canonical_body"] == rows[5+2*i]["response"]["tables"]["functions"][pin[name]]["canonicalBody"]
        assert journal["committed"] == (None if i else target)
        assert journal["requests"] == w["receipts"] and list(w["receipts"]) == ["paired-edit"]
        receipt = w["receipts"]["paired-edit"]
        assert receipt["digest"] == digest([0, ops]) and receipt["operations"] == ops
        assert receipt["result"] == accepted and isinstance(receipt["principal_uid"], int)
        if not i:
            assert j["state"]["snapshots"][target] == journal["program"]
        expected = w | {"committed": target, "program_digest": digest(journal["program"])} if committed else w
        assert restart["workspaces"][role] == expected
        for start in (4, 9, 22):
            pos = start + 2*i
            view = call(pos, "inspect", "inspect_workspace", ref)
            a["check_view"](view, old, pin, edit, target if committed and start != 4 else None)
            spg = call(pos+1, "read_spg", "inspect_spg", ref | {"table": "functions"})
            assert spg == rows[5+2*i]["response"] and spg["revision"] == 1
            a["check_spg"](spg, role, pin)
    assert c["retained"] == c["initial"]["fixture"]
    assert pins["b"] == a["pins"](inputs["external_authoring"]["identities"])
    a["check_package"](c["candidate"], "a", pins["a"], target)
    a["check_package"](c["child"]["fixture"], "b", pins["b"], ext)
    for idx, key, role, pin, pkg in (
        (20, old, "baseline", a["pins"](inputs["baseline_pins"], old=True), c["retained"]),
        (21, selected, winner, pins[winner], c["export"] if late else c["child"]["fixture"]),
    ):
        spg = call(idx, "read_spg", "inspect_spg", {"snapshot_id": key, "table": "functions"})
        a["check_package"](pkg, role, pin, key, spg)
        assert end["snapshots"][key]["selection"] == a["json_tables"](pkg)["package.json"]["selection"]
    return dict(store=backend, client=client, cut=cut, head=c["child"]["head"], git_snapshot=ext,
                pending=target, selected=selected, import_result=imp.get("code", imp.get("verification_status")),
                a_retry=rows[18]["response"]["message"], winner=winner)


def audit(data):
    assert __debug__ and "failure" not in data and len(data["cells"]) == 8
    assert data["source"] == "0d951a6fe7b2199a6d6c22ae6df9b24e09cb212b"
    assert data["inputs"]["json"]["edits"] == data["inputs"]["sqlite"]["edits"]
    result, matched = [], {}
    for c, (backend, cut, client) in zip(data["cells"], product(("json", "sqlite"), cuts,
                                                               ("bundled", "independent")), strict=True):
        result.append(check(c, data["inputs"][backend], backend, cut, client))
        same = [c["before"], c["tools"], c["rows"][:9], c["child"] | {"root": None}]
        assert matched.setdefault(backend, same) == same
    return result


def main(path):
    with gzip.open(path) as stream:
        data = json.load(stream)
    result = audit(data)
    controls = []
    for label, corrupt in (
        ("missing", lambda c: c["rows"].pop()),
        ("duplicate", lambda c: c["rows"].append(c["rows"][0])),
        ("stale", lambda c: c["rows"][8]["arguments"].update(expected_revision=0)),
        ("subject", lambda c: c["paused"]["pending"].update(snapshot_id=c["rows"][17]["response"]["snapshot_id"])),
        ("parent", lambda c: c["child"].update(commit=c["initial"]["commit"])),
        ("verdict", lambda c: c.update(verdict="a")),
    ):
        modified = deepcopy(data["cells"][0])
        corrupt(modified)
        try:
            audit(data | {"cells": [modified] + data["cells"][1:]})
        except AssertionError:
            controls.append(label)
        else:
            raise AssertionError(label)
    counts = {role: sum(row["winner"] == role for row in result) for role in "ab"}
    denials = sum((c["before_auth"] + c["after_auth"]).count(401) for c in data["cells"])
    print(json.dumps(dict(cells=result, winners=counts, http401=denials, rejected=controls), indent=2))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("run with assertions enabled")
    main(sys.argv[1])
