"""Eligibility must replay concrete state and sum proofs and the selected effects."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_parameter_discovery import (CLIENT, LINUX, POINTS, TARGET, TOOL, apply,
    clean_git_package, create, declarations, exact, local, named, public_function,
    publish, query, scope, session, verify)
from unified_record_mutation import COPY, layout, operation, run_native_witness
from unified_sum_calls_e2e import CHAIN, FLAG, FORWARD, GATE, LEAF, form, setup

CORE = [exact("Bool"),exact("Option<Bool>")]
WIDE = ["lang.type.i64"]
BOTH = WIDE + ["lang.type.u64"]
AUTO = dict(runtime_profile="auto")


def records(c):
    rows = declarations("points")
    rows[2]["fields"].append(dict(name="sample",type=dict(constant_hash=local("sample"))))
    rows.insert(0,dict(op="put_enum",id="sample",name="points.Sample",copy_policy="copyable",
                       variants=[dict(name="Data",payload=["U64","Bool"]),dict(name="Empty",payload=[])]))
    rows.append(dict(op="bind_structure",name="points.Range",structure=local("range"),
                     expected_structure=None,**TARGET))
    base = apply(c,create(c,"points"),"layout",rows)
    ids = base["identities"]
    sig = '(p: {"borrow":"shared","type":{"struct_impl_hash":"'+ids["range"]+'"}}) -> Bool'
    body = """{ return match p.sample {
        constant::points::Sample::Data(n, ready) => ready,
        constant::points::Sample::Empty => false,
    }; }"""
    ops = public_function("points","read",sig,body)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    w = apply(c,base,"read",ops)
    feature, = w["function_features"]
    assert feature["direct_features"] == BOTH,feature
    verify(c,w)
    return publish(c,w)


def controls(c,provider):
    base = layout(c,"invalid")
    bad = apply(c,base,"bad",operation(base,"invalid",COPY.replace("source.high","previous")))
    params = [exact({"struct_impl_hash":base["identities"]["range"]})]*2
    assert query(c,scope(bad),params)["matches"]
    assert not query(c,scope(bad),params,**AUTO)["matches"]
    assert not c.call("verify_workspace",scope(bad))["report"]["ok"]
    # A valid, verified owner transfer still needs an admitted cleanup profile.
    owned = setup(c,provider,"owned")
    owned = apply(c,owned,"forward",form("owned","forward",CHAIN,FORWARD,"fallback","fallback"))
    verify(c,owned)
    params = [exact("ByteVec")]*2 + [exact("Result<Bool, I32>")]*2 + [exact("Bool")]
    assert query(c,scope(owned),params)["matches"]
    assert not query(c,scope(owned),params,**AUTO)["matches"]
    wrong = setup(c,provider,"wrong")
    body = GATE.replace("=> fallback,", "=> supply::keep(off),",1)
    wrong = apply(c,wrong,"bad",form("wrong","bad",FLAG,body,"fallback","result"))
    assert query(c,scope(wrong),CORE)["matches"]
    assert not query(c,scope(wrong),CORE,**AUTO)["matches"]
    assert not c.call("verify_workspace",scope(wrong))["report"]["ok"]


def observe(c):
    params = [named("points.Range","shared")]
    assert not query(c,POINTS,params,only_features=WIDE,**AUTO)["matches"]
    record, = query(c,POINTS,params,only_features=BOTH,**AUTO)["matches"]
    assert record["eligibility"]["required_features"] == BOTH
    assert record["interface_name"] == "points.read"
    projected = query(c,CLIENT,CORE,target="linux-aarch64")["matches"]
    assert {r["interface_name"] for r in projected if "interface_name" in r} == {"client.gate","client.local"}
    assert not any("eligibility" in r for r in projected)
    refused = c.call(TOOL,dict(scope=CLIENT,parameters=CORE,target="linux-aarch64",**AUTO),succeeds=False)
    assert refused["code"] == "UnsupportedProfile",refused
    found = query(c,CLIENT,CORE,only_features=[],**AUTO)["matches"]
    assert {r["interface_name"] for r in found} == {"client.gate","client.local"},found
    assert all(r["function_signature_content"].index("choice") < r["function_signature_content"].index("fallback")
               and not r["eligibility"]["required_features"] for r in found)
    return record,found


def change(c,provider,ids,old):
    cursor = query(c,CLIENT,CORE,limit=1,**AUTO)["next_cursor"]
    body = "{ let n = 7i64; if n == 7i64 { return x; } else { return false; } }"
    ops = form("supply","keep",LEAF,body,"True","result == x")
    ops[-1]["expected_implementation"] = ids["keep"]
    patch = apply(c,c.call("open_workspace",dict(package_name="supply")),"wide",ops)
    verify(c,patch)
    updated = publish(c,patch)
    assert updated["version_hash"] != provider["version_hash"]
    args = dict(scope=CLIENT,parameters=CORE,target=LINUX,**AUTO)
    assert c.call(TOOL,args,succeeds=False)["code"] == "MissingDependency"
    ws = apply(c,c.call("open_workspace",CLIENT),"repin",[dict(op="put_import",library="supply",
        type="native_package",version=updated["version_hash"])])
    verify(c,ws)
    publish(c,ws)
    assert c.call(TOOL,dict(args,cursor=cursor),succeeds=False)["code"] == "InvalidArguments"
    local_row, = query(c,CLIENT,CORE,only_features=[],**AUTO)["matches"]
    assert local_row["interface_name"] == "client.local"
    gate, = [r for r in query(c,CLIENT,CORE,only_features=WIDE,**AUTO)["matches"] if r["interface_name"]=="client.gate"]
    previous, = [r for r in old if r["interface_name"]=="client.gate"]
    assert gate["impl_hash"] == previous["impl_hash"] and gate["version_hash"] == previous["version_hash"]
    assert gate["eligibility"]["required_features"] == WIDE
    for field in ("verification_context_hash","capability_graph_digest"):
        assert gate["eligibility"][field] != previous["eligibility"][field]


def run(binary,root):
    with session(binary,root/"author") as c:
        points = records(c)
        leaf = apply(c,create(c,"supply"),"provider",
                     form("supply","keep",LEAF,"{ return x; }","True","result == x"))
        provider = publish(c,leaf)
        ws = setup(c,provider,"client")
        for key,body in (("gate",GATE),("local",GATE.replace("supply::keep","client::check"))):
            ws = apply(c,ws,key,form("client",key,FLAG,body,"fallback","result"))
        verify(c,ws)
        client = publish(c,ws)
        expected = observe(c)
        for pub in (client,provider):
            index = Path(pub["package_path"])/"function_features.pb"
            data = index.read_bytes()
            try:
                index.write_bytes(data+b"stale")
                error = c.call(TOOL,dict(scope=CLIENT,parameters=CORE,target=LINUX,**AUTO),succeeds=False)
                assert "function feature index" in error["message"],error
            finally:
                index.write_bytes(data)
        controls(c,provider)
        packages = [points,provider,client]
        paths = [clean_git_package(root/p["package_name"],p) for p in packages]
    for store in ("file","sqlite"):
        with session(binary,root/store,store) as c:
            for path,p in zip(paths,packages):
                pub = c.call("import_package",dict(path=str(path)))
                assert pub["version_hash"] == p["version_hash"]
            assert observe(c) == expected
            for level in (0,3):
                args = dict(CLIENT,target=LINUX,optimize=bool(level))
                built = c.call("build_package",args)
                forged = dict(built["build_inputs"],capability_graph_digest="0"*64)
                assert c.call("build_package",dict(args,expected_build_inputs=forged),succeeds=False)["code"] == "MissingDependency"
                calls = [built["exports"][r["interface_name"]] for r in expected[1]]
                run_native_witness(root,built,level,store,"fn main() {"+ "".join(
                    f"assert!(llmlang_native::{fn}({choice},true).unwrap());"
                    for fn in calls for choice in ("Some(true)","Some(false)","None"))+"}")
            change(c,provider,leaf["identities"],expected[1])
            print(store,"enum payload, native O0/O3, stale inputs, repin passed")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(),Path(tmp))
