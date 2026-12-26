"""Exact closed enum constructors and exhaustive projections over ordinary MCP."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_parameter_discovery import (LINUX, TARGET, TOOL, apply, clean_git_package,
    create, exact, named, publish, query, scope, session, verify)
from unified_record_mutation import run_native_witness
from unified_sum_contracts_e2e import form, digest

AUTO = dict(runtime_profile="auto")
MODE = "Enum<tones.Mode>"
SIG = "(v: "+MODE+", fallback: Bool) -> Bool"
FLAG = """{ return match v {
    constant::tones::Mode::Data(x, ok) if ok => ok,
    constant::tones::Mode::Data(y, off) => fallback,
    constant::tones::Mode::Empty => fallback,
}; }"""
MAKE = "(x: I32, good: Bool) -> "+MODE
DATA = "{ return constant::tones::Mode::Data(x, good); }"
FORMS = dict(
    make=(MAKE,DATA,"x >= 0","x >= 0"),
    flag=(SIG,FLAG,"fallback","result"),
    read=("(v: "+MODE+") -> I32",
          "{ match v { constant::tones::Mode::Data(x, ok) => x, constant::tones::Mode::Empty => 0i32 } }",
          "True","result >= -2147483648"),
    high=("() -> Enum<tones.Level>","{ constant::tones::Level::High }","True","True"),
    check=("(level: Enum<tones.Level>) -> Bool",
           "{ match level { constant::tones::Level::High => true, constant::tones::Level::Low => false } }",
           "True","True"),
)


def entries(key,*args):
    rows = form("tones",key,*args)
    for i in (-3,-1):
        rows[i].update(TARGET)
    return rows


def types(c, reverse=False, integer="I32"):
    def enum(key,name,first,second,payload):
        return dict(op="put_enum",id=key,name="tones."+name,copy_policy="copyable",
                    variants=[dict(name=first,payload=payload),dict(name=second,payload=[])][::-1 if reverse else 1])
    return apply(c,create(c,"tones"),"types",[
        enum("mode","Mode","Data","Empty",[integer,"Bool"]),
        dict(enum("private","Private","Data","Empty",["I32","Bool"]),copy_policy="forbidden"),
        enum("other","Other","Data","Empty",["I32","Bool"]),
        enum("level","Level","High","Low",[])])


def controls(c,base):
    for i,(sig,body,message) in enumerate([
        (MAKE,DATA.replace("Mode","Other"),"exact nominal"),
        (MAKE,DATA.replace("Data","Invalid"),"unknown enum"),
        (MAKE,DATA.replace("x, good","good, x"),"wrong nominal"),
        (MAKE,DATA.replace(", good",""),"arity"),
        (MAKE,"{ return 1i32; }","closed nominal"),
        (SIG,FLAG.replace("Empty => fallback","Empty => off"),"outside"),
        (SIG,FLAG.replace("if ok","if x"),"wrong nominal"),
        (SIG,FLAG.replace(" if ok",""),"unreachable"),
        (SIG,FLAG.replace("Data(y, off)","Data(y)"),"arity"),
        (SIG,FLAG.replace("Mode","Other"),"exact nominal"),
        (SIG,FLAG.replace("Mode","Private"),"exact nominal"),
        (SIG.replace("Mode","Private"),FLAG.replace("Mode","Private"),"Copyable"),
    ]):
        err = apply(c,base,"refuse"+str(i),entries("reject",sig,body,"True","True"),succeeds=False)
        assert message in err["message"],err
    for i,args in enumerate([(SIG,FLAG,"fallback","enum_0_1"),(MAKE,DATA,"True","result")]):
        err = apply(c,base,"hidden"+str(i),entries("reject",*args),succeeds=False)
        assert "visible scalar" in err["message"],err
    rows = entries("reject",*FORMS["flag"])
    for i in (-3,-1):
        rows[i].update(arch="aarch64")
    assert "target" in apply(c,base,"target",rows,succeeds=False)["message"]


def observe(c,selection,ids):
    params = [exact("Bool"),named("tones.Mode")]
    page = query(c,selection,params,only_features=[],**AUTO)
    assert query(c,selection,[exact({"constant_hash":ids["mode"]}),exact("Bool")],only_features=[],**AUTO) == page
    assert not query(c,selection,[exact("Bool"),named("tones.Other")],**AUTO)["matches"]
    flag, = page["matches"]
    assert flag["impl_hash"] == ids["flag"]
    sig = flag["function_signature_content"]
    assert sig.index(ids["mode"]) < sig.index("fallback")
    found = [flag]
    for name,params in [("read",[named("tones.Mode")]),("make",[exact("Bool"),exact("I32")]),
                        ("high",[]),("check",[named("tones.Level")])]:
        match, = query(c,selection,params,**AUTO)["matches"]
        assert match["impl_hash"] == ids[name]
        found.append(match)
    return found


def snapshot(c,selected):
    raw = c.call("inspect_spg",dict(selected,mode="raw"))["tables"]["functions"]
    inline = c.call("inspect_spg",dict(selected,mode="inline",table="functions"))["tables"]["functions"]
    texts = {}
    for pin,row in raw.items():
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
        enum = row["semanticBody"]["body"]["constant_hash"]
        texts[pin] = inline[pin]["named_text"]["text"]
        assert "Constant_"+enum+"::" in texts[pin]
    return raw,texts


def identities(c,ids):
    renamed = FLAG.replace("ok","accepted").replace("off","rejected")
    alpha = apply(c,types(c),"rename",entries("flag",SIG,renamed,"fallback","result"))
    assert alpha["identities"]["flag"] == ids["flag"]
    # Widths of inactive or ignored fields still belong to the ABI.
    wide = apply(c,types(c,integer="U64"),"width",entries("flag",*FORMS["flag"]))
    verify(c,wide)
    params = [named("tones.Mode"),exact("Bool")]
    assert not query(c,scope(wide),params,only_features=[],**AUTO)["matches"]
    match, = query(c,scope(wide),params,only_features=["lang.type.u64"],**AUTO)["matches"]
    assert match["eligibility"]["required_features"] == ["lang.type.u64"]
    changed = types(c,reverse=True)
    pin = changed["identities"]["mode"]
    assert pin != ids["mode"]
    stale = FLAG.replace("constant::tones::Mode","Constant_"+ids["mode"])
    err = apply(c,changed,"stale",entries("flag",SIG,stale,"fallback","result"),succeeds=False)
    assert "exact nominal" in err["message"],err
    fresh = apply(c,changed,"resolve",entries("flag",*FORMS["flag"]))
    assert fresh["identities"]["flag"] != ids["flag"]
    assert verify(c,fresh)["cache_stats"]["verdicts"]["misses"]>0
    hit, = query(c,scope(fresh),[named("tones.Mode"),exact("Bool")],**AUTO)["matches"]
    assert hit["impl_hash"] == fresh["identities"]["flag"] and pin in hit["function_signature_content"]


def run(binary,work):
    with session(binary,work/"author") as c:
        base = types(c)
        controls(c,base)
        w = apply(c,base,"api",[op for key,args in FORMS.items() for op in entries(key,*args)])
        ids = {**base["identities"],**w["identities"]}
        cold = verify(c,w)
        checks = cold["report"]["report"]["checks"]
        assert len(checks) == len(FORMS)
        assert all(r["body"]==r["refinement"]=="verified" for r in checks)
        assert verify(c,w)["cache_stats"]["verdicts"]["hits"] > 0
        observe(c,scope(w),ids)
        identities(c,ids)
        assert c.call(TOOL,dict(scope=scope(base),parameters=[]),succeeds=False)["code"]=="StaleRevision"
        for i,args in enumerate([
            (SIG,FLAG.replace("off) => fallback","off) => off"),"fallback","result"),
            (SIG,FLAG,"fallback","result",("True","result")),
        ]):
            wrong = apply(c,types(c),"wrong"+str(i),entries("flag",*args))
            assert (wrong["identities"]["flag"]==ids["flag"]) == bool(i)
            attempt = c.call("verify_workspace",scope(wrong))
            assert not attempt["report"]["ok"] and attempt["cache_stats"]["verdicts"]["misses"]>0
            checks_failed = attempt["report"]["report"]["checks"]
            if i:
                assert any(check["refinement"] == "error" for check in checks_failed)
            else:
                assert any(ex["status"] == "confirmed-source" and all(
                           ex["arguments"][key] is value for key,value in
                           {"enum_choose_0":True, "enum_0_1":False, "fallback":True}.items())
                           for check in checks_failed for ex in check.get("body_counterexamples",[])),checks_failed
            assert not query(c,scope(wrong),[exact("Bool"),named("tones.Mode")],**AUTO)["matches"]
            c.call("commit_workspace",scope(wrong),succeeds=False)
        pub = publish(c,w)
        selected = dict(package_name="tones")
        expected = observe(c,selected,ids)
        original = snapshot(c,selected)
        path = clean_git_package(work/"tones",pub)
    for store in ("file","sqlite"):
        with session(binary,work/store,store) as c:
            c.call("import_package",dict(path=str(path)))
            assert snapshot(c,selected) == original
            assert observe(c,selected,ids) == expected
            client = apply(c,create(c,"client"),"pin",[dict(op="put_import",library="tones",
                type="native_package",version=pub["version_hash"])])
            assert observe(c,scope(client),ids) == expected
            for level in (0,3):
                built = c.call("build_package",dict(selected,target=LINUX,optimize=bool(level)))
                aliases = "".join(f"use llmlang_native::{v} as {k.split('.')[-1]};" for k,v in built["exports"].items())
                run_native_witness(work,built,level,store,aliases+
                    f"use llmlang_native::Constant_{ids['mode']} as Mode;"+
                    f"use llmlang_native::Constant_{ids['level']} as Level;"+"""
fn main() {
    assert!(check(high()));
    assert!(!check(Level::Low));
    assert_eq!(read(Mode::Empty),0);
    assert!(flag(Mode::Empty,true));
    for x in [0,4,i32::MAX] {
        for good in [true,false] {
            let v = make(x,good);
            assert_eq!(v,Mode::Data(x,good));
            assert_eq!(read(v),x);
            assert!(flag(v,true));
        }
    }
}""")
            print(store,len(checks),"verified public functions, cold discovery and O0/O3 passed")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(),Path(tmp))
