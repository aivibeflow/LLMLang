"""Pure scalar results in explicit qualified record construction."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys

from unified_explicit_parent import (
    TARGET, LEFT, OTHER, apply, clean_git_package, create, definitions, digest, function,
    project, public_function, publish, run_native_witness, scope, session,
)
from unified_mutable_scalars_e2e import rule
from mcp_e2e import local


def provider(owner, name, signature, body, claim):
    ops = public_function(owner,name,signature,body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = local(claim)
    return ops


def setup(c,owner,broken=False):
    return apply(c,create(c,owner),"inputs",definitions(owner)+[
        rule("posrule","result == x","x >= 0"),
        rule("second","result == y"),
        rule("weak","result <= x"),
        *provider(owner,"copy","(x: I64) -> I64","{ return 0i64; }" if broken else "{ return x; }","posrule"),
        *provider(owner,"pick","(x: I64, y: I64) -> I64","{ return y; }","second"),
        *provider(owner,"unknown","(x: I64) -> I64","{ return x; }","weak"),
    ])


def bodies(owner):
    def call(name, args):
        return owner+"::"+name+"("+args+")"
    def arm(base, side):
        x = "child."+side+".base.id"
        y = "child."+side+".amount"
        return base.replace(x,call("copy",x)).replace(y,call("copy",call("pick","child.right.amount, "+y)))
    left = arm(LEFT,"left")
    other = arm(OTHER,"other")
    return {"fromleft":"{ "+left+" }","guarded":"{ if flag { "+left+" } else { "+other+" } }"}


def verify(c,ws,ids):
    outcome = c.call("verify_workspace",scope(ws))
    assert outcome["report"]["ok"],str(outcome["report"]["report"])[:2300]
    report = outcome["report"]["report"]
    for name,count in [("fromleft",3),("guarded",6)]:
        rows = [r for r in report["state_construction_checks"] if r["implementation_hash"] == ids[name]]
        assert sorted(r["component_path"] for r in rows) == [[],["base"]]
        for r in rows:
            calls = r["projected_calls"]
            assert len(calls)==count and r["status"]=="VERIFIED"
            for i,call in enumerate(calls):
                side = "left" if i<3 else "other"
                key, contract, args = [
                    ("copy","posrule",["child."+side+".base.id"]),
                    ("pick","second",["child.right.amount","child."+side+".amount"]),
                    ("copy","posrule",["$call"+str(i-1)]),
                ][i%3]
                assert (call["callee_impl_hash"],call["required_contract_hash"]) == (ids[key],ids[contract])
                assert call["arguments"] == args and call["result"]=="$call"+str(i)
                assert call["guards"] == ([] if count==3 else [i<3])
    return report["state_construction_checks"]


def author(c):
    ws = setup(c,"family")
    ids = ws["identities"].copy()
    print("providers",ids["copy"],ids["pick"],flush=True)
    ws = apply(c,ws,"make",function(ids,"family","make"))
    for name,body in bodies("family").items():
        ws = apply(c,ws,name,project(ids,"family",name,body))
        ids[name] = ws["identities"][name]
        print(name,ids[name],flush=True)
    assert verify(c,ws,ids) == verify(c,ws,ids)
    return publish(c,ws),ids


def negatives(c):
    # The inner else cannot run. Its precondition would fail for right.amount
    # if the lowering accidentally evaluated the inactive branch.
    base = setup(c,"inactive")
    source = bodies("inactive")["guarded"]
    dead = LEFT.replace("child.left.amount","inactive::copy(child.right.amount)")
    source = "{ if flag "+source+" else { "+dead.replace("right.amount","left.amount")+" } }"
    source = source.replace("child.other.base.id","child.right.amount")
    ws = apply(c,base,"guard",project(base["identities"],"inactive","guarded",source))
    report = c.call("verify_workspace",scope(ws))["report"]
    assert report["ok"],str(report)[:500]
    for r in report["report"]["state_construction_checks"]:
        assert any(site["guards"]==[True,False] for site in r["projected_calls"])
    c.call("commit_workspace",scope(ws))
    for owner in ("badpre","weakpost","badprovider","badarm"):
        base = setup(c,owner,owner=="badprovider")
        ids = base["identities"]
        key = "guarded" if owner=="badarm" else "fromleft"
        source = bodies(owner)[key]
        if owner=="badpre":
            source = source.replace("child.right.amount, child.left.amount","child.left.amount, child.right.amount")
        if owner=="weakpost":
            source = source.replace("copy(child.left.base.id)","unknown(child.left.base.id)")
        if owner=="badarm":
            source = source.replace("child.other.base.id","child.right.amount")
        ws = apply(c,base,"call",project(ids,owner,key,source))
        outcome = c.call("verify_workspace",scope(ws))["report"]
        assert not outcome["ok"] and outcome["code"]=="VerificationFailed", str(outcome)[:500]
        report = outcome["report"]
        checks = report["state_construction_checks"]
        assert len(checks)==2
        failures = [r for r in checks if r["status"]=="REJECTED"]
        if owner=="badprovider":
            assert all(r["status"]=="VERIFIED" for r in checks)
            assert any(w["kind"]=="body-postcondition" and w["status"]=="confirmed-source"
                       for row in report["checks"] for w in row.get("body_counterexamples",[])),report["checks"]
        elif owner=="weakpost":
            assert [r["component_path"] for r in failures]==[["base"]]
            assert failures[0]["arguments"]["$call0"]<0
        else:
            assert len(failures)==2
            for row in failures:
                assert row["arguments"]["child.right.amount"]<0
                if owner=="badarm":
                    assert not row["arguments"]["flag"]
        assert c.call("commit_workspace",scope(ws),succeeds=False)["code"]=="VerificationFailed"


def replay(c,work,pub,ids):
    imported = c.call("import_package",dict(path=str(work/"repo"/"checkout"/"family")))
    assert imported["version_hash"] == pub["version_hash"]
    ws = c.call("open_workspace",dict(package_name="family"))
    verify(c,ws,ids)
    raw = c.call("inspect_spg",dict(package_name="family",mode="raw",include_record_graph=True))
    tables = raw["tables"]
    for name in ("fromleft","guarded"):
        impl = ids[name]
        row = tables["functions"][impl]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl == digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"],provided_contract_hash=ids["plain"],**TARGET))
        edges = {(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"]
                 if e["source"]["key"] == impl}
        assert {("Structure",ids["pair"]),("Structure",ids["positive"]),("Callee",ids["copy"]),
                ("Callee",ids["pick"]),("RequiredContract",ids["posrule"]),("RequiredContract",ids["second"])} <= edges
        claims = [o for o in tables["verification_obligations"].values()
                  if o["kind"]=="call_compatibility" and o["callerImplHash"]==impl]
        assert {(o["calleeImplHash"],o["callerRequiredContractHash"]) for o in claims}=={
            (ids["copy"],ids["posrule"]),(ids["pick"],ids["second"])}
        for claim in claims:
            assert any(r["status"]=="VERIFIED" and r["obligationHash"]==claim["obligationHash"]
                       for r in tables["verification_runs"].values()),claim
        ws = apply(c,ws,"again"+name,project(ids,"family",name,row["canonicalBody"])[:1])
        assert ws["identities"][name]==impl
    text = tables["functions"][ids["fromleft"]]["canonicalBody"]
    for key,src in [
        ("missing",text.replace(ids["copy"],"f"*64)),
        ("contract",text.replace(ids["posrule"],ids["weak"])),
        ("wrongarity",text.replace(ids["copy"],ids["pick"]).replace(ids["posrule"],ids["second"])),
        ("wrongname",bodies("family")["fromleft"].replace("family::copy","family::missing")),
        ("ambiguous",text.replace("child.left.base.id","child.id")),
        ("loan",text.replace("child.left.base.id","&child.left.base.id")),
    ]:
        assert src!=text
        apply(c,ws,key,project(ids,"family","fromleft",src)[:1],succeeds=False)
    for level in (0,3):
        built = c.call("build_package",dict(package_name="family",target="linux-x86_64",optimize=bool(level)))
        make,left,guard = [built["exports"]["family."+key] for key in ("make","fromleft","guarded")]
        run_native_witness(work,built,level,"projected",f"""
fn main() {{
    for flag in [false,true] {{
        let p = llmlang_native::{make}(flag);
        let (id,x,z) = if flag {{(30,1,9)}} else {{(33,5,8)}};
        let a = llmlang_native::{left}(p);
        assert_eq!((a.base.id,a.amount),(id,x));
        for take_left in [false,true] {{
            let b = llmlang_native::{guard}(p,take_left);
            assert_eq!((b.base.id,b.amount),if take_left {{ (id,x) }} else {{ (id+2,z) }});
        }}
    }}
}}""")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        work = Path(directory)
        server = Path(sys.argv[1]).resolve()
        with session(server,work/"author") as client:
            pub, ids = author(client)

            clean_git_package(work/"repo",pub)
        for backend in ("file","sqlite"):
            with session(server,work/backend,backend) as client:
                replay(client,work,pub,ids)
                negatives(client)
                print(backend,"verified",flush=True)
