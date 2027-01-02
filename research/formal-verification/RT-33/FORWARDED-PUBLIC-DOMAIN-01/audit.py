"""Read-only archive oracle. No runner imports, daemon or verifier."""
import gzip
import json
import runpy
import sys
from copy import deepcopy
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parent
BUILD = HERE.parents[3] / "research/toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01"
CHECK_IDS = runpy.run_path(str(HERE.parent / "BACKEND-ROUTES-01/audit.py"))["check_ids"]
OPS = json.loads((HERE / "operations.json").read_bytes())
FIX = json.loads((HERE / "inputs.json").read_bytes())
CALL = FIX["call"]["canonicalBody"]
IDENTITY = FIX["implementations"]["identity"]["canonicalBody"]
FLOOR = FIX["implementations"]["floor"]["canonicalBody"]
PRE = "value >= 0"
POST = "result >= value"
HISTORY = {"verification_runs", "verification_obligations"}


def digest(p):
    return sha256(p.read_bytes()).hexdigest()


def response(e):
    raw = e["raw"]
    return raw.get("structuredContent") or json.loads(raw["content"][0]["text"])


def predicates(rows, key):
    p = [(r["kind"], r["predicate"]["expression"]) for r in rows if r["contractHash"] == key]
    assert len(p) == 2
    return dict(p)


def provider(package, v):
    api, = package["interfaces.json"]
    assert api["name"] == "read"
    rules = package["contract_rules.json"]
    public = predicates(rules, api["publicContractHash"])
    assert public == dict(requires="value > 0" if v == "4" else PRE, ensures=POST)
    funcs = {r["implHash"]: r for r in package["functions.json"]}
    assert len(funcs) == len(package["functions.json"]) == len(package["bindings.json"]) == 2
    bodies = {}
    for binding in package["bindings.json"]:
        assert binding["interfaceHash"] == api["interfaceHash"]
        f = funcs[binding["implHash"]]
        key = binding["arch"], binding["os"]
        body = bodies[key] = f["canonicalBody"]
        assert predicates(rules, f["providedContractHash"]) == dict(
            requires=PRE, ensures="result == value" if body == IDENTITY else POST)
    expected = [IDENTITY, FLOOR] if v in "12" else [FLOOR, IDENTITY]
    assert bodies == dict(zip([("", ""), ("aarch64", "macos")], expected))
    # All guards are constant and each return minus input is affine per interval.
    missing = []
    for lo, hi in [(-(2**31), -1), (0, 0), (1, 80), (81, 2**31 - 1)]:
        for x in {lo, hi}:
            allowed = x >= 0 if public["requires"] == PRE else x > 0
            assert not allowed or x >= 0
            for body in bodies.values():
                y = x if body == IDENTITY or x >= 81 else 81
                assert x <= y < 2**31
            if x >= 0 and not allowed:
                assert lo == hi
                missing.append(x)
    assert missing in ([], [0])
    return not missing


def package(e, name, state, v):
    r = response(e)
    assert e["exists"] and Path(r["package_path"]) == Path(state) / "packages" / name / v
    p = {k: json.loads(value) for k, value in e["package"].items()}
    assert p["package.json"]["snapshot_id"] == r["snapshot_id"] and r["version"] == v
    assert p["package.json"]["name"] == name
    return p


def subject(c, dep, good):
    es, v = c["events"], c["version"]
    author = c["lane"] == "author"
    role = "provider" if author else "consumer"
    name = "domain_" + role
    methods = ["create_package", "apply_change_set", "commit_workspace"]
    if not author:
        methods = ["import_package", *methods[:2], "inspect_spg", "verify_workspace",
                   "verify_workspace", "inspect_spg", "commit_workspace"]
        assert es[0]["request"] == {"path": dep["package_path"]}
        assert response(es[0])["snapshot_id"] == dep["snapshot_id"]
        assert response(es[0])["verification_status"] == "unchecked"
    assert [e["method"] for e in es] == methods
    for e in es:
        refusal = not good and e["method"] in ("verify_workspace", "commit_workspace")
        assert e["raw"].get("isError", False) is refusal
        assert not e["existed"] and e["exists"] == (good and e is es[-1])
        assert e["elapsed_ns"] > 0
    create, edit = es[:2] if author else es[1:3]
    assert create["request"] == dict(name=name, language_version="2.5.8.1.1")
    wid = response(create)["workspace_id"]
    assert response(create)["revision"] == 0
    assert response(edit)["workspace_id"] == wid and response(edit)["revision"] == 1
    ops = edit["request"]["operations"]
    assert edit["request"] == dict(workspace_id=wid, expected_revision=0,
                                   idempotency_key=role + v, operations=ops)
    assert [{("canonicalBody" if k == "canonical_body" else k): val for k, val in op.items()}
            for op in ops] == OPS[v][role]
    assert ops[0] == dict(op="set_version", version=v, expected_version=None)
    assert [o["signature"] for o in ops if o["op"] == "put_function"] == [
        "(value: I32) -> I32"] * (2 if author else 1)
    revision = dict(workspace_id=wid, expected_revision=1)
    assert es[-1]["request"] == revision
    if author:
        return provider(package(es[-1], name, c["state"], v), v)
    assert ops[1] == dict(op="pin_dependency", name="domain_provider", version=v, expected_version=None)
    assert ops[3]["canonical_body"] == CALL
    before, first, repeat, after, commit = es[3:]
    assert before["request"] == after["request"] == dict(workspace_id=wid)
    a, b = response(before), response(after)
    assert a["revision"] == b["revision"] == 1 and a["version"] == b["version"] == v
    assert a["manifest"]["dependencies"] == b["manifest"]["dependencies"] == {"domain_provider": v}
    t = b["tables"]
    assert not a["tables"]["verification_runs"]
    source = {k: rows for k, rows in t.items() if k not in HISTORY}
    assert source == {k: rows for k, rows in a["tables"].items() if k not in HISTORY}
    f, = t["functions"].values()
    api, = t["interfaces"].values()
    assert f["canonicalBody"] == CALL and api["publicContractHash"] == f["providedContractHash"]
    assert predicates(t["contract_rules"].values(), f["providedContractHash"]) == dict(requires=PRE, ensures=POST)
    seen = []
    hits = []
    for i, e in enumerate([first, repeat] if good else [first, repeat, commit]):
        assert e["request"] == revision
        r = response(e)
        result = r if good else r["verification"]
        assert result["report"]["ok"] is good
        report = result["report"]["report"]
        assert report["status"] == ("VERIFIED" if good else "REJECTED")
        check, = report["checks"]
        assert check["impl_hash"] == f["implHash"]
        hit = report.get("reused_checks", 0)
        hits.append(hit)
        assert hit == int(good and (i > 0 or (c["lane"] == "warm" and v != "1")))
        if i == 0:
            calls = [s for k, s in e["streams"].items() if k.endswith(".bpl") and "body_portable_caller" in s]
            assert bool(calls) == (not hit)
        if good:
            ids = result["run_ids"]
            assert len(ids) == 2
            seen.extend(ids)
        else:
            assert r["code"] == "VerificationFailed" and "run_ids" not in result
            assert report["conditional_status"] == "REJECTED"
            assert any(w["kind"] == "callee-precondition" and w["status"] == "confirmed-contract"
                       and w["invalid_call"]["arguments"] == {"value": 0} and "observed_outcome" not in w
                       for w in check["body_counterexamples"])
    if not good:
        assert a["tables"] == t and "package" not in commit
        return hits, []
    CHECK_IDS(t)
    p = package(commit, name, c["state"], v)
    for k, rows in source.items():
        canonical = lambda row: json.dumps(row, sort_keys=True)
        assert sorted(map(canonical, rows.values())) == sorted(map(canonical, p[k + ".json"]))
    published = {}
    for k, key in [("verification_runs", "runId"), ("verification_obligations", "obligationHash")]:
        rows = p[k + ".json"]
        published[k] = {row[key]: row for row in rows}
        assert len(published[k]) == len(rows)
    CHECK_IDS(published)
    assert published["verification_obligations"] == t["verification_obligations"]
    runs = published["verification_runs"]
    assert len(runs) == 6 and len(set(seen)) == 4 and set(seen) == set(t["verification_runs"])
    assert all(runs[k] == t["verification_runs"][k] for k in seen)
    sets = []
    for pair in (seen[:2], seen[2:], set(runs) - set(seen)):
        assert all(runs[k]["status"] == "VERIFIED" for k in pair)
        ids = sorted(runs[k]["obligationHash"] for k in pair)
        rows = [t["verification_obligations"][k] for k in ids]
        assert {r["kind"] for r in rows} == {"public_refinement", "body_conformance"}
        assert all(r["callerImplHash"] == f["implHash"] for r in rows)
        sets.append(ids)
    assert sets[0] == sets[1] == sets[2]
    return hits, sets[0]


def audit(data, label, revision):
    assert data["label"] == label and data["revision"] == revision and data["complete"]
    assert data["draft"] == "42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea"
    for key in ("inputs", "operations"):
        assert data[key] == digest(HERE / (key + ".json"))
    assert data["build"] == digest(BUILD / "qualified-build.json")
    b = json.loads((BUILD / "qualified-build.json").read_bytes())
    assert data["hashes"] == {"server": b["binary"]["sha256"],
                              **{k: b["tools"][k]["sha256"] for k in ("boogie", "z3", "dotnet")}}
    cases = data["cases"]
    assert [(c["version"], c["lane"]) for c in cases] == [
        (v, lane) for v in "12345" for lane in ("author", "warm", "fresh")]
    assert len({c["state"] for c in cases}) == 11
    assert len({c["state"] for c in cases[1::3]}) == 1
    used, snapshots, result = set(), set(), []
    for author, warm, fresh in zip(cases[::3], cases[1::3], cases[2::3]):
        good = subject(author, None, True)
        dep = response(author["events"][-1])
        snapshots.add(dep["snapshot_id"])
        warm_hits, ids = subject(warm, dep, good)
        cold_hits, reference = subject(fresh, dep, good)
        assert ids == reference and used.isdisjoint(ids)
        used.update(ids)
        result.append(dict(version=author["version"], accepted=good, warm=warm_hits, fresh=cold_hits))
    assert len(used) == 8 and len(snapshots) == 5
    return result


def mutate(d, mode):
    rows = d["cases"]
    if mode == "omit":
        rows.pop()
    elif mode == "duplicate":
        rows[3] = rows[0]
    elif mode == "order":
        rows[1], rows[2] = rows[2], rows[1]
    elif mode == "subject":
        rows[7]["events"][2]["request"]["operations"][1]["version"] = "1"
    elif mode == "stale":
        rows[7]["events"][0]["raw"] = rows[1]["events"][0]["raw"]
    elif mode == "publication":
        rows[7]["events"][-1]["package"] = rows[1]["events"][-1]["package"]
    else:
        e = rows[10 if mode == "witness" else 7]["events"][4]
        r = response(e)
        report = r.get("verification", r)["report"]["report"]
        if mode == "witness":
            report["checks"][0]["body_counterexamples"] = []
        elif mode == "verdict":
            report["status"] = "REJECTED"
        elif mode == "reuse":
            report["reused_checks"] = 0
        else:
            raise ValueError(mode)
        e["raw"]["structuredContent"] = r
        e["raw"]["content"] = [{"type": "text", "text": json.dumps(r)}]


if __name__ == "__main__":
    _, revision, first, clean = sys.argv
    assert __debug__
    a, b = [json.loads(gzip.decompress(Path(path).read_bytes())) for path in (first, clean)]
    result = audit(a, "first", revision)
    assert result == audit(b, "clean", revision)
    assert a["cases"][0]["state"] != b["cases"][0]["state"]
    controls = "omit duplicate order subject stale publication witness verdict reuse".split()
    for mode in controls:
        altered = deepcopy(a)
        mutate(altered, mode)
        try:
            audit(altered, "first", revision)
        except AssertionError:
            continue
        raise ValueError(mode)
    print(json.dumps(dict(revision=revision, archives=[digest(Path(p)) for p in (first, clean)],
                          per_series=result, rejected=controls), indent=2))
