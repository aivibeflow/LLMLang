"""Checked nominal argument permutations, including duplicate enum types."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_nominal_enum import AUTO, entries, types, digest
from unified_parameter_discovery import (LINUX, TOOL, apply, clean_git_package,
    create, exact, named, publish, query, scope, session, verify)
from unified_record_mutation import run_native_witness

SIG = ("(first: Enum<tones.Mode>, gate: Enum<tones.Other>, last: Enum<tones.Mode>, "
       "fallback: Bool, enabled: Bool) -> Bool")
CALLER = ("(gate: Enum<tones.Other>, last: Enum<tones.Mode>, first: Enum<tones.Mode>, "
          "fallback: Bool, enabled: Bool) -> Bool")
MATCH = """{ match first {
    constant::tones::Mode::Data(x, ok) if ok => match gate {
        constant::tones::Other::Data(y, allow) if allow => match last {
            constant::tones::Mode::Data(z, active) if active => active,
            constant::tones::Mode::Data(u, inactive) => fallback,
            constant::tones::Mode::Empty => enabled,
        },
        constant::tones::Other::Data(w, deny) => fallback,
        constant::tones::Other::Empty => fallback,
    },
    constant::tones::Mode::Data(q, off) => fallback,
    constant::tones::Mode::Empty => fallback,
} }"""
PRE = "enabled"
POST = "not fallback or result"
PARAMS = [exact("Bool"),named("tones.Mode"),named("tones.Mode"),exact("Bool"),named("tones.Other")]


def invalid(c,base):
    for i,(sig,source,diagnostic) in enumerate([
        (SIG,MATCH.replace("Other::Data(y","Mode::Data(y"),"exact nominal"),
        (SIG,MATCH.replace("Other::Empty","Other::Missing"),"unknown enum variant"),
        (SIG,MATCH.replace("if active","if z"),"wrong nominal"),
        (SIG,MATCH.replace("Other::Empty => fallback","Other::Empty => deny"),"outside"),
        (SIG,MATCH.replace("constant::tones::Mode::Empty => enabled,",""),"non-exhaustive"),
        (SIG,MATCH.replace(" if active",""),"unreachable"),
        (SIG.replace("Other","Private"),MATCH.replace("Other","Private"),"Copyable"),
        (SIG,MATCH.replace("match last","match enabled"),"closed nominal"),
    ]):
        err = apply(c,base,"reject"+str(i),entries("invalid",sig,source,PRE,POST),succeeds=False)
        assert diagnostic in err["message"],err
    err = apply(c,base,"private",entries("invalid",SIG,MATCH,PRE,"enum_slot2_0_1"),succeeds=False)
    assert "visible scalar" in err["message"],err


def failed(c,wrong):
    preview = c.call("verify_workspace",scope(wrong))
    assert not preview["report"]["ok"] and preview["report"]["report"]["status"] == "REJECTED",preview
    assert preview["cache_stats"]["verdicts"]["misses"]>0
    assert c.call("commit_workspace",scope(wrong),succeeds=False)["code"] == "VerificationFailed"
    return preview["report"]["report"]


def observe(c,selection,ids):
    found = query(c,selection,PARAMS,only_features=[],**AUTO)["matches"]
    assert {r["impl_hash"] for r in found} == {ids["choose"],ids["relay"]},found
    assert all(r["eligibility"]["required_features"] == [] for r in found)
    mode,other = [exact({"constant_hash":ids[key]}) for key in ("mode","other")]
    assert query(c,selection,[other,mode,mode,exact("Bool"),exact("Bool")],
                 only_features=[],**AUTO)["matches"] == found
    for params in [PARAMS[1:],PARAMS[:2]+PARAMS[3:],PARAMS[:-1]+[mode]]:
        assert not query(c,selection,params,**AUTO)["matches"]
    return found


def snapshot(c,selection,ids):
    raw = c.call("inspect_spg",dict(selection,mode="raw"))["tables"]
    inline = c.call("inspect_spg",dict(selection,mode="inline",table="functions"))["tables"]["functions"]
    for key in ("choose","relay"):
        row = raw["functions"][ids[key]]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
    assert "tones::choose(first, gate, last, fallback, enabled)" in inline[ids["relay"]]["named_text"]["text"]
    op = raw["functions"][ids["relay"]]["semanticBody"]["body"]["operation"]["forward"]
    assert op["kind"] == "interface_call"
    assert op["reference"]["required_contract_hash"] == ids["choose_rules"]
    assert op["slots"] == [2,0,1,3,4] and op["reference"]["impl_hash"] == ids["choose"]
    return raw,inline


def author(c):
    base = types(c)
    invalid(c,base)
    w = apply(c,base,"choose",entries("choose",SIG,MATCH,PRE,POST))
    verify(c,w)
    ids = {**base["identities"],**w["identities"]}
    selected, = query(c,scope(w),PARAMS,**AUTO)["matches"]
    assert selected["impl_hash"] == ids["choose"]
    ordered = selected["function_signature_content"].split(")")[0][1:].split(", ")
    assert ids["mode"] in ordered[0] and ids["other"] in ordered[1] and ids["mode"] in ordered[2]
    args = ", ".join(p.split(":")[0] for p in ordered)
    source = "{ "+selected["interface_name"].replace(".","::")+"("+args+") }"
    for i,body in enumerate([source.replace("first, gate","gate, first"),
                             source.replace("last","first"),source.replace("choose","missing"),
                             source.replace("tones::","other::"),source.replace("tones::choose","gate.choose")]):
        apply(c,w,"invalid"+str(i),entries("reject",CALLER,body,PRE,POST),succeeds=False)
    # Swapping two scalar slots preserves type but violates the callee precondition.
    bad = apply(c,types(c),"choose",entries("choose",SIG,MATCH,PRE,POST))
    wrong = apply(c,bad,"wrong",entries("relay",CALLER,
        source.replace("fallback, enabled","enabled, fallback"),PRE,POST))
    result = failed(c,wrong)
    assert result["calls"] and any(r["body"]=="error" for r in result["checks"]),result
    examples = [ex for r in result["checks"] for ex in r.get("body_counterexamples",[])]
    assert any(ex["kind"]=="callee-precondition" and ex["status"]=="confirmed-source"
               and ex["invalid_call"]["arguments"]["enabled"] is False for ex in examples),examples
    assert {r["interface_name"] for r in query(c,scope(wrong),PARAMS,**AUTO)["matches"]} == {"tones.choose"}
    # A distinct third value can reach this arm even though first.ok was true.
    wrong = apply(c,types(c),"independent",entries("choose",SIG,
        MATCH.replace("inactive) => fallback","inactive) => inactive"),PRE,POST))
    result = failed(c,wrong)
    examples = [ex for r in result["checks"] for ex in r.get("body_counterexamples",[])]
    assert any(ex["status"]=="confirmed-source" and ex["arguments"]["enum_slot0_0_1"]
               and not ex["arguments"]["enum_slot2_0_1"] for ex in examples),examples
    # The same arm becomes unreachable if the source re-matches first.
    repeat = MATCH.replace("inactive) => fallback","inactive) => inactive").replace("match last","match first")
    same = apply(c,types(c),"same",entries("choose",SIG,repeat,PRE,POST))
    assert same["identities"]["choose"] != wrong["identities"]["choose"]
    verify(c,same)
    renamed = apply(c,types(c),"rename",entries("choose",SIG,MATCH.replace("allow","permitted"),PRE,POST))
    assert renamed["identities"]["choose"] == ids["choose"]
    wrong = apply(c,types(c),"refinement",entries("choose",SIG,MATCH,PRE,POST,("True",POST)))
    assert any(r["refinement"]=="error" for r in failed(c,wrong)["checks"])
    changed = types(c,reverse=True)
    err = apply(c,changed,"stale",entries("choose",SIG,
        MATCH.replace("constant::tones::Mode","Constant_"+ids["mode"]),PRE,POST),succeeds=False)
    assert "exact nominal" in err["message"],err
    pair = apply(c,w,"forward",entries("relay",CALLER,source,PRE,POST))
    ids.update(pair["identities"])
    report = verify(c,pair)["report"]["report"]
    assert report["calls"] == [dict(caller_impl_hash=ids["relay"],callee_impl_hash=ids["choose"],
                                    required_contract_hash=selected["contract_hash"])]
    assert len(report["checks"]) == 2 and all(
        r["body"]==r["refinement"]=="verified" for r in report["checks"])
    assert verify(c,pair)["cache_stats"]["verdicts"]["hits"]>0
    assert c.call(TOOL,dict(scope=scope(w),parameters=PARAMS),succeeds=False)["code"]=="StaleRevision"
    observe(c,scope(pair),ids)
    return publish(c,pair),ids


def run(binary,work):
    with session(binary,work/"author") as c:
        pub,ids = author(c)
        edited = c.call("open_workspace",dict(package_name="tones"))
        replacement = entries("choose",SIG,MATCH.replace("match last","match first"),PRE,POST)
        replacement[-1]["expected_implementation"] = ids["choose"]
        stale = apply(c,edited,"rebind",replacement,succeeds=False)
        assert "nominal" in stale["message"],stale
        selected = dict(package_name="tones")
        original = snapshot(c,selected,ids)
        expected = observe(c,selected,ids)
        path = clean_git_package(work/"tones",pub)
    for store in ("file","sqlite"):
        with session(binary,work/store,store) as c:
            c.call("import_package",dict(path=str(path)))
            assert snapshot(c,selected,ids) == original
            assert observe(c,selected,ids) == expected
            client = apply(c,create(c,"client"),"pin",[dict(op="put_import",library="tones",
                type="native_package",version=pub["version_hash"])])
            assert observe(c,scope(client),ids) == expected
            for level in (0,3):
                built = c.call("build_package",dict(selected,target=LINUX,optimize=bool(level)))
                aliases = "".join(f"use llmlang_native::{v} as {k.split('.')[-1]};" for k,v in built["exports"].items())
                run_native_witness(work,built,level,store,aliases+
                    f"use llmlang_native::Constant_{ids['mode']} as Mode;"+
                    f"use llmlang_native::Constant_{ids['other']} as Other;"+"""
fn main() {
    let modes = [Mode::Empty,Mode::Data(3,false),Mode::Data(-4,true)];
    for first in modes {
        for last in modes {
            for gate in [Other::Empty,Other::Data(0,false),Other::Data(1,true)] {
                for fallback in [false,true] {
                    let expected = fallback || (matches!(first,Mode::Data(_,true))
                        && matches!(gate,Other::Data(_,true)) && !matches!(last,Mode::Data(_,false)));
                    assert_eq!(choose(first,gate,last,fallback,true),expected);
                    assert_eq!(relay(gate,last,first,fallback,true),expected);
                }
            }
        }
    }
}""")
            print(store,"54 cases per export, O0 and O3 passed")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(),Path(tmp))
