"""Exact local protocol history, untrusted imports and compatible 0010 rebind."""
from pathlib import Path
import ctypes
import sys
from tempfile import TemporaryDirectory

from unified_managed_transfer import M, NAME, Receipt, apply, clean_git_package, reader, scope, session

BUILD = dict(package_name=NAME, target="linux-x86_64", artifact_kind="c_shared")


def runs(rows, reused):
    assert len(rows) == 10
    assert all(r["phase"] == "runtime_protocol" and r["status"] == "VERIFIED" and r["premises"]
               and "local_run_proof_key" not in r for r in rows)
    if not reused:
        assert all("verification_run_reuse" not in r for r in rows)
        return {}
    hits = [r["verification_run_reuse"] for r in rows]
    assert all(h["source"] == "local" and h["solver_check_avoided"] and not h["certificate_rechecked"] for h in hits)
    assert len({h["obligation_hash"] for h in hits}) == len({h["run_id"] for h in hits}) == 10
    return {h["run_id"]: h["obligation_hash"] for h in hits}


def verify(c, sc, reused, impl):
    v = c.call("verify_workspace", sc)
    report = v["report"]["report"]
    assert v["report"]["ok"]
    rows = [r for r in report["managed_region_checks"] if r["phase"] == "runtime_protocol" and r["implementation_hash"] == impl]
    assert any(r["status"] == "DEFERRED" and r["contract_hash"] == rows[0]["contract_hash"]
               for r in report["state_compatibility_checks"])
    all_rows = report["managed_region_checks"]
    assert v["cache_stats"]["verification_runs"]["local_rows"] == sum("verification_run_reuse" in r for r in all_rows)
    hits = runs(rows, reused)
    assert set(hits) <= set(v["run_ids"])
    return hits


def build(c, impl, expected, *, optimize=False, receipt=Receipt):
    b = c.call("build_package", dict(BUILD, optimize=optimize))
    assert b["verification_status"] == "unchecked"
    assert set(b["managed_protocol_checks"]) == {impl}
    rows = b["managed_protocol_checks"][impl]
    assert runs(rows, bool(expected)) == expected
    inputs = b["build_inputs"]
    attachment = inputs["managed_protocols"][impl]
    assert all(x["protocol_context"] == attachment["context_hash"]
               and x["protocol_query"] == attachment["query_digest"] for x in rows)
    if expected:
        raw = c.call("inspect_spg",dict(package_name=NAME,mode="raw"))["tables"]
        for rid, oid in expected.items():
            assert raw["verification_runs"][rid]["obligationHash"] == oid
            assert raw["verification_obligations"][oid]["callerImplHash"] == impl
    f = ctypes.CDLL(b["artifact"]).llmlang_c_managed_transfer
    f.argtypes = [ctypes.c_uint64]*3 + [ctypes.c_bool]
    f.restype = receipt
    for args, values in [((1,2,1,True),(4,1,2,0,0,0)), ((1,2,1,False),(0,0,3,1,1,1)),
                         ((1,2,0,False),(2,1,2,0,0,0)), ((1,2,2,False),(1,1,2,0,0,0))]:
        result = f(*args)
        assert tuple(getattr(result,k) for k,_ in Receipt._fields_) == values
    return inputs


def run(binary, root, store):
    state = root/"origin"
    with session(binary,state,store) as c:
        sc, ids = M["author"](c.call)
        first = ids["transfer"]
        verify(c,sc,False,first)
        original = verify(c,sc,True,first)
        pub = c.call("commit_workspace",sc)
        saved = build(c,first,original)
        markers = sorted((state/"run-provenance").iterdir())
        assert len(markers) == 10
        a,b = markers[:2]
        x,y = a.read_bytes(),b.read_bytes()
        # Swap two authentic receipts. Even a single missing or substituted
        # property must force fresh verification of the entire writer.
        a.write_bytes(y)
        b.write_bytes(x)
        assert build(c,first,{}) == saved
        a.write_bytes(x)
        assert build(c,first,{}) == saved
        b.write_bytes(y)
        assert build(c,first,original) == saved
        ws = c.call("open_workspace",dict(package_name=NAME))
        ops = M["operations"](ids,"transfer")[:3]
        ops[0]["canonical_body"] = ops[0]["canonical_body"].replace("amount > source","source < amount")
        ops[2]["expected_implementation"] = first
        ws = apply(c,ws,"equivalent",ops)
        now = ws["identities"]["transfer"]
        assert now != first and ws["identities"]["transfer_api"] == ids["transfer_api"]
        verify(c,scope(ws),False,now)
        changed = verify(c,scope(ws),True,now)
        assert not set(original.values()).intersection(changed.values())
        proof = M["verify"](c.call, scope(ws), reader(c))
        assert len(proof["proof"]["obligations"]) == 24
        new = c.call("commit_workspace",scope(ws))
        assert new["version_hash"] != pub["version_hash"]
        err = c.call("build_package",dict(BUILD,expected_build_inputs=saved),succeeds=False)
        assert err["code"] == "MissingDependency"
        latest = build(c,now,changed)
        old, current = saved["managed_protocols"][first], latest["managed_protocols"][now]
        assert old["layouts"] == current["layouts"] and old["function_abi"] == current["function_abi"]
        assert old["query_digest"] != current["query_digest"] == proof["protocol_query"]
        assert old["protocol"]["lowered_body"] != current["protocol"]["lowered_body"]
        assert old["context_hash"] != current["context_hash"] == proof["proof"]["context"]
        path = clean_git_package(root/"git",dict(package_name=NAME,package_path=new["package_path"]))
        print(store, now, new["version_hash"], current["context_hash"], current["query_digest"], flush=True)
    with session(binary,root/"cold",store) as c:
        assert c.call("import_package",dict(path=str(path)))["version_hash"] == new["version_hash"]
        build(c,now,{},optimize=True)
        ws = c.call("open_workspace",dict(package_name=NAME))
        verify(c,scope(ws),False,now)
        local = verify(c,scope(ws),True,now)
        assert local.keys().isdisjoint(changed) and set(local.values()) == set(changed.values())
        assert M["verify"](c.call,scope(ws),reader(c)) == proof
        print(store, "matched", flush=True)


class Reordered(ctypes.Structure):
    _fields_ = [Receipt._fields_[i] for i in (0,2,1,3,4,5)]


def layout(binary, root, store):
    # A separate declaration changes the physical order of same-width fields.
    with session(binary,root/"layout",store) as c:
        ws = c.call("create_package",dict(name=NAME, unified=True, language_version=M["EDITION"]))
        definitions = list(M["definitions"]())
        decl, = [op for op in definitions if op.get("id") == "result"]
        fields = decl["fields"]
        fields[1], fields[2] = fields[2], fields[1]
        ws = apply(c,ws,"defs",definitions)
        ids = ws["identities"]
        for key in ("transfer","transfer_guarded","transfer_symbolic"):
            ops = M["operations"](ids,key)
            if key == "transfer":
                assert apply(c,ws,"wrong",ops,succeeds=False)["code"] == "ValidationFailed"
                src = ops[0]["canonical_body"]
                src = src.replace("source: source, destination: destination","destination: destination, source: source")
                a,b = [f"{name}: region_read(&region, |view| view.{name}.balance)," for name in ("source","destination")]
                gap = "\n                    "
                assert a+gap+b in src
                ops[0]["canonical_body"] = src.replace(a+gap+b,b+gap+a)
            ws = apply(c,ws,key,ops)
            ids.update(ws["identities"])
        proof = M["verify"](c.call,scope(ws),reader(c))
        current = ids["transfer"]
        hits = verify(c,scope(ws),True,current)
        pub = c.call("commit_workspace",scope(ws))
        inputs = build(c,current,hits,receipt=Reordered)
        a = inputs["managed_protocols"][current]
        assert a["context_hash"] == proof["proof"]["context"]
        assert a["layouts"][ids["result"]]["layout_hash"] == ids["result_layout"]
        assert a["function_abi"]["result"]["layout"]["geometry"]["field_offsets"] == [
            getattr(Reordered, name).offset for name,_ in Reordered._fields_]
        path = clean_git_package(root/"layout_git",dict(package_name=NAME,package_path=pub["package_path"]))
        print(store, "layout", pub["version_hash"], ids["result_layout"], current, a["context_hash"], flush=True)
    with session(binary,root/"layout_cold",store) as c:
        assert c.call("import_package",dict(path=str(path)))["version_hash"] == pub["version_hash"]
        build(c,current,{},optimize=True,receipt=Reordered)
        ws = c.call("open_workspace",dict(package_name=NAME))
        assert M["verify"](c.call,scope(ws),reader(c)) == proof
        print(store,"layout matched",flush=True)


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        for store in ("file","sqlite"):
            for check in (run, layout):
                check(Path(sys.argv[1]).resolve(),Path(root)/store,store)
