"""Ordinary MCP for explicit pairs_in_order callers, including move-only elements."""

from pathlib import Path
from tempfile import TemporaryDirectory
import os
import subprocess
import sys
from check_sum_calls import VERSION, apply, create, io, verify, publish, hashed, package_tables, digest
from check_linux_iterators import provider
from check_observation_calls import replay
from check_stdlib_search_selection import inventory, BASE, CORE, APP

CONTRACT = dict(io.PLAIN, rules=[dict(kind="ensures", predicate="pairs_in_order(left, right)")])
MIXED = (("ByteVec", "I32"), ("I32", "ByteVec"))
SAME = (("ByteVec", "ByteVec"), ("I32", "I32"))


def providers(c):
    sig, src, rule = provider("zip")
    assert rule == CONTRACT["rules"][0]["predicate"]
    start = create(c, "stdlib")
    for i, (old, new) in enumerate(
        [
            ("into_iter(right)", "into_iter(iterator::into_iter(right))"),
            ("iterator::into_iter(right)", "right"),
            ("move ||", "||"),
            ("&mut left", "&mut right"),
            ("Some((a, b))", "Some((b, a))"),
            ("Some((a, b))", "Some((a, a))"),
            ("Some((a, b))", "None"),
            ("return None;", "continue;"),
            (
                "for a in &mut left {\n            for b in &mut right",
                "for b in &mut right {\n            for a in &mut left",
            ),
        ]
    ):
        assert old in src
        err = apply(
            c,
            start,
            "mutate" + str(i),
            [VERSION, CONTRACT, *io.public_function("stdlib", "zip", sig, src.replace(old, new))],
            succeeds=False,
        )
        assert err["code"] in ["InvalidArguments", "ValidationFailed"], err
    ws = apply(c, start, "zip", [VERSION, CONTRACT, *io.public_function("stdlib", "zip", sig, src)])
    ids = ws["identities"]
    assert ids["zip"] == "cd15f9cc9ed2f8b17890de9654d0fbc00ba4c86c3efe296ebc17abf8d659f992"
    assert ids["plain"] == "18fa62431b449f6237b5b73563c78a7e0d32da16c4a0238d23b5af8ed11486ac"
    for profile in [CORE, APP]:
        binding = inventory(BASE / profile / "stdlib", ("x86_64", "linux"))["roles"]["stdlib.zip"]
        assert binding["interface"] == ids["zip_api"] and binding["contract"] == ids["plain"]
        assert binding["selected"] == binding["portable"]["implementation"] == ids["zip"]
        assert (
            binding["portable"]["body"] == "74e13ce1bdbb23f1145ec890aec2bf297ccf90ec90cc4d7f829f63626ef3e602"
        )
    return ws, ids


def name(types):
    return "zip_" + "_".join(types).lower()


def caller(ids, types):
    a, b = types
    sig = f"(left: Iterator<{a}>, right: IntoIterator<{b}>) -> Iterator<Pair<{a},{b}>>"
    src = f'{{ call::<{a}, {b}>("{ids["zip"]}", "{ids["plain"]}", left, right) }}'
    return io.linux_function("stdlib", name(types), sig, src)


def controls(c, ws, ids):
    for types in [MIXED[0], SAME[0]]:
        fn, api, bind = caller(ids, types)
        text = fn["canonical_body"]
        args = "::<" + ", ".join(types) + ">"
        cases = []
        for old, new in [
            (ids["zip"], "0" * 64),
            (ids["plain"], ids["zip"]),
            (args, ""),
            (args, "::<ByteVec>"),
            (args, "::<I32, ByteVec>"),
            (args, "::<Shared<ByteVec>, I32>"),
            (args, "::<ByteVec, I32, I32>"),
            ("left, right", "right, left"),
            ("left, right", "left, left"),
            ("left, right", "right, right"),
            ("left, right", "&mut left, right"),
            ("left, right", "left, &right"),
            ("{ ", "{ let saved = left; "),
            ("{ ", "{ let loan = &right; "),
            ("{ ", "{ " + text[2:-2] + "; "),
        ]:
            assert old in text
            cases.append([CONTRACT, dict(fn, canonical_body=text.replace(old, new)), api, bind])
        sig = api["signature"]
        for old, new in [
            ("left: Iterator", "left: MutIterator"),
            ("right: IntoIterator", "right: Iterator"),
            ("Pair<ByteVec,", "Pair<I32,"),
            ("left: Iterator<ByteVec>", "left: Iterator<Shared<ByteVec>>"),
        ]:
            assert old in sig
            cases.append([CONTRACT, *io.linux_function("stdlib", "invalid", sig.replace(old, new), text)])
        cases.append([io.PLAIN, fn, api, bind])
        assert len(cases) == 20
        for i, ops in enumerate(cases):
            err = apply(c, ws, name(types) + str(i), ops, succeeds=False)
            assert err["code"] in ["InvalidArguments", "ValidationFailed"], err


def author(c, ws, ids, batch):
    if batch == SAME:
        # Even a verified caller with this exact postcondition and the
        # requested concrete signature cannot serve as the generic provider.
        forged = dict(ids, zip=ids[name(MIXED[0])])
        fn, api, bind = caller(forged, MIXED[0])
        bind["expected_implementation"] = forged["zip"]
        err = apply(c, ws, "closed_as_generic", [CONTRACT, fn, api, bind], succeeds=False)
        assert "exact traversal provider" in err["message"], err
    stage = apply(
        c, ws, "add" + name(batch[0]), [CONTRACT, *[op for types in batch for op in caller(ids, types)]]
    )
    ids.update(stage["identities"])
    report = verify(c, stage)["report"]["report"]["sequence_checks"]
    return publish(c, stage), report


def check(c, built, ids, report, batches):
    tables = package_tables(c, "stdlib")
    pin = ids["zip"]
    contract = ids["plain"]
    base = [j for j in report if j["implementation_hash"] == pin]
    assert all(j["status"] == "VERIFIED" and j["contract_hash"] == contract for j in base)
    assert sorted(j["kind"] for j in base) == sorted(
        ["body_conformance", "public_refinement"] + ["call_refinement"] * (2 * len(batches))
    )
    rule = base[0]["rule_hash"]
    assert rule == "9a262c9f0ece3d73aa06664181d06547e532b2fd00e4941e4176dc599174cb8c"
    assert (
        tables["functions"][pin]["bodyHash"]
        == "74e13ce1bdbb23f1145ec890aec2bf297ccf90ec90cc4d7f829f63626ef3e602"
    )
    ledger = []
    for batch in batches:
        for types in batch:
            impl = ids[name(types)]
            row = tables["functions"][impl]
            ast = row["semanticBody"]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast)
            node = ast["body"]
            assert node["call"] == dict(impl_hash=pin, required_contract_hash=contract)
            assert node["type_arguments"] == list(types)
            assert node["arguments"] == node["move"] == node["retained_input_borrows"] == [0, 1]
            assert [j["rule_hash"] for j in base if j.get("caller_impl_hash") == impl] == [rule]
            ctx = {
                k: built["build_inputs"][k]
                for k in ["language_version", "language_component_registry_digest"]
            }
            ctx.update(
                caller_provided_contract_hash=contract,
                callee_provided_contract_hash=contract,
                dependencies={},
                type_arguments=list(types),
            )
            context = hashed("llmlang-verification-context/v1", ctx)
            key = hashed(
                "llmlang-verification-obligation/v1",
                dict(
                    kind="call_compatibility",
                    caller_impl_hash=impl,
                    callee_impl_hash=pin,
                    caller_required_contract_hash=contract,
                    verification_context_hash=context,
                ),
            )
            assert tables["verification_obligations"][key]["verificationContextHash"] == context
            checks = [j for j in report if j["implementation_hash"] == impl]
            assert sorted(j["kind"] for j in checks) == ["body_conformance", "public_refinement"], checks
            for j in checks:
                assert j["status"] == "VERIFIED" and j["rule_hash"] == rule
                assert j["zip_call"] == dict(
                    profile="stdlib.zip", type_arguments=list(types), obligation_hash=key
                )
                assert j["iterator_providers"] == [
                    dict(implementation_hash=pin, contract_hash=contract, rule_hash=rule)
                ]
            ledger.append([impl, pin, contract, rule, row["bodyHash"], context, key])
    return ledger


def witness(work, built, store, extended):
    assert built["verification_status"] == "unchecked"
    imports = "".join(
        f"use restored::{built['exports']['stdlib.'+name(types)]} as {name(types)};\n"
        for types in (MIXED + SAME if extended else MIXED)
    )
    source = imports + r"""
use std::cell::RefCell;
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicUsize,Ordering::SeqCst};
static OWNER:AtomicUsize=AtomicUsize::new(0);
static DROPS:AtomicUsize=AtomicUsize::new(0);
struct Watch;
#[global_allocator] static ALLOCATOR:Watch=Watch;
unsafe impl GlobalAlloc for Watch {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {System.alloc(l)}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout){
        if OWNER.compare_exchange(p as usize,0,SeqCst,SeqCst).is_ok() {
            DROPS.fetch_add(1,SeqCst);
        }
        System.dealloc(p,l)
    }
}
struct Right<'a,I>(&'a RefCell<String>,I);
impl<I:Iterator> IntoIterator for Right<'_,I>{
    type Item=I::Item;
    type IntoIter=I;
    fn into_iter(self)->I {self.0.borrow_mut().push('C'); self.1}
}
fn main(){
    let trace=RefCell::new(String::with_capacity(16));
    let discarded=vec![7;13001];
    let moved=vec![7;13001];
    let addr=moved.as_ptr();
    OWNER.store(discarded.as_ptr() as usize,SeqCst);
    let mut left=[None,Some(discarded),Some(moved),None].into_iter();
    let mut right=[None,Some(-5)].into_iter();
    let l=std::iter::from_fn(||{trace.borrow_mut().push('L');left.next().unwrap()});
    let r=std::iter::from_fn(||{trace.borrow_mut().push('R');right.next().unwrap()});
    let mut zipped=zip_bytevec_i32(l,Right(&trace,r));
    assert_eq!(&*trace.borrow(),"C");
    assert_eq!(zipped.next(),None);
    assert_eq!(&*trace.borrow(),"CL");
    assert_eq!(DROPS.load(SeqCst),0);
    assert_eq!(zipped.next(),None);
    assert_eq!(&*trace.borrow(),"CLLR");
    assert_eq!(DROPS.load(SeqCst),1);
    let (item,number)=zipped.next().unwrap();
    assert_eq!((item.as_ptr(),number),(addr,-5));
    assert_eq!(zipped.next(),None);
    assert_eq!(&*trace.borrow(),"CLLRLRL");
    drop(zipped);

    let mut a=[-1,2].into_iter();
    let mut b=[vec![8],vec![9]].into_iter();
    let mut cursor=zip_i32_bytevec(&mut a,&mut b);
    assert_eq!(cursor.next(),Some((-1,vec![8])));
    drop(cursor);
    assert_eq!(a.next(),Some(2));
    assert_eq!(b.next(),Some(vec![9]));
"""
    if extended:
        source += r"""
    let x=vec![42];let y=vec![42];
    let pair=(x.as_ptr(),y.as_ptr());
    assert_ne!(pair.0,pair.1);
    let (u,v)=zip_bytevec_bytevec([x].into_iter(),[y]).next().unwrap();
    assert_eq!((u.as_ptr(),v.as_ptr()),pair);
    assert_eq!(zip_i32_i32([3,1].into_iter(),[2,4]).collect::<Vec<_>>(),[(3,2),(1,4)]);
"""
    level = "O3" if store == "sqlite" else "O0"
    label = "pair" + str(int(extended))
    exe = io.compile_witness(work, built, level, label, source + "}\n")
    subprocess.run([exe], check=True, timeout=30)
    if not extended:
        return
    # Independent backend diagnostics for retained borrows and moved inputs.
    for i, (args, access, code) in enumerate(
        [
            ("&mut a,&mut b", "a.next()", "E0499"),
            ("&mut a,&mut b", "b.next()", "E0499"),
            ("a,b", "a.next()", "E0382"),
            ("a,b", "b.next()", "E0382"),
        ]
    ):
        src = work / f"reuse{i}.rs"
        src.write_text(imports + f"""fn main(){{
            let mut a=[-1,2].into_iter();
            let mut b=[vec![8],vec![9]].into_iter();
            let mut cursor=zip_i32_bytevec({args});
            let _={access};
            let _=cursor.next();
        }}""")
        proc = subprocess.run(
            [
                os.environ.get("RUSTC", "rustc"),
                "--edition=2021",
                "--target",
                "x86_64-unknown-linux-gnu",
                "--emit=metadata",
                str(src),
                "--extern",
                f"restored={work}/librestored_{label}_{level}.rlib",
                "--out-dir",
                str(work),
            ],
            capture_output=True,
            text=True,
            timeout=30,
        )
        assert proc.returncode and f"error[{code}]" in proc.stderr, proc.stderr


def run(server, work, store):
    ledger = replay(server, work, store, providers, controls, author, check, witness, MIXED, SAME)
    assert ledger[0][1] == ledger[1][1][:2]
    for i in [0, 4, 5, 6]:
        assert len({r[i] for r in ledger[1][1]}) == 4
    print(store, [r[0] for r in ledger], hashed("adr045-zip-call", ledger))
    return ledger


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        results = [run(Path(sys.argv[1]).resolve(), Path(d) / store, store) for store in ["file", "sqlite"]]
        assert results[0] == results[1]
        assert (
            hashed("adr045-zip-call", results[0])
            == "d777b6303ab82678c4abe709b9125a592c75c1febff9c2f09fd92eb213da51ac"
        )
