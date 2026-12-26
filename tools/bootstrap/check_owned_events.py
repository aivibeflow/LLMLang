"""Ordinary local direct ADR-045/046 owned iteration and consumer calls."""

from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess
import sys
from check_sum_calls import (
    VERSION,
    apply,
    create,
    io,
    session,
    verify,
    publish,
    clean_git_package,
    hashed,
    package_tables,
    digest,
)
from check_sum_chains import stale_receipts
from check_sum_contracts import public_function
from check_linux_iterators import provider

SIGNATURE = "(cursor: MutIterator<ByteVec>) -> Option<ByteVec>"
SELECT = "<T>(first: Option<T>, second: Option<T>) -> Option<T>"


def providers(c):
    sig, source, rule = provider("next")
    contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=rule)])
    start = create(c, "stdlib")
    assert "return Some(item)" in source
    err = apply(
        c,
        start,
        "mutated",
        [
            VERSION,
            contract,
            *public_function("stdlib", "next", sig, source.replace("return Some(item)", "return None")),
        ],
        succeeds=False,
    )
    assert err["code"] in ["InvalidArguments", "ValidationFailed"]
    ws = apply(c, start, "next", [VERSION, contract, *public_function("stdlib", "next", sig, source)])
    pins = {"next": (ws["identities"]["next"], ws["identities"]["plain"])}
    assert pins["next"][0] == "1eda5da52fce5accec677611290fdbdfe6ddb45040b5ed2d3ba64d56065949ac"
    operations = [io.PLAIN]
    for name, body in [
        ("earlier", "{ match first { Some(value) => Some(value), None => second } }"),
        ("later", "{ match second { Some(value) => Some(value), None => first } }"),
        ("neither", "{ None }"),
    ]:
        operations.extend(public_function("stdlib", name, SELECT, body))
    ws = apply(c, ws, "select", operations)
    for name in ["earlier", "later", "neither"]:
        pins[name] = (ws["identities"][name], ws["identities"]["plain"])
    return ws, pins


def caller(pins, selector=None):
    def call(name, inputs):
        pin, contract = pins[name]
        return f'call::<ByteVec>("{pin}", "{contract}", {inputs})'

    event = call("next", "cursor")
    if selector is None:
        return io.linux_function("stdlib", "once", SIGNATURE, "{ " + event + " }")
    choice = call(selector, "left, right")
    return io.linux_function(
        "stdlib", "pair", SIGNATURE, f"{{ let left = {event}; let right = {event}; {choice} }}"
    )


def controls(c, ws, pins):
    original = caller(pins, "earlier")
    text = original[0]["canonical_body"]
    bad = [caller(pins, "neither")]
    for old, new in [
        (pins["next"][0], "0" * 64),
        (pins["next"][1], pins["earlier"][1]),
        (pins["next"][0], pins["earlier"][0]),
        ('", "'.join(pins["earlier"]), '", "'.join(pins["next"])),
        ("::<ByteVec>", ""),
        ("::<ByteVec>", "::<Shared<ByteVec>>"),
        ("::<ByteVec>", "::<I32>"),
        ("left, right", "left, left"),
        ("left, right", "right, left"),
        ("left, right", "cursor, right"),
        ("left, right", "&left, right"),
        ("let right", "let saved = left; let right"),
        ("let right", "let left"),
        ("let right", "let alias = &mut cursor; let right"),
        ("let right", "let leaked = &left; let right"),
        ("let right", "return left; let right"),
        ("cursor)", "&mut cursor)"),
        ("let left", "let moved = cursor; let left"),
    ]:
        assert old in text
        bad.append([dict(original[0], canonical_body=text.replace(old, new, 1)), *original[1:]])
    for sig in [
        SIGNATURE.replace("MutIterator", "Iterator"),
        SIGNATURE.replace("Option<ByteVec>", "MutIterator<ByteVec>"),
        SIGNATURE.replace("ByteVec", "I32"),
    ]:
        bad.append(io.linux_function("stdlib", "pair", sig, text))
    for edge in [("0" * 64, pins["next"][1]), (pins["next"][0], pins["earlier"][1]), pins["earlier"]]:
        bad.append(caller(dict(pins, next=edge)))
    for i, ops in enumerate(bad):
        err = apply(c, ws, "bad" + str(i), [io.PLAIN, *ops], succeeds=False)
        assert err["code"] in ["InvalidArguments", "ValidationFailed"], err
        if i == 0:
            assert "two-owner Option selector" in err["message"], err


def check(c, built, ids, pins, report, changed):
    tables = package_tables(c, "stdlib")
    inputs = built["build_inputs"]
    results = []
    # The ordinary workspace also verifies the prior immutable implementation
    # after a repin. Do not let its call proof stand in for the selected one.
    expected = {ids["once"], ids["pair"]}
    if changed:
        expected.add(ids["previous"])
    checks = [j for j in report if j["implementation_hash"] == pins["next"][0]]
    assert all(j["status"] == "VERIFIED" for j in checks)
    assert sorted(j["kind"] for j in checks if j["kind"] != "call_refinement") == [
        "body_conformance",
        "public_refinement",
    ]
    assert sorted(j["caller_impl_hash"] for j in checks if j["kind"] == "call_refinement") == sorted(expected)
    assert sorted(
        j["implementation_hash"]
        for j in report
        if j["kind"] == "owned_iterator_events" and j["status"] == "VERIFIED"
    ) == sorted(expected)
    for name in ["pair", "once"]:
        impl = ids[name]
        row = tables["functions"][impl]
        ast = row["semanticBody"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast)
        node = ast["body"]
        actors = ["next", "next", "later" if changed else "earlier"] if name == "pair" else ["next"]
        assert node["type_arguments"] == ["ByteVec"] * len(actors)
        (job,) = [
            j for j in report if j["implementation_hash"] == impl and j["kind"] == "owned_iterator_events"
        ]
        assert job["status"] == "VERIFIED" and len(job["applications"]) == len(actors)
        assert job["preferred_event"] == (int(changed) if name == "pair" else None)
        assert any(
            j["kind"] == "call_refinement"
            and j["implementation_hash"] == pins["next"][0]
            and j["caller_impl_hash"] == impl
            and j["status"] == "VERIFIED"
            for j in report
        )
        assert node["exit"] == (dict(call=2, move=[1, 2]) if name == "pair" else dict(move=1))
        assert job["iterator_providers"][0]["implementation_hash"] == pins["next"][0]
        sites = []
        for i, actor in enumerate(actors):
            pin, contract = pins[actor]
            assert node["calls"][i] == dict(impl_hash=pin, required_contract_hash=contract)
            ctx = {k: inputs[k] for k in ["language_version", "language_component_registry_digest"]}
            ctx.update(
                caller_provided_contract_hash=pins["earlier"][1],
                callee_provided_contract_hash=contract,
                dependencies={},
                type_arguments=["ByteVec"],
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
            receipt = tables["verification_obligations"][key]
            assert receipt["verificationContextHash"] == context and receipt["calleeImplHash"] == pin
            transition = (
                dict(
                    call=i,
                    exclusive_receiver=0,
                    before=i,
                    after=i + 1,
                    owned_slot=i + 1,
                    release_receiver="on_return",
                )
                if actor == "next"
                else dict(call=2, move=[1, 2])
            )
            site = hashed("owned-iterator-site/v1", impl, i, key, transition)
            assert job["applications"][i] == dict(
                ordinal=i, obligation_hash=key, transition=transition, site_hash=site
            )
            sites.append(site)
        assert len(set(sites)) == len(actors)
        if name == "pair":
            assert job["applications"][0]["obligation_hash"] == job["applications"][1]["obligation_hash"]
        results.append([impl, row["bodyHash"], sites])
    return results


def witness(work, built, store, changed):
    assert built["verification_status"] == "unchecked"
    imports = "".join(
        f"use restored::{built['exports']['stdlib.'+name]} as {name};\n" for name in ["once", "pair"]
    )
    source = imports + r"""
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicUsize,Ordering::SeqCst};
use std::cell::Cell;
static OWNER:[AtomicUsize;3]=[AtomicUsize::new(0),AtomicUsize::new(0),AtomicUsize::new(0)];
static DROPS:[AtomicUsize;3]=[AtomicUsize::new(0),AtomicUsize::new(0),AtomicUsize::new(0)];
struct Watch;
#[global_allocator] static ALLOCATOR: Watch=Watch;
unsafe impl GlobalAlloc for Watch {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {System.alloc(l)}
    unsafe fn dealloc(&self,p:*mut u8,l:Layout) {
        for i in 0..3 { if OWNER[i].load(SeqCst)==p as usize { DROPS[i].fetch_add(1,SeqCst); } }
        System.dealloc(p,l);
    }
}
fn main() {
    for mask in 0..4 {
        let items:[Option<Vec<u8>>;3]=std::array::from_fn(|i|{
            if i<2 && mask&(1<<i)==0 {return None}
            let owned=vec![91u8;13001];
            OWNER[i].store(owned.as_ptr() as usize,SeqCst);
            Some(owned)
        });
        let mut stream=items.into_iter();
        let count=Cell::new(0);
        let mut cursor=std::iter::from_fn(||{count.set(count.get()+1);stream.next().unwrap()});
        let outcome=pair(&mut cursor);
        assert_eq!(count.get(),2);
        let selected=if LATER {[1usize,0]}else{[0,1]}.into_iter().find(|i|mask&(1<<i)!=0);
        assert_eq!(outcome.as_ref().map(|v|v.as_ptr() as usize),selected.map(|i|OWNER[i].load(SeqCst)));
        for i in 0..2 {
            assert_eq!(DROPS[i].load(SeqCst),(mask&(1<<i)!=0 && Some(i)!=selected) as usize);
        }
        let last=once(&mut cursor).unwrap();
        assert_eq!(count.get(),3);
        assert_eq!(last.as_ptr() as usize,OWNER[2].load(SeqCst));
        assert_eq!(DROPS[2].load(SeqCst),0);
        drop((last,outcome,cursor));
        for i in 0..3 {
            assert_eq!(DROPS[i].swap(0,SeqCst),(OWNER[i].swap(0,SeqCst)!=0) as usize);
        }
    }
    let mut events=[None,Some(vec![1])].into_iter();
    let mut cursor=std::iter::from_fn(||events.next().unwrap());
    assert_eq!(once(&mut cursor),None);
    assert_eq!(once(&mut cursor),Some(vec![1]));
}
""".replace("LATER", str(changed).lower())
    exe = io.compile_witness(
        work, built, "O3" if store == "sqlite" else "O0", "events" + str(int(changed)), source
    )
    subprocess.run([exe], check=True, timeout=30)


def run(server, work, store):
    with session(server, work / "author", store) as c:
        ws, pins = providers(c)
        controls(c, ws, pins)
        stage = apply(c, ws, "use", [io.PLAIN, *caller(pins, "earlier"), *caller(pins)])
        ids = stage["identities"]
        report = verify(c, stage)["report"]["report"]["sequence_checks"]
        pub = publish(c, stage)
        archive = clean_git_package(work / "first", pub)
    with session(server, work / "reload", store) as c:
        assert c.call("import_package", {"path": str(archive)})["version_hash"] == pub["version_hash"]
        built = io.build(c, pub, store == "sqlite")
        before = check(c, built, ids, pins, report, False)
        reopened = c.call("open_workspace", {"package_name": "stdlib"})
        restored = verify(c, reopened)["report"]["report"]["sequence_checks"]
        assert before == check(c, built, ids, pins, restored, False)
        witness(work, built, store, False)
        replacement = caller(pins, "later")
        replacement[2]["expected_implementation"] = ids["pair"]
        new = apply(c, reopened, "change", [io.PLAIN, *replacement])
        ids["previous"] = ids["pair"]
        ids.update(new["identities"])
        report = verify(c, new)["report"]["report"]["sequence_checks"]
        revised = publish(c, new)
        assert revised["version_hash"] != pub["version_hash"]
        updated = clean_git_package(work / "updated", revised)
    with session(server, work / "again", store) as c:
        assert c.call("import_package", {"path": str(updated)})["version_hash"] == revised["version_hash"]
        err = c.call(
            "build_package",
            dict(
                package_name="stdlib",
                target="linux-x86_64",
                optimize=store == "sqlite",
                expected_version_hash=revised["version_hash"],
                expected_imports=revised["imports"],
                expected_build_inputs=built["build_inputs"],
            ),
            succeeds=False,
        )
        assert err["code"] == "MissingDependency", err
        built = io.build(c, revised, store == "sqlite")
        after = check(c, built, ids, pins, report, True)
        assert (
            before[1] == after[1]
            and before[0][:2] != after[0][:2]
            and set(before[0][2]).isdisjoint(after[0][2])
        )
        witness(work, built, store, True)
    stale_receipts(server, work, store, {"stdlib": archive}, {"stdlib": updated}, "stdlib", include_runs=True)
    result = [pub["version_hash"], revised["version_hash"], before, after]
    print(store, result[:2], hashed("adr046-owned-events", result))
    return result


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        results = [run(Path(sys.argv[1]).resolve(), Path(d) / store, store) for store in ["file", "sqlite"]]
        assert results[0] == results[1]
        assert (
            hashed("adr046-owned-events", results[0])
            == "70a3382a02e0fc6a4bf0011a5f89177adde09c59898d6dbd3ca7f7a9f2dd5f97"
        )
