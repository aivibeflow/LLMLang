"""ADR-046 by-value movement and explicit non-Copy instantiation."""

from pathlib import Path
import subprocess
import sys
from check_sum_calls import hashed
from check_sum_chains import stale_receipts
from tempfile import TemporaryDirectory
from check_sum_contracts import (
    VERSION,
    apply,
    scope,
    create,
    io,
    publish,
    session,
    verify,
    clean_git_package,
    public_function,
    pin,
    check_edges,
)

PAIR = "<T>(item: Result<T,T>) -> Result<T,T>"
CHOICE = "<T>(item: Option<T>, spare: T) -> T"
CASES = [
    (
        "flip",
        PAIR,
        "{ let incoming = item; match incoming { Ok(primary) => { let moved = primary; Err(moved) }, Err(secondary) => { let saved = secondary; Ok(saved) } } }",
    ),
    (
        "pass",
        PAIR,
        "{ let incoming = item; let payload = incoming?; let forwarded = payload; Ok(forwarded) }",
    ),
    (
        "take",
        CHOICE,
        "{ let reserve = spare; match item { Some(value) => { let moved = value; moved }, None => reserve } }",
    ),
    ("pick", "<T>(item: Result<T,T>) -> T", "{ match item { Ok(value) => value, Err(reason) => reason } }"),
]


def specialize(sig, arg):
    return sig[3:].replace("T", arg)


def witness(work, built, store, changed):
    assert built["verification_status"] == "unchecked"
    names = [name.split(".")[1] for name in built["exports"] if name != "relay.forward"]
    # The abstract declarations have no external C ABI.
    source = "".join(f"use restored::{built['exports']['relay.'+name]} as {name};\n" for name in names)
    source += r"""
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicUsize,Ordering::SeqCst};
static OWNERS:[AtomicUsize;2]=[AtomicUsize::new(0),AtomicUsize::new(0)];
static DROPS:[AtomicUsize;2]=[AtomicUsize::new(0),AtomicUsize::new(0)];
struct Monitor;
#[global_allocator] static WATCH:Monitor=Monitor;
unsafe impl GlobalAlloc for Monitor {
    unsafe fn alloc(&self,l:Layout)->*mut u8 {System.alloc(l)}
    unsafe fn dealloc(&self,ptr:*mut u8,l:Layout) {
        for i in 0..2 { if OWNERS[i].load(SeqCst)==ptr as usize { DROPS[i].fetch_add(1,SeqCst); } }
        System.dealloc(ptr,l);
    }
}
fn input(i:usize)->Vec<u8> {
    let v=vec![(i+2) as u8;12347+i];
    OWNERS[i].store(v.as_ptr() as usize,SeqCst);
    v
}
fn returned(v:Vec<u8>,other:bool) {
    assert_eq!(OWNERS[0].load(SeqCst),v.as_ptr() as usize);
    assert_eq!(v.len(),12347);
    assert!(v.iter().all(|b| *b==2));
    assert_eq!(DROPS[0].load(SeqCst),0);
    assert_eq!(DROPS[1].load(SeqCst),other as usize);
    drop(v);
    assert_eq!(DROPS[0].load(SeqCst),1);
    assert_eq!(DROPS[1].load(SeqCst),other as usize);
    for i in 0..2 {OWNERS[i].store(0,SeqCst);DROPS[i].store(0,SeqCst);}
}
fn main(){
    returned(transfer0(Some(input(0))).unwrap(),false);
    returned(transfer1(Err(input(0))).unwrap_err(),false);
    returned(take0(Some(input(0)),input(1)),true);
    returned(take0(None,input(0)),false);
    returned(take1(Some(Some(input(0))),Some(input(1))).unwrap(),true);
    returned(take1(None,Some(input(0))).unwrap(),false);
    assert_eq!(take2(Some(7),-5),7);
    assert_eq!(take2(None,-5),-5);
"""
    for tag, unwrap, opposite in [("Ok", "unwrap", "unwrap_err"), ("Err", "unwrap_err", "unwrap")]:
        for family in ["flip", "pass", "pick"]:
            suffix = (
                ""
                if family == "pick"
                else "." + (opposite if family == "flip" and not changed else unwrap) + "()"
            )
            source += f"returned({family}0({tag}(input(0))){suffix},false);"
            source += f"returned({family}1({tag}(Some(input(0)))){suffix}.unwrap(),false);"
            source += f"assert_eq!({family}2({tag}(-91)){suffix},-91);"
    source += "}"
    exe = io.compile_witness(
        work, built, "O3" if store == "sqlite" else "O0", "transfer" + str(int(changed)), source
    )
    subprocess.run([exe], check=True, timeout=30)


def refusals(c):
    ws = create(c, "bad")
    for i, (sig, body) in enumerate(
        [
            (PAIR, "{ let moved = item; item }"),
            (PAIR, "{ let moved = item; let again = item; moved }"),
            (PAIR, "{ let value = item?; item }"),
            (PAIR, "{ match item { Ok(value) => { let moved = value; Ok(value) }, Err(e) => Err(e) } }"),
            (PAIR, "{ match item { Ok(value) => Ok(value.clone()), Err(e) => Err(e) } }"),
            (PAIR, "{ match item { Ok(value) => Ok(&value), Err(e) => Err(e) } }"),
            (PAIR, "{ match item { Ok(value) => Ok(value), Err(e) => Err(value) } }"),
            (CHOICE, "{ match item { Some(spare) => { let saved = spare; spare }, None => spare } }"),
            (CHOICE, "{ match item { Some(value) => value.field, None => spare } }"),
            ("<T>(item: Option<T>) -> Shared<T>", "{ match item { Some(value) => &value, None => &item } }"),
            ("<T>(item: Shared<T>) -> Shared<T>", "{ item }"),
            (PAIR, "{ bad::move_it::<T>(item) }"),
        ]
    ):
        make = io.linux_function if "::" in body else public_function
        ops = make("bad", "move_it", sig, body)
        err = apply(c, ws, "bad" + str(i), [VERSION, io.PLAIN, *ops], succeeds=False)
        if "Shared<T>" in sig:
            assert "Shared<T>" in err["message"]
        if "::" in body:
            assert "missing generic sum interface" in err["message"]
        assert err["code"] in ("InvalidArguments", "ValidationFailed"), err


def run(server, work, store):
    with session(server, work / "author", store) as c:
        refusals(c)
        rows = [public_function("base", *case) for case in CASES]
        ws = apply(c, create(c, "base"), "all", [VERSION, io.PLAIN, *sum(rows, [])])
        verify(c, ws)
        pub = publish(c, ws)
        print("base", pub["version_hash"], flush=True)
        empty = create(c, "relay")
        stale = apply(
            c, empty, "stale", [VERSION, io.PLAIN, dict(pin(pub), version="0" * 64)], succeeds=False
        )
        assert stale["code"] == "MissingDependency", stale
        start = apply(c, empty, "pin", [VERSION, io.PLAIN, pin(pub), *[row[1] for row in rows]])
        direct = io.linux_function("relay", "transfer", "<T>(item: T) -> T", "{ item }")
        local = apply(c, start, "move", [io.PLAIN, *direct])
        for i, (sig, body) in enumerate(
            [
                ("(item: Result<ByteVec,I32>) -> ByteVec", "{ base::pick::<ByteVec>(item) }"),
                ("(item: Result<ByteVec,ByteVec>) -> ByteVec", "{ base::pick(item) }"),
                ("(item: Result<ByteVec,ByteVec>) -> ByteVec", "{ base::pick::<I32>(item) }"),
                ("(item: Result<ByteVec,ByteVec>) -> ByteVec", "{ base::pick::<ByteVec>(&item) }"),
                (
                    "(item: Option<ByteVec>, spare: ByteVec) -> ByteVec",
                    "{ base::take::<ByteVec>(spare, item) }",
                ),
                (
                    "(item: Option<ByteVec>, spare: ByteVec) -> ByteVec",
                    "{ base::take::<ByteVec>(item, item) }",
                ),
                ("(item: Option<ByteVec>) -> Option<ByteVec>", "{ relay::transfer::<Option<I32>>(item) }"),
            ]
        ):
            err = apply(
                c,
                local,
                "wrong" + str(i),
                [io.PLAIN, *io.linux_function("relay", "wrong", sig, body)],
                succeeds=False,
            )
            assert err["code"] in ("InvalidArguments", "ValidationFailed"), err
            if "item, item" in body:
                assert "cannot move a slot twice" in err["message"], err
        forward = io.linux_function("relay", "forward", PAIR, "{ base::flip::<T>(item) }")
        mid = apply(c, local, "forward", [io.PLAIN, *forward])
        calls = []
        paths = [("relay", "forward", "base", "flip", ["T"], [0])]
        for name, sig, _ in CASES:
            owner, target = ("relay", "forward") if name == "flip" else ("base", name)
            for n, arg in enumerate(["ByteVec", "Option<ByteVec>", "I32"]):
                label = name + str(n)
                args = "item, spare" if name == "take" else "item"
                calls.extend(
                    io.linux_function(
                        "relay",
                        label,
                        specialize(sig, arg),
                        "{ " + owner + "::" + target + "::<" + arg + ">(" + args + ") }",
                    )
                )
                paths.append(("relay", label, owner, target, [arg], [0, 1] if name == "take" else [0]))
        for i, arg in enumerate(["Option<ByteVec>", "Result<ByteVec,ByteVec>"]):
            label = "transfer" + str(i)
            calls.extend(
                io.linux_function(
                    "relay", label, f"(item: {arg}) -> {arg}", "{ relay::transfer::<" + arg + ">(item) }"
                )
            )
            paths.append(("relay", label, "relay", "transfer", [arg], [0]))
        stage = apply(c, mid, "instantiate", [io.PLAIN, *calls])
        result = verify(c, stage)
        root = publish(c, stage)
        print("relay", root["version_hash"], flush=True)
        states = {
            "base": ws["identities"],
            "relay": {**local["identities"], **mid["identities"], **stage["identities"]},
        }
        checks = result["dependency_upgrade"]["checks"]
        pubs = {"base": pub, "relay": root}
        archives = {n: clean_git_package(work / n, v) for n, v in pubs.items()}
    with session(server, work / "restore", store) as c:
        for name, archive in archives.items():
            replay = c.call("import_package", {"path": str(archive)})
            assert replay["version_hash"] == pubs[name]["version_hash"]
        built = io.build(c, root, store == "sqlite")
        edges = check_edges(c, states, pubs, checks, built["build_inputs"], paths, empty=True)
        assert len({e["obligation"] for e in edges}) == 15
        witness(work, built, store, False)
        print("built", store, flush=True)
        old_inputs = built["build_inputs"]
        change = public_function("base", "flip", PAIR, "{ let moved = item; moved }")
        change[2]["expected_implementation"] = states["base"]["flip"]
        edited = apply(c, c.call("open_workspace", {"package_name": "base"}), "change", [io.PLAIN, *change])
        verify(c, edited)
        replacement = publish(c, edited)
        states["base"].update(edited["identities"])
        new = apply(
            c,
            c.call("open_workspace", {"package_name": "relay"}),
            "repin",
            [io.PLAIN, pin(replacement), forward[0], *calls[::3]],
        )
        checks = verify(c, new)["dependency_upgrade"]["checks"]
        updated = publish(c, new)
        assert (
            root["version_hash"] == updated["version_hash"]
            and pub["version_hash"] != replacement["version_hash"]
        )
        newpubs = {"base": replacement, "relay": updated}
        current = {n: clean_git_package(work / ("new" + n), v) for n, v in newpubs.items()}
    with session(server, work / "again", store) as c:
        for name, archive in current.items():
            replay = c.call("import_package", {"path": str(archive)})
            assert replay["version_hash"] == newpubs[name]["version_hash"]
        err = c.call(
            "build_package",
            dict(
                package_name="relay",
                target="linux-x86_64",
                expected_version_hash=updated["version_hash"],
                expected_imports=updated["imports"],
                expected_build_inputs=old_inputs,
                optimize=store == "sqlite",
            ),
            succeeds=False,
        )
        assert err["code"] == "MissingDependency", err
        built = io.build(c, updated, store == "sqlite")
        revised = check_edges(c, states, newpubs, checks, built["build_inputs"], paths, empty=True)
        for path, prior, after in zip(paths, edges, revised):
            assert prior["caller"] == after["caller"]
            if path[2] == "base":
                assert (
                    prior["obligation"] != after["obligation"]
                    and prior["dependency_context"] != after["dependency_context"]
                )
            else:
                assert prior == after
        witness(work, built, store, True)
    stale_receipts(server, work, store, archives, current, "relay")
    return dict(
        before=edges,
        after=revised,
        versions=[pub["version_hash"], replacement["version_hash"], updated["version_hash"]],
    )


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        results = [run(Path(sys.argv[1]).resolve(), Path(d) / store, store) for store in ("file", "sqlite")]
        assert results[0] == results[1]
        digest = hashed("adr046-ownership-test", results[0])
        assert digest == "a10655c19a8b94af4ed38135e485d49c280618014c74b7ef85868e32750c46de", results[0]
        print("Matched File and SQLite ownership receipts", digest)
