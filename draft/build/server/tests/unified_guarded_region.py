"""0010 guarded transaction and independent preflight projections on 2.5.8.1.1."""
from collections import Counter
from pathlib import Path
import runpy
import sys
from tempfile import TemporaryDirectory

from unified_multiple_parents import (TARGET, apply, clean_git_package, create, digest, local, public_function,
                                      publish, run_native_witness, scope, session)

M = runpy.run_path(str(Path(__file__).resolve().parents[3]/"examples/0010-balance-transfer/managed.py"))
NAME = M["PACKAGE"]
GUARD = "result == (amount >= 1 and amount <= 100)"
STATUS = """(amount == 0 and result == 2) or (amount > source and result == 1) or
(amount > 0 and amount <= source and ((destination + amount > 18446744073709551615 and result == 3) or
(destination + amount <= 18446744073709551615 and result == 0)))""".replace("\n"," ")


def definitions():
    for op in M["declarations"](exact=True):
        if op["op"] == "bind_structure_type":
            key = op["chosen_type"]["local"].removesuffix("_type")
            op = dict(op="bind_structure", name=op["name"], structure=local(key),
                      expected_structure=None, **TARGET)
        yield op
    yield M["transfer_contract"](guarded=True)
    for name, predicate in (("guard",GUARD),("status",STATUS)):
        yield dict(op="put_contract", id=name, rules=[dict(kind="ensures",predicate=predicate)])


def operation(ids,key):
    if key=="transfer":
        source=M["guarded_transfer_body"](ids["guarded_domain"],ids["guarded_ledger"],"request")
        for name in ("Account","Ledger","Journal"):
            source=source.replace(f"record::{NAME}::Guarded{name}","Record_"+ids["guarded_"+name.lower()])
        signature="(amount: I64) -> Bool"
        contract=ids["guard"]
    else:
        source=M["transfer_body"]("","").split("if initial_status",1)[0]+"return initial_status; }"
        signature="(source: U64, destination: U64, amount: U64) -> I32"
        contract=ids["status"]
    ops=public_function(NAME,key,signature,source)
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    ops[0]["provided_contract"]=ops[1]["public_contract"]=contract
    return ops


def check(c,ws,ids):
    result=c.call("verify_workspace",scope(ws))["report"]
    assert result["ok"], str(result)[:700]
    r=result["report"]
    checks={r["identities"][row["function"]]["implementation_hash"]:row for row in r["checks"]}
    assert set(checks)=={ids["transfer"],ids["preflight"]}
    assert all(row["body"]==row["refinement"]=="verified" for row in checks.values())
    pins=dict(contract_hash=ids["guarded_domain"],type_hash=ids["guarded_ledger_type"],
              layout_hash=ids["guarded_ledger_layout"])
    assert checks[ids["transfer"]]["managed_publication"]==dict(**pins,verified=True)
    rows=r["managed_region_checks"]
    assert Counter(x["phase"] for x in rows)==dict(admission=3,arithmetic=2,publication=8)
    expected=dict(**pins,implementation_hash=ids["transfer"],struct_impl_hash=ids["guarded_ledger"],
                  input_range=dict(parameter="amount",minimum=1,maximum=100),
                  role_mapping=dict(source="source",destination="destination",journal="journal"),
                  check_boundary="transaction_commit",status="VERIFIED")
    assert all(expected.items()<=x.items() for x in rows)
    return r["boogie_source_sha256"],rows


def replay(c,ids):
    raw=c.call("inspect_spg",dict(package_name=NAME,mode="raw",include_record_graph=True))
    ws=c.call("open_workspace",dict(package_name=NAME))
    for name,contract in (("transfer","guard"),("preflight","status")):
        impl=ids[name]
        row=raw["tables"]["functions"][impl]
        assert row["bodyHash"]==digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl==digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
                body_hash=row["bodyHash"],provided_contract_hash=ids[contract],**TARGET))
        edges={(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"] if e["source"]["key"]==impl}
        assert {("Signature",row["functionSignatureHash"]),("ProvidedContract",ids[contract])}<=edges
        if name=="transfer":
            assert ("ManagedDomain",ids["guarded_domain"]) in edges,edges
            assert all(("Structure",ids["guarded_"+typ]) in edges for typ in ("ledger","account","journal"))
            assert "|draft, request|" in row["canonicalBody"]
        else:
            assert "initial_status" in row["canonicalBody"]
        op=operation(ids,name)[0]
        op["canonical_body"]=row["canonicalBody"]
        ws=apply(c,ws,"again_"+name,[op])
        assert ws["identities"][name]==impl
        print(name,impl,row["bodyHash"],flush=True)


def controls(c,ids):
    ws=c.call("open_workspace",dict(package_name=NAME))
    op=operation(ids,"transfer")[0]
    src=op["canonical_body"]
    for key,before,after in [
        ("loan","&mut region","&mut other"),("shared","&mut region","&region"),
        ("escape","true","return draft; true"),("alias",'"destination", "destination"','"destination", "source"'),
        ("missing",ids["guarded_domain"],"a"*64),("wrong",ids["guarded_ledger"],ids["ledger"]),
        ("wrong_child",ids["guarded_account"],ids["guarded_journal"]),
        ("fallback","None => false","None => true"),("shadow","|draft, request|","|draft, draft|"),
        ("capture","credit = request","credit = amount")
    ]:
        assert before in src
        err=apply(c,ws,key,[dict(op,canonical_body=src.replace(before,after))],succeeds=False)
        assert err["code"] in ("ValidationFailed","InvalidArgument"),err
    assert c.call("inspect_workspace",dict(workspace_id=ws["workspace_id"]))["revision"]==ws["revision"]
    for key,name,before,after,phase in [
        ("credit","transfer","credit = request","credit = 0i64","publication"),
        ("swap","transfer",'("source", "source"), ("destination", "destination")',
         '("source", "destination"), ("destination", "source")',"publication"),
        ("initial","transfer","entries: 0i64","entries: 2i64","admission"),
        ("overflow","transfer","balance: 50i64","balance: 9223372036854775807i64","arithmetic"),
        ("guard","transfer","> 100i64","> 99i64",None),
        ("status","preflight","2i32","0i32",None),
        ("priority","preflight","amount > source","amount >= source",None),
    ]:
        ws=c.call("open_workspace",dict(package_name=NAME))
        ops=operation(ids,name)
        body=ops[0]["canonical_body"]
        assert before in body
        ops[0]["canonical_body"]=body.replace(before,after)
        ops[2]["expected_implementation"]=ids[name]
        bad=apply(c,ws,key,ops)
        impl=bad["identities"][name]
        assert impl!=ids[name]
        result=c.call("verify_workspace",scope(bad))["report"]
        assert not result["ok"],key
        report=result["report"]
        current=[x for x in report["checks"] if report["identities"][x["function"]]["implementation_hash"]==impl]
        assert current, report["checks"]
        if phase:
            rejected=[x for x in report["managed_region_checks"] if x["status"]=="REJECTED"]
            assert any(x["phase"]==phase and x["implementation_hash"]==impl for x in rejected),rejected
            assert not any(x.get("managed_publication",{}).get("verified") for x in current)
        else:
            assert any(x["body"]!="verified" for x in current),report["checks"]
        assert c.call("commit_workspace",scope(bad),succeeds=False)["code"]=="VerificationFailed"
        print("refused",key,phase,flush=True)


def run(binary,work,store):
    with session(binary,work/"author",store) as c:
        ws=apply(c,create(c,NAME),"defs",list(definitions()))
        ids=ws["identities"].copy()
        for key in ("preflight","transfer"):
            ws=apply(c,ws,key,operation(ids,key))
            ids[key]=ws["identities"][key]
        evidence=check(c,ws,ids)
        pub=publish(c,ws)
        print(store,pub["version_hash"],evidence[0],flush=True)
        clean_git_package(work/"git",pub)
    with session(binary,work/"cold",store) as c:
        restored=c.call("import_package",dict(path=str(work/"git"/"checkout"/NAME)))
        assert restored["version_hash"]==pub["version_hash"]
        assert check(c,c.call("open_workspace",dict(package_name=NAME)),ids)==evidence
        replay(c,ids)
        controls(c,ids)
        for level in (0,3):
            built=c.call("build_package",dict(package_name=NAME,target="linux-x86_64",optimize=bool(level)))
            guard=built["exports"][NAME+".transfer"]
            status=built["exports"][NAME+".preflight"]
            run_native_witness(work,built,level,NAME,f"""
fn main() {{
    for a in [0,1,2,u64::MAX-1,u64::MAX] {{
        for b in [0,1,2,u64::MAX-1,u64::MAX] {{
            for n in [0,1,2,u64::MAX-1,u64::MAX] {{
                let expected=if n==0 {{2}} else if n>a {{1}} else if b.checked_add(n).is_none() {{3}} else {{0}};
                assert_eq!(llmlang_native::{status}(a,b,n),Ok(expected));
            }}
        }}
    }}
    for n in [i64::MIN,-1,0,1,2,55,99,100,101,i64::MAX] {{
        assert_eq!(llmlang_native::{guard}(n), (1..=100).contains(&n));
    }}
}}""")


if __name__=="__main__":
    with TemporaryDirectory() as root:
        for backend in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/backend,backend)
