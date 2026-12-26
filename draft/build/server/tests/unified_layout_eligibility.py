"""Run constructor and checked conversion discovery over real selected libraries."""
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_parameter_discovery import (LINUX, PLAIN, TARGET, TOOL, apply, clean_git_package, create,
    exact, local, public_function, publish, query, scope, session, verify)
from unified_record_mutation import BODY, constructor, layout, operation, run_native_witness
from unified_record_call import forward

AUTO = dict(runtime_profile="auto")
SIGNED = ["lang.type.i64"]
UNSIGNED = ["lang.type.u64"]


def refusals(c):
    base = layout(c,"invalid")
    ws = apply(c,base,"invariant",constructor(base,"invalid",BODY.replace("high: copy","high: y")))
    params = [exact("I64")]*2
    assert query(c,scope(ws),params)["matches"]
    assert not query(c,scope(ws),params,**AUTO)["matches"]
    assert not c.call("verify_workspace",scope(ws))["report"]["ok"]
    for i,payload in enumerate([[],["I32"]]):
        name = "types"+str(i)
        base = apply(c,create(c,name),"enum",[PLAIN,dict(op="put_enum",id="mode",name=name+".Mode",
            copy_policy="copyable",variants=[dict(name="First",payload=payload),dict(name="Last",payload=[])])])
        ty = '{"constant_hash":"'+base["identities"]["mode"]+'"}'
        body = "{ return match v { constant::"+name+"::Mode::First"+("(x)" if payload else "")+" => true }; }"
        ops = public_function(name,"select","(v: "+ty+") -> Bool",body)
        ops[0]["provided_contract"] = ops[1]["public_contract"] = base["identities"]["plain"]
        for row in (ops[0], ops[2]):
            row.update(TARGET)
        err = apply(c,base,"select",ops,succeeds=False)
        assert "non-exhaustive nominal enum match" in err["message"],err
    for arch in ("i686","aarch64"):
        ops = public_function("badwords","wide","() -> UWord","{ return 18446744073709551615u64 as UWord; }")
        for i in (0,2):
            ops[i].update(arch=arch,os="linux")
        err = apply(c,create(c,"badwords"),"range",[PLAIN,*ops],succeeds=False)
        assert ("range" if arch=="i686" else "ABI") in err["message"],err


def words(c):
    ops = [PLAIN]
    for key,sig,body in [
        ("signed","() -> I64","{ let word: IWord = -2147483648i64 as IWord; return word as I64; }"),
        ("unsigned","() -> UWord","{ return 4294967295u64 as UWord; }"),
        ("wide","() -> UWord","{ return 18446744073709551615u64 as UWord; }"),
        ("checked","(value: U64) -> UWord","{ let word: UWord = narrow_uword(value, runtime); return word; }"),
    ]:
        rows = public_function("sizes",key,sig,body)
        if key == "wide":
            for i in (0,2):
                rows[i].update(TARGET)
        if key == "checked":
            ops.append(dict(op="put_contract",id="check",rules=[
                dict(kind="error_declaration",error_label="ArithmeticOverflow"),
                dict(kind="conversion_check",predicate=dict(binding="v1",level="runtime"))]))
            rows[0]["provided_contract"] = rows[1]["public_contract"] = local("check")
        ops.extend(rows)
    draft = apply(c,create(c,"sizes"),"words",ops)
    checks = verify(c,draft)["report"]["report"]["word_checks"]
    assert len(checks)==2 and all(r["status"]=="VERIFIED" for r in checks)
    for bits, batch in zip((32, 64), checks):
        for key in ("signed", "unsigned", "checked", "wide"):
            receipt = batch["inputs"][draft["identities"][key]]
            for side in ("signed", "unsigned"):
                assert receipt[side]["word_bits"] == (64 if key == "wide" else bits), receipt
    return publish(c,draft),checks[-1]["inputs"]


def observe(c,ids):
    sizes = dict(package_name="sizes")
    assert not query(c,sizes,[],only_features=[],**AUTO)["matches"]
    signed, = query(c,sizes,[],only_features=SIGNED,**AUTO)["matches"]
    assert signed["interface_name"] == "sizes.signed"
    unsigned = query(c,sizes,[],only_features=UNSIGNED,**AUTO)["matches"]
    assert {r["interface_name"] for r in unsigned} == {"sizes.unsigned","sizes.wide"}
    checked, = query(c,sizes,[exact("U64")],only_features=UNSIGNED,**AUTO)["matches"]
    assert checked["interface_name"] == "sizes.checked"
    metadata = query(c,sizes,[],target="linux-i686")["matches"]
    assert {r.get("interface_name") for r in metadata} == {None,"sizes.signed","sizes.unsigned"}
    assert c.call(TOOL,dict(scope=sizes,parameters=[],target="linux-i686",**AUTO),succeeds=False)["code"] == "UnsupportedProfile"
    points = dict(package_name="points")
    made, = query(c,points,[exact("I64")]*2,**AUTO)["matches"]
    assert made["impl_hash"] == ids["make"] and made["eligibility"]["required_features"] == SIGNED
    param = exact({"struct_impl_hash":ids["range"]})
    calls = query(c,points,[param,param],**AUTO)["matches"]
    assert {r["interface_name"] for r in calls} == {"points.replace","points.relay"}
    return [made,signed,checked,*unsigned,*calls]


def run(binary,work):
    with session(binary,work/"author") as c:
        refusals(c)
        sizes,receipts = words(c)
        base = layout(c,"points")
        w = apply(c,base,"api",constructor(base,"points",BODY)+operation(base,"points"))
        ids = {**base["identities"],**w["identities"]}
        w = apply(c,w,"forward",forward(base,"points","relay","replace","shared"))
        verify(c,w)
        points = publish(c,w)
        expected = observe(c,ids)
        paths = [clean_git_package(work/p["package_name"],p) for p in (points,sizes)]
    for store in ("file","sqlite"):
        with session(binary,work/store,store) as c:
            for path in paths:
                c.call("import_package",dict(path=str(path)))
            assert observe(c,ids) == expected
            for level in (0,3):
                args = dict(package_name="sizes",target=LINUX,optimize=bool(level))
                result = c.call("build_package",args)
                assert result["build_inputs"]["word_receipts"] == receipts
                stale = deepcopy(result["build_inputs"])
                stale["word_receipts"][expected[1]["impl_hash"]]["signed"]["word_bits"] = 32
                assert c.call("build_package",dict(args,expected_build_inputs=stale),succeeds=False)["code"] == "MissingDependency"
                aliases = "".join(f"use llmlang_native::{v} as {k.split('.')[-1]};" for k,v in result["exports"].items())
                run_native_witness(work,result,level,store,aliases+"""
fn main() {
    assert_eq!(signed().ok(),Some(-2147483648));
    assert_eq!(unsigned().ok(),Some(4294967295));
    assert_eq!(wide().ok(),Some(u64::MAX));
    assert_eq!(checked(u64::MAX).ok(),Some(u64::MAX));
}""")
            print(store,"constructor, forwarding and word receipts, O0/O3 passed")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(),Path(tmp))
