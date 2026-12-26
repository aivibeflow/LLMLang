"""Construct independent ancestors from qualified child leaves over ordinary MCP."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_multiple_parents import (
    TARGET, apply, clean_git_package, create, definitions, digest, function, public_function,
    publish, run_native_witness, scope, session,
)


def literal(parent, alias):
    return ("Record_"+parent+" { base: Record_base { id: child."+alias+
            ".base.id }, amount: child."+alias+".amount }")


LEFT = literal("positive","left")
OTHER = literal("positive","other")
RIGHT = literal("negative","right")
CHOICE = "{ if flag { "+LEFT+" } else { "+OTHER+" } }"
CASES = {
    "fromleft": ("positive","{ "+LEFT+" }"),
    "fromother": ("positive","{ return "+OTHER+"; }"),
    "fromright": ("negative","{ "+RIGHT+" }"),
    "guarded": ("positive",CHOICE),
    "ancestor": ("base","{ Record_base { id: child.right.base.id } }"),
    "nested": ("positive","{ Record_positive { base: if flag { Record_base { id: child.left.base.id } }"
               " else { Record_base { id: child.right.base.id } }, amount: child.other.amount } }"),
    "mixed": ("positive","{ "+LEFT.replace("child.left.amount","child.other.amount")+" }"),
}


def project(ids, owner, name, source=None, borrowed=False):
    key, body = CASES[name]
    child = '{"struct_impl_hash":"' + ids["pair"] + '"}'
    if borrowed:
        child = '{"borrow":"shared","type":'+child+'}'
    sig = "(child: "+child+(", flag: Bool" if name in ("guarded","nested") else "")+') -> {"struct_impl_hash":"'+ids[key]+'"}'
    text = source or body
    for node in ("positive","negative","base"):
        text = text.replace("Record_"+node,"Record_"+ids[node])
    ops = public_function(owner,name,sig,text)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def verify(c, ws, ids):
    result = c.call("verify_workspace",scope(ws))
    assert result["report"]["ok"], str(result["report"]["report"])[:1400]
    checks = result["report"]["report"]["state_construction_checks"]
    for key,(node,_) in CASES.items():
        rows = [r for r in checks if r["implementation_hash"] == ids[key]]
        assert sorted(r["component_path"] for r in rows) == ([[]] if node == "base" else [[],["base"]]), rows
        for r in rows:
            part = "base" if r["component_path"] else node
            assert r["status"] == "VERIFIED" and len(r["projected_input_digest"]) == 64
            assert (r["type_hash"],r["layout_hash"],r["contract_hash"]) == (
                ids[part+"type"],ids[part+"layout"],ids[part+"rules"])
            assert r["check_boundary"] == ("write" if part == "negative" else "operation_exit")
    return checks


def author(c):
    ws = apply(c,create(c,"family"),"layout",definitions("family"))
    ids = ws["identities"].copy()
    ws = apply(c,ws,"make",function(ids,"family","make"))
    for name in CASES:
        ws = apply(c,ws,name,project(ids,"family",name))
        ids[name] = ws["identities"][name]
        print(name, ids[name], flush=True)
    assert len({ids[k] for k in CASES}) == len(CASES)
    assert verify(c,ws,ids) == verify(c,ws,ids)
    return publish(c,ws),ids


def invalid(c):
    for owner, key, body, path in [
        ("wrongside","fromleft","{ "+LEFT.replace("child.left.amount","child.right.amount")+" }",[]),
        ("badbase","fromleft","{ "+LEFT.replace("child.left.base.id","child.right.amount")+" }",["base"]),
        ("badguard","guarded",CHOICE.replace("child.other.amount","child.right.amount"),[]),
    ]:
        base = apply(c,create(c,owner),"defs",definitions(owner))
        ws = apply(c,base,"body",project(base["identities"],owner,key,body))
        report = c.call("verify_workspace",scope(ws))
        assert not report["report"]["ok"]
        checks = report["report"]["report"]["state_construction_checks"]
        rejected, = [r for r in checks if r["status"] == "REJECTED"]
        assert rejected["component_path"] == path
        assert rejected["arguments"]["child.right.amount"] < 0
        if key == "guarded":
            assert not rejected["arguments"]["flag"]
        assert c.call("commit_workspace",scope(ws),succeeds=False)["code"] == "VerificationFailed"
    base = apply(c,create(c,"linear"),"defs",definitions("linear",True))
    failure = apply(c,base,"copy",project(base["identities"],"linear","fromleft"),succeeds=False)
    assert "copyable" in failure["message"]


def replay(c, work, pub, ids):
    imported = c.call("import_package",dict(path=str(work/"repo"/"checkout"/"family")))
    assert imported["version_hash"] == pub["version_hash"]
    ws = c.call("open_workspace",dict(package_name="family"))
    verify(c,ws,ids)
    raw = c.call("inspect_spg",dict(package_name="family",mode="raw",include_record_graph=True))
    for name,(key,_) in CASES.items():
        impl = ids[name]
        row = raw["tables"]["functions"][impl]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl == digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
            body_hash=row["bodyHash"],provided_contract_hash=ids["plain"],**TARGET))
        edges = {(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"]
                 if e["source"]["key"] == impl}
        assert {("Structure",ids["pair"]),("Structure",ids[key]),("StructureType",ids[key+"type"]),
                ("Signature",row["functionSignatureHash"]),("ProvidedContract",ids["plain"])} <= edges, edges
        assert "child." in row["canonicalBody"]
        if name == "fromleft":
            assert "child.left.base.id" in row["canonicalBody"]
        ws = apply(c,ws,"again_"+name,project(ids,"family",name,row["canonicalBody"])[:1])
        assert ws["identities"][name] == impl
    for name, bad in [
        ("implicit","child"), ("bare","child.left"),
        ("unknown",LEFT.replace("child.left.base.id","child.unknown.base.id")),
        ("ambiguous",LEFT.replace("child.left.amount","child.amount")),
        ("missing",LEFT.replace(", amount: child.left.amount","")),
        ("reordered","Record_positive { amount: child.left.amount, base: Record_base { id: child.left.base.id } }"),
        ("wrongresult",RIGHT),
        ("wrongtype",LEFT.replace("child.left.amount","false")),
        ("dupe",LEFT.replace("amount:","base:")),
        ("wrongbase",LEFT.replace("Record_base","Record_negative")),
        ("borrow",LEFT.replace("child.left.amount","&child.left.amount")),
        ("nestedcall",LEFT.replace("child.left.amount","family::fromleft(child).amount")),
    ]:
        apply(c,ws,name,project(ids,"family","fromleft","{ "+bad+" }")[:1],succeeds=False)
    apply(c,ws,"loan",project(ids,"family","fromleft",borrowed=True)[:1],succeeds=False)
    for level in (0,3):
        built = c.call("build_package",dict(package_name="family",target="linux-x86_64",optimize=bool(level)))
        make, left, other, right, guard, base, nested, mixed = [built["exports"]["family."+key] for key in ("make",*CASES)]
        run_native_witness(work,built,level,"copies",f"""
fn main() {{
    for flag in [false,true] {{
        let child = llmlang_native::{make}(flag);
        let (id,x,y,z) = if flag {{(30,1,-3,9)}} else {{(33,5,-7,8)}};
        let mut a = llmlang_native::{left}(llmlang_native::{make}(flag));
        let b = llmlang_native::{other}(child);
        let c = llmlang_native::{right}(child);
        let d = llmlang_native::{mixed}(child);
        assert_eq!((a.base.id,a.amount),(id,x));
        assert_eq!((b.base.id,b.amount),(id+2,z));
        assert_eq!((c.base.id,c.amount),(id+1,y));
        assert_eq!((d.base.id,d.amount),(id,z));
        assert_eq!(llmlang_native::{base}(child).id,id+1);
        for take_left in [true,false] {{
            let n = llmlang_native::{nested}(child,take_left);
            assert_eq!((n.base.id,n.amount),(if take_left {{ id }} else {{ id+1 }},z));
            let value = llmlang_native::{guard}(child,take_left);
            assert_eq!((value.base.id,value.amount),if take_left {{ (id,x) }} else {{ (id+2,z) }});
        }}
        a.amount = 42;
        assert_eq!((a.amount,child.left.amount,child.other.amount),(42,x,z));
    }}
}}""")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        work = Path(directory)
        server = Path(sys.argv[1]).resolve()
        with session(server,work/"author") as client:
            pub, ids = author(client)

            clean_git_package(work/"repo",pub)
        for store in ("file","sqlite"):
            with session(server,work/store,store) as client:
                replay(client,work,pub,ids)
                invalid(client)
                print(store,"verified",flush=True)
