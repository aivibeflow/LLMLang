"""Whole-tree ADR-063 ordering across staged diamonds and live inputs."""
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_owner_guard import (
    NAME, PARTS, TARGET, apply, capture_compiler, cleanup, clean_git_package,
    create, declaration, digest, ordered, run_native_witness, scope, session, traced,
)

# Two distinct arms contain the same exact Base. Four occurrences of Tag
# are moved in order b,a,c,d. No edge may be deduplicated by provider pin.
TREE = [((), "tag"), (("west",), "west"), (("west","base"), "base"),
        (("east",), "east"), (("east","base"), "base")]
RESETS = dict(base=91, west=92, east=93, tag=94, bundle=95)


def definitions(mixed=False):
    yield dict(op="put_contract", id="plain", rules=[])
    for key, parents in [
        ("base", []), ("west", [("base","base")]), ("east", [("base","base")]),
        ("tag", [("west","west"),("east","east")]),
        ("bundle", [(side,"tag") for side in PARTS]),
    ]:
        rows = declaration(NAME, key, key+"_value", parents)
        rows[1]["cleanup"] = "release"
        if mixed and key == "bundle":
            # Keep the first parent. The second move crosses into own fields
            # between the two guards. Layout selections stay in member order.
            fields = rows[1]["parents"][1:]
            rows[1]["parents"] = rows[1]["parents"][:1]
            rows[1]["fields"][:0] = [
                {"name": field["name"], "type": {"struct_impl_hash": field["struct_impl_hash"]}}
                for field in fields
            ]
        yield from rows


def release(ids, key, value):
    ops = cleanup(NAME, key, ids, value)
    ops[0]["canonical_body"] = ops[0]["canonical_body"].replace("self.amount","self."+key+"_value")
    return ops


def verify(c, ws, ids):
    r = c.call("verify_workspace", scope(ws))["report"]
    assert r["ok"], str(r)[:800]
    evidence = {}
    def edge(path, key):
        return dict(component_path=list(path), struct_impl_hash=ids[key],
                    type_hash=ids[key+"type"], layout_hash=ids[key+"layout"],
                    required_contract_hash=ids["plain"], callee_impl_hash=ids[key+"release"])
    parts = [[edge((side,)+path,key) for path,key in TREE] for side in PARTS]
    complete = [edge((),"bundle")] + sum(parts, [])
    pins = {tuple(e["component_path"]):e for e in complete}
    assert len(pins)==21
    for n in (1,2):
        impl = ids[f"order{n}"]
        rows = [x for x in r["report"]["state_construction_checks"] if x["implementation_hash"]==impl]
        assert len(rows)==21 and {tuple(x["component_path"]) for x in rows}==set(pins)
        remaining = [3,2,0] if n==1 else [3,2]
        outstanding = [dict(edge(path,key),parameter_index=i) for i in remaining for path,key in TREE]
        failure = sum(parts[:n][::-1], []) + outstanding
        for x in rows:
            path = tuple(x["component_path"])
            assert x["status"]=="VERIFIED" and x["root_layout_hash"]==ids["bundlelayout"]
            assert all(x[k]==pins[path][k] for k in ("struct_impl_hash","layout_hash","type_hash"))
            assert x["cleanup_sequence"]==complete
            partial = x["partial_initialization"]
            assert partial["error"]==17 and partial["initialized"]==PARTS[:n]
            inv = partial["ownership"]
            assert inv["root_initialized"] is False
            assert [m["parameter_index"] for m in x["owned_moves"]]==[1,0,2,3]
            assert inv["staged_moves"]==x["owned_moves"][:n]
            assert [m["parameter_index"] for m in inv["remaining_parameters"]]==remaining[::-1]
            assert inv["parameter_cleanups"]==outstanding
            assert partial["cleanup_sequence"]==failure
            evidence[impl,path] = x["projected_input_digest"]
    return evidence


def run(binary, root, store, mixed=False):
    with session(binary, root/"author", store) as c:
        ws = apply(c, create(c,NAME), "defs", list(definitions(mixed)))
        ids = ws["identities"].copy()
        ops = [op for key,value in RESETS.items() for op in release(ids,key,value)]
        ws = apply(c,ws,"cleanup",ops)
        ids.update(ws["identities"])
        for n in (1,2):
            ws = apply(c,ws,f"order{n}",ordered(ids,n))
            ids.update(ws["identities"])
        before = verify(c,ws,ids)
        old = ids["baserelease"]
        changed = release(ids,"base",99)
        changed[2]["expected_implementation"] = old
        ws = apply(c,ws,"repin",changed)
        ids.update(ws["identities"])
        after = verify(c,ws,ids)
        assert old!=ids["baserelease"] and before.keys()==after.keys()
        assert all(before[k]!=after[k] for k in before)
        pub = c.call("commit_workspace",scope(ws))
        print(store,pub["version_hash"],ids["order2"],old,ids["baserelease"],flush=True)
        path = clean_git_package(root/"git",pub)
    rustc = os.environ.get("RUSTC","rustc")
    with patch.dict(os.environ,{"RUSTC":capture_compiler(root,rustc)}), session(binary,root/"cold",store) as c:
        assert c.call("import_package",dict(path=str(path)))["version_hash"]==pub["version_hash"]
        ws = c.call("open_workspace",dict(package_name=NAME))
        assert verify(c,ws,ids)==after
        replay(c,ws,root,ids,old,rustc)


def replay(c,ws,root,ids,old,rustc):
    rows = c.call("inspect_spg",dict(package_name=NAME,mode="raw"))["tables"]["functions"]
    for key in [k+"release" for k in RESETS]+["order1","order2"]:
        row = rows[ids[key]]
        assert row["bodyHash"]==digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert ids[key]==digest("llmlang-implementation/v2",dict(
            function_signature_hash=row["functionSignatureHash"],body_hash=row["bodyHash"],
            provided_contract_hash=ids["plain"],**TARGET))
    for label,src,dst in [
        ("scalar","right: d, bundle_value: 5i64","right: 5i64, bundle_value: d"),
        ("double","right: d","right: c"),
        ("side","left: stage0, middle: stage1","middle: stage1, left: stage0"),
        ("drop","return Err","drop(c); return Err"),
        ("layout",ids["bundle"],ids["bundlelayout"]),
    ]:
        op = ordered(ids,2)[0]
        assert src in op["canonical_body"]
        op["canonical_body"] = op["canonical_body"].replace(src,dst)
        apply(c,ws,label,[op],succeeds=False)
    stale = release(ids,"base",97)
    stale[2]["expected_implementation"] = old
    apply(c,ws,"stale",stale,succeeds=False)
    bad = release(ids,"base",-1)
    bad[2]["expected_implementation"] = ids["baserelease"]
    broken = apply(c,ws,"invalid",bad)
    r = c.call("verify_workspace",scope(broken))["report"]
    assert not r["ok"] and any(x["implementation_hash"]==broken["identities"]["baserelease"]
        and x["status"]=="REJECTED" for x in r["report"]["state_mutation_checks"])
    assert c.call("commit_workspace",scope(broken),succeeds=False)["code"]=="VerificationFailed"
    for level in (0,3):
        args = dict(package_name=NAME,target="linux-x86_64",optimize=bool(level))
        built = c.call("build_package",args)
        assert built["verification_status"]=="unchecked"
        inputs = built["build_inputs"]
        binding, = [b for b in inputs["bindings"] if b["impl_hash"]==ids["baserelease"]]
        binding["impl_hash"] = old
        assert c.call("build_package",dict(args,expected_build_inputs=inputs),
                      succeeds=False)["code"]=="MissingDependency"
        native(root,level,rustc,built,ids)
    print("diamond passed",flush=True)


def native(root,level,rustc,built,ids):
    program = "".join(f'use llmlang_native::Record_{ids[k]} as {k.title()};\n'
                      for k in ("base","west","east","tag"))
    program += """
fn tag(v:i64)->Tag {
    Tag { tag_value:v,
          west:West { west_value:v+10,base:Base { base_value:v+20 }},
          east:East { east_value:v+30,base:Base { base_value:v+40 }} }
}
fn main(){
"""
    first,second = [built["exports"][NAME+f".order{n}"] for n in (1,2)]
    values = "tag(1),tag(2),tag(3),tag(4)"
    program += f"""
    assert!(matches!(llmlang_native::{first}({values},true),Err(17)));
    // FIRST
    assert!(matches!(llmlang_native::{second}({values},true),Err(17)));
    // SECOND
    let p=llmlang_native::{second}({values},false).unwrap();
    assert_eq!((p.left.west.base.base_value,p.middle.east.base.base_value,
                p.tail.east.base.base_value,p.right.west.base.base_value),(22,41,43,24));
    drop(p);
    // COMPLETE
}}"""
    run_native_witness(root,built,level,"diamond",program)
    artifact = traced(root,level,rustc,{k:ids[k+"release"] for k in RESETS},ids["order2"])
    for marker,owners in [("FIRST",[2,4,3,1]),("SECOND",[1,2,4,3]),("COMPLETE",[2,1,3,4])]:
        events = [] if marker=="FIRST" else ['("start",0,0)']
        if marker=="COMPLETE":
            events.append('("bundle",5,95)')
        for v in owners:
            events.extend([f'("tag",{v},94)',f'("west",{v+10},92)',f'("base",{v+20},99)',
                           f'("east",{v+30},93)',f'("base",{v+40},99)'])
        program = program.replace("// "+marker,'assert_eq!(llmlang_native::events(),vec!['+','.join(events)+']);')
    run_native_witness(root,artifact,level,"trace",program)


if __name__=="__main__":
    with TemporaryDirectory() as root:
        for store in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/store,store)
            run(Path(sys.argv[1]).resolve(),Path(root)/(store+"-fields"),store,mixed=True)
