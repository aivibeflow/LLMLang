"""Contract-checked scalar providers in concrete Option and Result bodies."""
from copy import deepcopy
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_cycle_e2e import create, publish, scope, session, verify
from unified_size_spelling_e2e import apply, digest
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness
from unified_sum_contracts_e2e import contract, form, FLAG, ROUTE, NESTED

LEAF = "(x: Bool) -> Bool"
GATE = """{ match choice {
    Some(on) if on => return supply::keep(on),
    Some(off) => fallback,
    None => fallback,
} }"""
CHAIN = '(a: "Result<Bool, I32>", b: "Result<Bool, I32>", first: ByteVec, second: ByteVec, fallback: Bool) -> "Result<Bool, I32>"'
FORWARD = "{ a?; let held = first; b?; let confirmed = supply::keep(fallback); Ok(confirmed) }"


def setup(c, provider, package, guarantee="result"):
    return apply(c, create(c, package), "requirements", [
        dict(op="put_import", library="supply", type="native_package", version=provider["version_hash"]),
        contract("required", "x", guarantee),
        dict(op="put_interface", id="req", name="supply.keep", signature=LEAF,
             public_contract={"local":"required"}),
        *form(package, "check", LEAF, "{ return x; }", "x", "result")])


def native(root, built, level, backend):
    aliases = "".join(f"use llmlang_native::{built['exports']['client.'+key]} as {key};\n"
                      for key in ("gate","local","pinned","forward","both"))
    run_native_witness(root, built, level, backend, aliases + r"""
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
struct Watch;
#[global_allocator]
static ALLOC: Watch = Watch;
static FIRST: AtomicUsize = AtomicUsize::new(0);
static SECOND: AtomicUsize = AtomicUsize::new(0);
static LOG: AtomicUsize = AtomicUsize::new(0);
// Delegate all allocations unchanged. Record only the two owned buffers,
// without allocating or formatting inside dealloc.
unsafe impl GlobalAlloc for Watch {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 { System.alloc(layout) }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        for (ptr,id) in [(&FIRST,1),(&SECOND,2)] {
            if ptr.load(SeqCst) == p as usize { LOG.store(LOG.load(SeqCst)*10+id,SeqCst); }
        }
        System.dealloc(p,layout)
    }
}
fn main() {
    for choice in [None, Some(true), Some(false)] {
        assert!(gate(choice,true).unwrap());
        assert!(local(choice,true).unwrap());
        assert!(pinned(choice,true).unwrap());
        for outcome in [Ok(false),Ok(true),Err(-7)] {
            assert!(both(choice,outcome,true).unwrap());
        }
    }
    for a in [Ok(true), Ok(false), Err(i32::MIN)] {
        for b in [Ok(true), Ok(false), Err(i32::MAX)] {
            let first = vec![1;37];
            let second = vec![2;71];
            FIRST.store(first.as_ptr() as usize,SeqCst);
            SECOND.store(second.as_ptr() as usize,SeqCst);
            LOG.store(0,SeqCst);
            let actual = forward(a,b,first,second,true);
            FIRST.store(0,SeqCst);
            SECOND.store(0,SeqCst);
            assert_eq!(LOG.load(SeqCst), if a.is_err() {21} else {12});
            assert_eq!(actual.unwrap(),a.and(b).map(|_|true));
        }
    }
}
""")

def controls(c, provider, ids, pin):
    ws = setup(c, provider, "negative")
    wrong = [
        FORWARD.replace("b?;", "let again = first; b?;"),
        FORWARD.replace("b?;", "core::mem::forget(held); b?;"),
        FORWARD.replace("keep(fallback)", "keep(held)"),
        FORWARD.replace("b?;", "a?;"),
        FORWARD.replace("supply::keep", "supply::absent"),
        FORWARD.replace("supply::keep(fallback)", pin.replace(ids["check"], "0"*64)),
        FORWARD.replace("supply::keep(fallback)", pin.replace(ws["identities"]["required"], "0"*64)),
    ]
    for i, body in enumerate(wrong):
        error = apply(c,ws,f"invalid{i}",form("negative","bad",CHAIN,body,"fallback","fallback"),succeeds=False)
        assert error["code"] == "ValidationFailed", error
    bad = [
        (FLAG,GATE.replace("=> fallback,", "=> supply::keep(off),",1),"fallback","result"),
        (FLAG,GATE.replace("=> fallback,", "=> negative::check(off),",1),"fallback","result"),
        (FLAG,GATE.replace("supply::keep","negative::check"),"fallback","result == False"),
        (CHAIN,FORWARD,"True","True"),
    ]
    for i, data in enumerate(bad):
        ops = form("negative","bad",*data)
        if i == 3:
            # An empty caller contract cannot bypass the application condition.
            ops[0]["rules"] = []
        edit = apply(c,setup(c,provider,"negative"),f"bad{i}",ops)
        preview = c.call("verify_workspace",scope(edit))
        report = preview["report"]["report"]
        assert not preview["report"]["ok"] and report["status"] == "REJECTED", (i,report["status"])
        failure, = preview["failures"]
        witness = failure["evidence"]
        if i in (0,3):
            assert failure["required_interface"]["interface_hash"] == ids["req"]
            assert failure["contract"]["contract_hash"] == ids["required"]
            assert witness["status"] == "confirmed-contract"
            assert "observed_outcome" not in witness
        else:
            assert witness["status"] == "confirmed-source"
        if i != 2:
            assert witness["kind"] == "callee-precondition"
            assert witness["invalid_call"]["arguments"] == {"x":False}
        else:
            assert witness["kind"] == "body-postcondition"
        print(i,report["status"],witness["kind"],witness["status"])
        assert preview["cache_stats"]["verdicts"]["misses"] > 0
        assert any(check["body"] == "error" for check in report["checks"])
        refused = c.call("commit_workspace", scope(edit), succeeds=False)
        assert refused["code"] == "VerificationFailed", refused
    # The installed provider still guarantees equality. A caller that only
    # retained True cannot use that stronger implementation fact in its body.
    edit = apply(c,setup(c,provider,"negative","True"),"weak",
                 form("negative","gate",FLAG,GATE,"fallback","result"))
    assert edit["identities"]["gate"] != ids["gate"]
    preview = c.call("verify_workspace",scope(edit))
    assert preview["dependency_upgrade"]["ok"] and not preview["report"]["ok"]
    assert preview["cache_stats"]["verdicts"]["misses"] > 0
    assert any(check["body"] == "error" for check in preview["report"]["report"]["checks"])
    assert c.call("commit_workspace",scope(edit),succeeds=False)["code"] == "VerificationFailed"
    print("weak guarantee",preview["report"]["report"]["status"])
    print("refused",len(wrong),"at apply,",len(bad)+1,"at verify and commit")


def exercise(binary, root):
    with session(binary,root/"author") as c:
        leaf = apply(c, create(c, "supply"), "provide",
                     form("supply", "keep", LEAF, "{ return x; }", "True", "result == x"))
        provider = publish(c, leaf)
        w = setup(c, provider, "client")
        ids = w["identities"]
        pin = f'call("{ids["check"]}", "{ids["required"]}", fallback)'
        forms = {
            "gate": (FLAG,GATE,"fallback","result"),
            "local": (FLAG,GATE.replace("supply::keep","client::check"),"fallback","result"),
            "pinned": (FLAG,GATE.replace("None => fallback","None => "+pin),"fallback","result"),
            "both": (ROUTE,NESTED.replace("return value",
                "{ let answer = supply::keep(value); return client::check(answer); }"),"fallback","result"),
            "forward": (CHAIN,FORWARD,"fallback","fallback"),
        }
        for key, data in forms.items():
            w = apply(c,w,key,form("client",key,*data))
            ids.update(w["identities"])
        verified = verify(c,w)
        assert verified["cache_stats"]["verdicts"]["misses"] > 0
        report = verified["report"]["report"]
        assert report["status"] == "VERIFIED"
        assert all(check["body"] == check["refinement"] == "verified" for check in report["checks"])
        assert {call["caller_impl_hash"] for call in report["calls"]} == {ids["local"],ids["pinned"],ids["both"]}
        assert all(call["callee_impl_hash"] == ids["check"] and
                   call["required_contract_hash"] == ids["required"] for call in report["calls"])
        assert ids["required"] != leaf["identities"]["keep_rules"]
        receipts = verified["dependency_upgrade"]["checks"]
        assert {r["caller_impl_hash"] for r in receipts} == {ids[key] for key in ("gate","pinned","forward","both")}
        for r in receipts:
            assert r["status"] == "VERIFIED" and not r["assumptions"]
            assert r["candidate_version"] == provider["version_hash"] and r["qualified_interface"] == "supply.keep"
            assert r["required_interface_hash"] == ids["req"] and r["required_contract_hash"] == ids["required"]
            assert r["provided_contract_hash"] == leaf["identities"]["keep_rules"]
            assert r["impl_hash"] == leaf["identities"]["keep"]
            assert r["implementation_proof"]["backend"] == r["refinement_proof"]["backend"] == "Boogie"
            assert r["implementation_proof"]["query_hash"] != r["refinement_proof"]["query_hash"]
        warm = verify(c,w)["cache_stats"]["verdicts"]
        assert warm["hits"] > 0 and warm["misses"] == 0, warm
        print("author",len(report["checks"]),"checks",len(receipts),"receipts",warm)
        pub = publish(c,w)
        assert pub["imports"] == {"supply:native_package":provider["version_hash"]}
        rows = c.call("inspect_spg", {"package_name":"client","mode":"raw"})["tables"]["functions"]
        replay = []
        for key, (sig, _, pre, post) in forms.items():
            row = rows[ids[key]]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            assert row["providedContractHash"] == ids[key+"_rules"]
            assert ids[key] == digest("llmlang-implementation/v2", dict(
                function_signature_hash=row["functionSignatureHash"], body_hash=row["bodyHash"],
                provided_contract_hash=row["providedContractHash"]))
            replay.extend(form("client",key,sig,row["canonicalBody"],pre,post)[:2])
        assert ids["check"] in rows[ids["local"]]["canonicalBody"]
        assert "supply::keep" in rows[ids["gate"]]["canonicalBody"].replace(" ","")
        edit = apply(c,c.call("open_workspace",{"package_name":"client"}),"replay",replay)
        assert all(edit["identities"][key] == ids[key] for key in forms)
        assert publish(c,edit)["version_hash"] == pub["version_hash"]
        source = clean_git_package(root/"provider",provider)
        client = clean_git_package(root/"consumer",pub)
        controls(c,provider,ids,pin)
    contexts = None
    for backend in ("file","sqlite"):
        with session(binary,root/backend,backend) as c:
            refused = c.call("import_package",{"path":str(client)},succeeds=False)
            assert refused["code"] == "MissingDependency", refused
            for checkout, expected in [(source,provider),(client,pub)]:
                restored = c.call("import_package", {"path":str(checkout)})
                assert restored["version_hash"] == expected["version_hash"]
            assert c.call("inspect_spg",{"package_name":"client","mode":"raw"})["tables"]["functions"] == rows
            ws = c.call("open_workspace", {"package_name":"client"})
            cold = verify(c,ws)
            assert cold["report"]["report"]["boogie_source_sha256"] == report["boogie_source_sha256"]
            assert {r["verification_context_hash"] for r in cold["dependency_upgrade"]["checks"]} == {
                r["verification_context_hash"] for r in receipts}
            args = dict(package_name="client",target="linux-x86_64",expected_version_hash=pub["version_hash"])
            for level in (0,3):
                built = c.call("build_package",dict(args,optimize=bool(level)))
                inputs = built["build_inputs"]
                assert inputs["imports"] == pub["imports"]
                assert inputs["resolved_dependencies"] == [dict(importer="client", library="supply",
                    imports={},version_hash=provider["version_hash"])]
                assert [b["impl_hash"] for b in inputs["bindings"] if b["package_name"] == "supply"] == [
                    leaf["identities"]["keep"]]
                if contexts is None:
                    contexts = inputs["refinement_contexts"]
                    assert len(set(contexts)) == 4
                assert contexts == inputs["refinement_contexts"]
                if level == 0:
                    stale = deepcopy(inputs)
                    stale["refinement_contexts"].pop()
                    for change in (dict(expected_build_inputs=stale),
                                   dict(expected_imports={"supply:native_package":"0"*64})):
                        err = c.call("build_package",{**args,**change},succeeds=False)
                        assert err["code"] == "MissingDependency", err
                native(root,built,level,backend)
            print(backend,pub["version_hash"],"O0/O3")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(),Path(tmp))
