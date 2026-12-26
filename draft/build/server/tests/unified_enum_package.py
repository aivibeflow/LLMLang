"""Cross-package Copy enum calls and lexically scoped payload reads over ordinary MCP."""
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_multi_enum import SIG, CALLER, PARAMS, MATCH, PRE, POST
from unified_nominal_enum import AUTO, entries, types, digest
from unified_parameter_discovery import (LINUX, TARGET, TOOL, apply, clean_git_package,
    create, publish, query, scope, session, verify)
from unified_record_mutation import run_native_witness
from unified_sum_contracts_e2e import form

CAPTURE = MATCH.replace("if active => active", "if active => ok").replace(
    "Empty => enabled", "Empty if allow => ok, constant::tones::Mode::Empty => fallback")


SCORE_SIG = "(first: Enum<tones.Mode>, gate: Enum<tones.Other>) -> I32"
SCORE = """{ match first {
    constant::tones::Mode::Data(x, ok) => match gate {
        constant::tones::Other::Data(y, flag) if ok => x,
        constant::tones::Other::Data(z, live) => z,
        constant::tones::Other::Empty => x,
    },
    constant::tones::Mode::Empty => 0i32,
} }"""


def score_native(c,work,store,level,ids):
    built = c.call("build_package",dict(package_name="tones",target=LINUX,optimize=bool(level)))
    run_native_witness(work,built,level,store+"_score",
        f"use llmlang_native::{built['exports']['tones.score']} as score;"+
        f"use llmlang_native::Constant_{ids['mode']} as Mode;"+
        f"use llmlang_native::Constant_{ids['other']} as Other;"+"""
fn main() {
    for x in [i32::MIN,-3,i32::MAX] {
        for ok in [false,true] {
            let gate = Other::Data(17,!ok);
            let first = Mode::Data(x,ok);
            assert_eq!(score(first,gate),if ok { x } else { 17 });
            assert_eq!(score(first,Other::Empty),x);
            assert_eq!(score(Mode::Empty,gate),0);
        }
    }
}""")


def retain(version):
    def enum(key,name):
        return dict(op="put_enum",id=key,name="tones."+name,copy_policy="copyable",
                    variants=[dict(name="Data",payload=["I32","Bool"]),dict(name="Empty",payload=[])])
    rows = entries("choose",SIG,CAPTURE,PRE,POST)
    return [enum("mode","Mode"),enum("other","Other"),
            dict(op="put_import",type="native_package",library="tones",version=version),rows[0],rows[-2]]


def relay(source):
    rows = form("client","relay",CALLER,source,PRE,POST)
    for i in (-3,-1):
        rows[i].update(TARGET)
    return rows


def controls(c,base):
    for i,(body,msg) in enumerate([
        (CAPTURE.replace("if ok => match gate","if x => match gate"),"wrong nominal"),
        (CAPTURE.replace("if allow => ok","if x => ok"),"wrong nominal"),
        (CAPTURE.replace("if active => ok","if active => x"),"wrong nominal"),
        (CAPTURE.replace("if active => ok","if active => deny"),"outside"),
        (CAPTURE.replace("Other::Empty => fallback","Other::Empty => allow"),"outside"),
        (CAPTURE.replace("if active => ok","if active => inactive"),"outside"),
        (CAPTURE.replace("Other::Data","Mode::Data"),"exact nominal"),
    ]):
        err = apply(c,base,"wrong"+str(i),entries("reject",SIG,body,PRE,POST),succeeds=False)
        assert msg in err["message"],err
    wrong = apply(c,types(c),"wrong",entries("choose",SIG,CAPTURE.replace(
        "inactive) => fallback","inactive) => inactive"),PRE,POST))
    fail = c.call("verify_workspace",scope(wrong))
    assert not fail["report"]["ok"] and fail["failures"][0]["evidence"]["status"]=="confirmed-source"
    assert c.call("commit_workspace",scope(wrong),succeeds=False)["code"]=="VerificationFailed"


def rejected(c,version,source):
    ws = create(c,"client")
    for i in range(4):
        ops = retain(version)
        if i==0:
            ops[0]["variants"].reverse()
        elif i==1:
            ops[2]["version"] = "0"*64
        elif i==2:
            ops[-1]["signature"] = CALLER
        else:
            ops[-2]["rules"][1]["predicate"] = "result"
        err = apply(c,ws,"stale"+str(i),ops,succeeds=False)
        assert ("prototype differs","unavailable unified package","prototype differs","public contract")[i] in err["message"],err
    held = apply(c,ws,"base",retain(version))
    for i,body in enumerate([source.replace("first, gate","gate, first"),
                             source.replace("last","first"),source.replace("choose","other")]):
        apply(c,held,"order"+str(i),relay(body),succeeds=False)
    wrong = apply(c,held,"badpre",relay(source.replace("fallback, enabled","enabled, fallback")))
    fail = c.call("verify_workspace",scope(wrong))
    assert fail["dependency_upgrade"]["ok"] and not fail["report"]["ok"],fail
    assert fail["report"]["report"]["status"]=="REJECTED",fail["report"]["report"]["checks"]
    witness = fail["failures"][0]["evidence"]
    assert witness["kind"]=="callee-precondition" and witness["status"]=="confirmed-contract",witness
    assert witness["invalid_call"]["arguments"]==dict(enabled=False,fallback=True),witness
    assert c.call("commit_workspace",scope(wrong),succeeds=False)["code"]=="VerificationFailed"
    assert not any(r["interface_name"]=="client.relay" for r in query(c,scope(wrong),PARAMS,**AUTO)["matches"])
    # A verified provider does not prove a stronger caller postcondition.
    held = apply(c,create(c,"client"),"retain",retain(version))
    stronger = relay(source)
    stronger[0]["rules"][1]["predicate"] = "result"
    wrong = apply(c,held,"stronger",stronger)
    fail = c.call("verify_workspace",scope(wrong))
    assert fail["dependency_upgrade"]["ok"] and not fail["report"]["ok"]
    assert any(r["body"]=="error" for r in fail["report"]["report"]["checks"])
    assert c.call("commit_workspace",scope(wrong),succeeds=False)["code"]=="VerificationFailed"


def receipt(c,w,pub,provider,caller):
    result = verify(c,w)
    check, = result["dependency_upgrade"]["checks"]
    assert check["caller_impl_hash"] == caller and check["impl_hash"] == provider["choose"]
    assert check["candidate_version"] == pub["version_hash"] and not check["assumptions"]
    assert check["provided_contract_hash"] == provider["choose_rules"]
    assert check["required_contract_hash"] == check["candidate_contract_hash"] == provider["choose_public"]
    assert check["candidate_interface_hash"] == provider["choose_api"]
    assert check["implementation_proof"]["backend"]=="Boogie"
    report = result["report"]["report"]
    assert report["checks"] and all(r["body"]==r["refinement"]=="verified" for r in report["checks"])
    return check["verification_context_hash"],report["boogie_source_sha256"]


def observe(c,ids,provider):
    selected = dict(package_name="client")
    matches = query(c,selected,PARAMS,only_features=[],**AUTO)["matches"]
    assert {r["impl_hash"] for r in matches}=={ids["relay"],provider["choose"]},matches
    raw = c.call("inspect_spg",dict(selected,mode="raw"))["tables"]
    row = raw["functions"][ids["relay"]]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",row["semanticBody"])
    edge = row["semanticBody"]["body"]["operation"]["package"]
    assert edge["kind"]=="package_call" and edge["slots"]==[2,0,1,3,4]
    assert edge["reference"]["required_interface_hash"]==provider["choose_api"]
    assert "impl_hash" not in edge["reference"]
    inline = c.call("inspect_spg",dict(selected,mode="inline",table="functions"))["tables"]["functions"]
    assert "tones::choose(first, gate, last, fallback, enabled)" in inline[ids["relay"]]["named_text"]["text"]
    provider_row = c.call("inspect_spg",dict(package_name="tones",mode="raw"))["tables"]["functions"][provider["choose"]]
    assert provider_row["bodyHash"] == digest("llmlang-semantic-ast/v1",provider_row["semanticBody"])
    outer = provider_row["semanticBody"]["body"]["operation"]["match"]["arms"][0]
    inner = outer["value"]["match"]["arms"][0]["value"]["match"]["arms"]
    assert inner[0]["value"]["payload"]==dict(depth=2,field=1)
    assert inner[2]["guard"]==dict(depth=1,field=1)
    return matches,raw,inline,provider_row


def run(binary,work):
    with session(binary,work/"author") as c:
        base = types(c)
        controls(c,base)
        w = apply(c,base,"choose",entries("choose",SIG,CAPTURE,"True",POST,(PRE,POST)) +
                  entries("score",SCORE_SIG,SCORE,"True","result >= -2147483648"))
        verify(c,w)
        provider = w["identities"]
        renamed = CAPTURE.replace("allow","permitted").replace("ok","accepted")
        alpha = apply(c,types(c),"rename",entries("choose",SIG,renamed,"True",POST,(PRE,POST)))
        assert alpha["identities"]["choose"]==provider["choose"]
        changed = CAPTURE.replace("if active => ok","if active => allow")
        other = apply(c,types(c),"scope",entries("choose",SIG,changed,"True",POST,(PRE,POST)))
        assert other["identities"]["choose"]!=provider["choose"]
        pub = publish(c,w)
        held = apply(c,create(c,"client"),"retain",retain(pub["version_hash"]))
        selected, = query(c,scope(held),PARAMS,**AUTO)["matches"]
        order = selected["function_signature_content"].split(")")[0][1:].split(", ")
        args = ", ".join(p.split(":")[0] for p in order)
        source = "{ "+selected["interface_name"].replace(".","::")+"("+args+") }"
        rejected(c,pub["version_hash"],source)
        pair = apply(c,held,"relay",relay(source))
        ids = {**held["identities"],**pair["identities"]}
        expected = receipt(c,pair,pub,provider,ids["relay"])
        assert verify(c,pair)["cache_stats"]["verdicts"]["hits"]>0
        client = publish(c,pair)
        original = observe(c,ids,provider)
        paths = [clean_git_package(work/p["package_name"],p) for p in (pub,client)]
        # Even a compatible implementation cannot silently relocate the caller.
        opened = c.call("open_workspace",dict(package_name="tones"))
        update = entries("choose",SIG,changed,"True",POST,(PRE,POST))
        update[-1]["expected_implementation"] = provider["choose"]
        changed_pub = publish(c,apply(c,opened,"replace",update))
        assert changed_pub["version_hash"]!=pub["version_hash"]
        stale = c.call(TOOL,dict(scope=dict(package_name="client"),parameters=PARAMS,target=LINUX,**AUTO),succeeds=False)
        assert stale["code"]=="MissingDependency",stale
    for store in ("file","sqlite"):
        with session(binary,work/store,store) as c:
            assert c.call("import_package",dict(path=str(paths[1])),succeeds=False)["code"]=="MissingDependency"
            for path,p in zip(paths,(pub,client)):
                assert c.call("import_package",dict(path=str(path)))["version_hash"]==p["version_hash"]
            assert observe(c,ids,provider)==original
            reopened = c.call("open_workspace",dict(package_name="client"))
            assert receipt(c,reopened,pub,provider,ids["relay"])==expected
            for level in (0,3):
                score_native(c,work,store,level,ids)
                args = dict(package_name="client",target=LINUX,optimize=bool(level))
                built = c.call("build_package",args)
                inputs = built["build_inputs"]
                assert inputs["resolved_dependencies"]==[dict(importer="client",library="tones",imports={},version_hash=pub["version_hash"])]
                assert [b["impl_hash"] for b in inputs["bindings"] if b["package_name"]=="tones"]==[provider["choose"]]
                if not level:
                    stale = deepcopy(inputs)
                    stale["resolved_dependencies"][0]["version_hash"]="0"*64
                    assert c.call("build_package",dict(args,expected_build_inputs=stale),succeeds=False)["code"]=="MissingDependency"
                    stale = deepcopy(inputs)
                    next(b for b in stale["bindings"] if b["package_name"]=="tones")["impl_hash"]="0"*64
                    assert c.call("build_package",dict(args,expected_build_inputs=stale),succeeds=False)["code"]=="MissingDependency"
                run_native_witness(work,built,level,store,
                    f"use llmlang_native::{built['exports']['client.relay']} as relay;"+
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
                    assert_eq!(relay(gate,last,first,fallback,true),expected);
                }
            }
        }
    }
}""")
            print(store,"54 cross-package cases at O0 and O3",expected)


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(),Path(tmp))
