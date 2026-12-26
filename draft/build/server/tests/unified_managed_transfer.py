"""Current 0010 transfer via ordinary MCP, fresh Git and independent C observations."""
from copy import deepcopy
import ctypes
import hashlib
import itertools
import json
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import read_object
from unified_guarded_region import M, NAME, TARGET, apply, clean_git_package, create, digest, scope, session

EXAMPLES = Path(__file__).resolve().parents[3] / "examples"
APP = EXAMPLES / "0010-balance-transfer"
LIVE = EXAMPLES / "profiles/managed" / NAME
PROOF = runpy.run_path(str(APP / "prove_transfer.py"))
MAX = 2**64 - 1


def reader(c):
    return lambda uri: read_object(c, uri)["row"]


def controls(c, ids, valid, context):
    ws = c.call("open_workspace", dict(package_name=NAME))
    fn = M["operations"](ids, "transfer")[0]
    src = fn["canonical_body"]
    for key, old, new in [
        ("alias", '"destination", "destination"', '"destination", "source"'),
        ("loan", "&mut region", "&region"),
        ("escaped", "view.source.balance", "draft.source.balance"),
        ("shadow", "|draft, appended_entries|", "|draft, amount|"),
        ("request", "region, 1i64", "region, 1u64"),
        ("ty", "entries: 0i64", "entries: 0u64"),
        ("domain", ids["domain"], ids["guarded_domain"]),
        ("layout", ids["ledger"], ids["ledger_type"]),
        ("pin", ids["account"], ids["journal"]),
        ("read", "view.journal.entries", "view.journal.credit"),
    ]:
        assert old in src
        err = apply(c, ws, key, [dict(fn, canonical_body=src.replace(old,new))], succeeds=False)
        assert err["code"] in {"ValidationFailed", "InvalidArgument"}, err
    assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    for key, old, new, reason in [
        ("status", "2i32", "3i32", "status"),
        ("role", '("source", "source"), ("destination", "destination")',
         '("source", "destination"), ("destination", "source")', "validation"),
        ("overflow", "draft.destination.balance + draft.amount",
         "draft.destination.balance + draft.destination.balance", "edit arithmetic"),
        ("discard", "draft.journal.credit = draft.journal_credit", "draft.journal.credit = draft.amount", "validation"),
        ("rollback", "view.source.balance", "view.destination.balance", "returned source"),
        ("refusal", "None => Record_"+ids["result"]+" {\n                status: 4i32",
         "None => Record_"+ids["result"]+" {\n                status: 0i32", "refusal status"),
        ("failed", "if committed { 0i32 } else { 4i32 }", "if committed { 0i32 } else { 0i32 }", "returned status"),
    ]:
        ws = c.call("open_workspace", dict(package_name=NAME))
        assert old in src
        ops = M["operations"](ids,"transfer")[:3]
        ops[0]["canonical_body"] = src.replace(old,new)
        ops[2]["expected_implementation"] = ids["transfer"]
        bad = apply(c, ws, key, ops)
        assert bad["identities"]["transfer"] != ids["transfer"]
        try:
            M["verify"](c.call, scope(bad), reader(c))
        except ValueError as e:
            assert str(e).startswith(reason + ": ["), (key, e)
            print("counterexample", key, str(e).replace("\n", " "), flush=True)
        else:
            raise AssertionError(key)
    stale_row = deepcopy(valid)
    stale_row["canonical_body"]["body"]["accept"] = False
    try:
        PROOF["prove"](stale_row, context, M["transfer_contract"]()["rules"])
    except ValueError as err:
        assert str(err) == "stale body or implementation"
    else:
        raise AssertionError("stale body")
    for field in ("runtime", "protocol", "function_abi", "layouts", "domain", "mapping", "implementation_hash"):
        stale = deepcopy(context)
        stale[field] = None
        try:
            PROOF["prove"](valid, stale, M["transfer_contract"]()["rules"])
        except ValueError as err:
            assert str(err) == "changed transaction context"
        else:
            raise AssertionError(field)


class Receipt(ctypes.Structure):
    _fields_ = [("status", ctypes.c_int32), ("source", ctypes.c_uint64), ("destination", ctypes.c_uint64),
                ("entries", ctypes.c_int64), ("debit", ctypes.c_uint64), ("credit", ctypes.c_uint64)]


def driver_controls(built, version, evidence):
    # Keep both digests intact. The driver must still reject a mismatched
    # selection, emitted ABI, runtime premise or incomplete writer proof.
    impl = evidence["implementations"]["transfer"]
    for field in ("version_hash", "function_abi", "layouts", "premises", "missing", "duplicate", "offset"):
        changed = deepcopy(built)
        inputs = changed["build_inputs"]
        attachment = inputs["managed_protocols"][impl]
        checks = changed["managed_protocol_checks"][impl]
        if field == "version_hash":
            inputs[field] = "0" * 64
        elif field == "offset":
            attachment["function_abi"]["result"]["layout"]["geometry"]["field_offsets"][0] = False
        elif field == "premises":
            attachment["protocol"][field].pop()
        elif field == "missing":
            checks.pop()
        elif field == "duplicate":
            checks[-1] = checks[0]
        else:
            attachment[field] = {}
        try:
            M["check_build"](changed, version, evidence)
        except ValueError as error:
            assert str(error).startswith("built "), error
        else:
            raise AssertionError(field)


def native(c, work, level, evidence, version):
    built = c.call("build_package", dict(package_name=NAME, target="linux-x86_64",
                   artifact_kind="c_shared", optimize=bool(level)))
    M["check_build"](built, version, evidence)
    if not level:
        driver_controls(built, version, evidence)
    assert built["verification_status"] == "unchecked"
    result = evidence["result"]
    impl = evidence["implementations"]["transfer"]
    attachment = built["build_inputs"]["managed_protocols"][impl]
    assert attachment["context_hash"] == evidence["proof"]["context"]
    assert attachment["query_digest"] == evidence["protocol_query"]
    protocol = attachment["protocol"]
    runtime = EXAMPLES.parent / "src/server/native_region_runtime.rs"
    assert protocol["runtime_sha256"] == hashlib.sha256(runtime.read_bytes()).hexdigest()
    assert protocol["calls"] == ["admit","update","checked_sub","checked_add"] + ["read"] * 5
    if not level:
        for field in ("runtime_sha256","lowered_body","function_abi","layouts","context_hash","query_digest"):
            changed = deepcopy(built["build_inputs"])
            entry = changed["managed_protocols"][impl]
            (entry["protocol"] if field in protocol else entry)[field] = None
            err = c.call("build_package", dict(package_name=NAME, target="linux-x86_64",
                         artifact_kind="c_shared", optimize=False, expected_build_inputs=changed), succeeds=False)
            assert err["code"] == "MissingDependency", err
    lib = ctypes.CDLL(built["artifact"])
    f = lib.llmlang_c_managed_transfer
    f.argtypes = [ctypes.c_uint64]*3 + [ctypes.c_bool]
    f.restype = Receipt
    grid = [0,1,2,30,50,100,MAX-1,MAX]
    for (a,b,n), inject in itertools.product(itertools.product(grid, repeat=3), [False,True]):
        status = 2 if n == 0 else 1 if n > a else 3 if n+b > MAX else 4 if inject else 0
        expected = (status,a,b,0,0,0) if status else (0,a-n,b+n,1,n,n)
        r = f(a,b,n,inject)
        assert tuple(getattr(r,k) for k,_ in Receipt._fields_) == expected
    sym = lib.llmlang_c_managed_transfer_symbolic
    sym.argtypes = [ctypes.c_int64]*3
    sym.restype = ctypes.c_bool
    for a,b,n in itertools.product([99,100,2**63-1],[-1,0,2**63-101,2**63-100],[0,1,100,101]):
        assert sym(a,b,n) == (a>=100 and 0<=b<=2**63-101 and 1<=n<=100)
    exe = work / f"transfer{level}"
    subprocess.run(["cc","-std=c17","-Werror",f"-O{level}","-include",built["header"],
                    "-DTRANSFER_RESULT=llmlang_record_"+result,APP/"managed_cli.c",built["artifact"],
                    "-Wl,-rpath,"+str(Path(built["artifact"]).parent),"-o",exe],check=True)
    for args, code, text in [([100,50,30],0,"committed 70 80 1"),([1,2,3],1,"insufficient funds 1 2 0"),
                            ([1,MAX,1],1,f"balance overflow 1 {MAX} 0"),([1,2,0],2,"invalid input")]:
        p = subprocess.run([exe,*map(str,args)],text=True,capture_output=True)
        assert (p.returncode,(p.stdout+p.stderr).strip()) == (code,text), p
    print("unchecked",level,1024,48,4,flush=True)


def run(binary, work, store):
    with session(binary, work/"author",store) as c:
        sc, ids = M["author"](c.call)
        evidence = M["verify"](c.call,sc,reader(c))
        pub = c.call("commit_workspace",sc)
        assert len(evidence["proof"]["obligations"]) == 24
        print(store,pub["version_hash"],evidence["proof"]["context"],flush=True)
        for p in LIVE.iterdir():
            if not p.name.startswith("verification_runs"):
                assert p.read_bytes() == (Path(pub["package_path"])/p.name).read_bytes(),p
        path = clean_git_package(work/"git",dict(package_name=NAME,package_path=LIVE))
    with session(binary,work/"cold",store) as c:
        restored = c.call("import_package",dict(path=str(path)))
        assert restored["version_hash"] == pub["version_hash"]
        ws = c.call("open_workspace",dict(package_name=NAME))
        assert M["verify"](c.call,scope(ws),reader(c)) == evidence
        raw = c.call("inspect_spg",dict(package_name=NAME,mode="raw",include_record_graph=True))
        t = raw["tables"]
        current = {k:v for k,v in t["verification_obligations"].items() if v.get("callerImplHash") == ids["transfer"]}
        assert len(current) == len({v["verificationContextHash"] for v in current.values()}) == 10
        assert all(v["kind"] == "structure_contract_check" for v in current.values())
        assert set(current) <= {v["obligationHash"] for v in t["verification_runs"].values() if v["status"] == "VERIFIED"}
        assert set(t["functions"]) == set(evidence["implementations"].values()) == {b["implHash"] for b in t["bindings"].values()}
        assert len(t["interfaces"]) == len(t["function_signatures"]) == len(t["exports"]) == 3
        for key, impl in evidence["implementations"].items():
            row = t["functions"][impl]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
            assert impl == digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
                           body_hash=row["bodyHash"],provided_contract_hash=row["providedContractHash"],**TARGET))
            op = M["operations"](ids,key)[0]
            ws = apply(c,ws,"again"+key,[dict(op,canonical_body=row["canonicalBody"])])
            assert ws["identities"][key] == impl
        edges = {(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"]
                 if e["source"]["key"] == ids["transfer"]}
        assert ("ManagedDomain",ids["domain"]) in edges
        assert {i for rel,i in edges if rel=="Structure"} == {ids[k] for k in ("account","journal","ledger","result")}
        report = c.call("verify_workspace",scope(ws))["report"]["report"]
        replay = c.call("verify_workspace",scope(ws))["report"]["report"]
        assert replay["reused_state_checks"] >= len(report["managed_region_checks"]) == 36
        def proof_rows(r):
            return [{k:v for k,v in x.items() if k != "verification_run_reuse"} for x in r["managed_region_checks"]]
        assert proof_rows(replay) == proof_rows(report)
        reused = [r["verification_run_reuse"] for r in replay["managed_region_checks"] if r["phase"] == "runtime_protocol"]
        assert len({v["run_id"] for v in reused}) == len({v["obligation_hash"] for v in reused}) == 10
        assert all(v["source"] == "local" and v["solver_check_avoided"] for v in reused)
        context, = report["managed_observations"]
        assert context["layouts"] == {ids[k]:dict(type_hash=ids[k+"_type"],layout_hash=ids[k+"_layout"])
                                     for k in ("account","journal","ledger","result")}
        abi = context["function_abi"]
        assert abi["calling_convention"] == "C" and abi["target_abi"] == "linux-x86_64-sysv"
        assert abi["result"]["placement"] == {"indirect": "rdi"}
        assert abi["result"]["byte_size"] == ctypes.sizeof(Receipt) == 48
        assert abi["result"]["layout"]["geometry"]["field_offsets"] == [
            getattr(Receipt, k).offset for k, _ in Receipt._fields_]
        assert [a["placement"]["registers"] for a in abi["parameters"]] == [["rsi"],["rdx"],["rcx"],["r8"]]
        valid = reader(c)(f'llmlang://workspace/{ws["workspace_id"]}/object/functions/{ids["transfer"]}')
        controls(c,ids,valid,context)
        for level in (0,3):
            native(c,work,level,evidence,restored["version_hash"])


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        for store in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/store,store)
