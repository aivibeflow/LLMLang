"""ADR-046 scoped shared inputs, owned transfers and iterator lifetime."""

from pathlib import Path
import os
import shutil
import subprocess
import sys
from check_sum_calls import hashed
from check_sum_chains import stale_receipts
from tempfile import TemporaryDirectory
from check_sum_contracts import (
    VERSION,
    apply,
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

OPT = "<T>(anchor: Shared<T>, item: Option<T>) -> Option<T>"
PAIR = "<T>(anchor: Shared<T>, item: Result<T,T>) -> Result<T,T>"
CASES = [
    ("keep", OPT, "{ let payload = item?; Some(payload) }"),
    ("flip", PAIR, "{ match item { Ok(anchor) => Err(anchor), Err(reason) => Ok(reason) } }"),
]


def witness(work, built, store, changed):
    assert built["verification_status"] == "unchecked"
    names = [name.split(".")[1] for name in built["exports"] if name != "relay.forward"]
    source = "".join(f"use restored::{built['exports']['relay.'+name]} as {name};\n" for name in names)
    source += r"""
fn main() {
    let mut anchor = vec![7u8; 1000];
    let ptr=anchor.as_ptr();
    let owned=vec![13u8; 91];
    let original=owned.as_ptr();
    let returned=keep0(&anchor,Some(owned)).unwrap();
    assert_eq!(returned.as_ptr(),original);
    anchor[0]=99;
    assert_eq!(keep0(&anchor,None),None);
    anchor[1]=40;
    assert_eq!(keep1(&Some(anchor.clone()),Some(None)),Some(None));
    assert_eq!(keep2(&-3,Some(42)),Some(42));
    let expected = CHANGE;
    assert_eq!(flip0(&anchor,Ok(vec![12])).is_ok(),expected);
    anchor[2]=20;
    assert_eq!(flip0(&anchor,Err(vec![13])).is_err(),expected);
    anchor[3]=8;
    assert_eq!(flip1(&None,Err(None)).is_err(),expected);
    assert_eq!(flip2(&3,Ok(100)).is_ok(),expected);
    assert_eq!(anchor.as_ptr(),ptr);
    assert_eq!(&anchor[..5],&[99,40,20,8,7]);
}
""".replace("CHANGE", str(changed).lower())
    exe = io.compile_witness(
        work, built, "O3" if store == "sqlite" else "O0", "borrow" + str(int(changed)), source
    )
    subprocess.run([exe], check=True, timeout=30)


def refusals(c):
    ws = create(c, "bad")
    for i, (sig, body) in enumerate(
        [
            (OPT, "{ Some(anchor) }"),
            (OPT, "{ let saved = anchor; item }"),
            (PAIR, "{ match item { Ok(anchor) => Ok(anchor), Err(reason) => Err(anchor) } }"),
            (OPT, "{ let moved = item; item }"),
            (OPT, "{ Some(*anchor) }"),
            (OPT.replace("-> Option<T>", "-> Shared<T>"), "{ anchor }"),
            (OPT.replace("item:", "anchor:"), "{ anchor }"),
            (OPT, "{ let alias = &mut anchor; item }"),
        ]
    ):
        err = apply(
            c,
            ws,
            "bad" + str(i),
            [VERSION, io.PLAIN, *public_function("bad", "attempt", sig, body)],
            succeeds=False,
        )
        assert err["code"] in ["InvalidArguments", "ValidationFailed"], err


def iterator_chain(server, work, store, base, selected, states, expected):
    from check_linux_iterators import provider

    with session(server, work / "iterator", store) as c:
        assert c.call("import_package", {"path": str(base)})["version_hash"] == selected["version_hash"]
        ws = create(c, "stdlib")
        ids = []
        for name in ["iter", "next"]:
            sig, source, rule = provider(name)
            contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=rule)])
            ops = public_function("stdlib", name, sig, source)
            if name == "iter":
                for n, wrong in enumerate(
                    [
                        sig.replace("Sequence<T>", "MutSequence<T>"),
                        sig.replace("value:", "other: Sequence<T>, value:"),
                        sig.replace("Shared<T>", "Shared<U8>"),
                    ]
                ):
                    bad = public_function("stdlib", name, wrong, source)
                    err = apply(c, ws, "lifetime" + str(n), [VERSION, contract, *bad], succeeds=False)
                    assert err["code"] in ["InvalidArguments", "ValidationFailed"], err
            ws = apply(c, ws, name, ([VERSION] if not ids else []) + [contract, *ops])
            ids.append(ws["identities"][name])
        # Both standalone rlibs have the same crate identity. Re-select
        # the identical caller in this temporary combined MCP build.
        ws = apply(c, ws, "pin", [io.PLAIN, pin(selected), public_function("base", *CASES[0])[1]])
        caller = io.linux_function(
            "stdlib", "keep0", OPT[3:].replace("T", "ByteVec"), "{ base::keep::<ByteVec>(anchor, item) }"
        )
        ws = apply(c, ws, "borrow", [io.PLAIN, *caller])
        assert ws["identities"]["keep0"] == expected["caller"]
        checked = verify(c, ws)
        checks = checked["report"]["report"]["sequence_checks"]
        for impl in ids:
            assert sorted((r["kind"], r["status"]) for r in checks if r["implementation_hash"] == impl) == [
                ("body_conformance", "VERIFIED"),
                ("public_refinement", "VERIFIED"),
            ]
        pub = publish(c, ws)
        archive = clean_git_package(work / "std", pub)
    with session(server, work / "iter_reopen", store) as c:
        assert c.call("import_package", {"path": str(base)})["version_hash"] == selected["version_hash"]
        assert c.call("import_package", {"path": str(archive)})["version_hash"] == pub["version_hash"]
        built = io.build(c, pub, store == "sqlite")
        assert built["verification_status"] == "unchecked"
        (edge,) = check_edges(
            c,
            {"stdlib": ws["identities"], "base": states["base"]},
            {"stdlib": pub, "base": selected},
            checked["dependency_upgrade"]["checks"],
            built["build_inputs"],
            [("stdlib", "keep0", "base", "keep", ["ByteVec"], [0, 1])],
            empty=True,
        )
        assert edge["obligation"] == expected["obligation"] and edge["context"] == expected["context"]
        imports = "".join(
            f"use restored::{built['exports']['stdlib.'+name]} as {name};\n" for name in ["iter", "next"]
        )
        lib = work / "libcursor.rlib"
        shutil.copyfile(built["artifact"], lib)
        compiler = [
            os.environ.get("RUSTC", "rustc"),
            "--edition=2021",
            "--target",
            "x86_64-unknown-linux-gnu",
            "--extern",
            f"restored={lib}",
            "--out-dir",
            str(work),
        ]
        keep = built["exports"]["stdlib.keep0"]
        rs = work / "cursor.rs"
        rs.write_text(imports + f"use restored::{keep} as keep;\n" + r"""
fn main(){
    let mut owners=[vec![1u8],vec![2u8]];
    let mut it=iter::<Vec<u8>>(&owners);
    let first=next::<&Vec<u8>>(&mut it).unwrap();
    let moved=vec![7u8;4096];
    let addr=moved.as_ptr();
    let returned=keep(first,Some(moved)).unwrap();
    assert_eq!(returned.as_ptr(),addr);
    let second=next::<&Vec<u8>>(&mut it).unwrap();
    assert!(keep(second,None).is_none());
    assert!(next::<&Vec<u8>>(&mut it).is_none());
    drop(it);
    assert!(std::ptr::eq(first,&owners[0]));
    assert!(std::ptr::eq(second,&owners[1]));
    owners[0].push(3);
}
""")
        level = "O3" if store == "sqlite" else "O0"
        subprocess.run(
            [*compiler, "-C", f"opt-level={level[1:]}", str(rs)],
            check=True,
            timeout=60,
        )
        subprocess.run([work / "cursor"], check=True, timeout=30)
        for i, (code, reason) in enumerate(
            [
                (
                    "let view; {let data=[vec![1u8]]; let mut it=iter::<Vec<u8>>(&data);view=next::<&Vec<u8>>(&mut it).unwrap();} dbg!(view);",
                    "E0597",
                ),
                (
                    "let mut data=[vec![1u8]]; let mut it=iter::<Vec<u8>>(&data);let view=next::<&Vec<u8>>(&mut it).unwrap();drop(it); data[0].push(2);dbg!(view);",
                    "E0502",
                ),
            ]
        ):
            rs = work / f"denied{i}.rs"
            rs.write_text(imports + "fn main(){" + code + "}")
            attempt = subprocess.run([*compiler, "--emit=metadata", str(rs)], capture_output=True, timeout=60)
            assert attempt.returncode != 0 and reason.encode() in attempt.stderr, attempt.stderr
        return [pub["version_hash"], *ids]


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
        closed = OPT[3:].replace("T", "ByteVec")
        for i, (sig, body) in enumerate(
            [
                (closed, "{ base::keep::<ByteVec>(anchor, anchor) }"),
                (closed, "{ base::keep::<ByteVec>(item, item) }"),
                (closed, "{ base::keep::<ByteVec>(item, anchor) }"),
                (closed, "{ base::keep::<I32>(anchor, item) }"),
                (closed, "{ base::keep(anchor, item) }"),
                (closed, "{ base::keep::<ByteVec>(&mut anchor, item) }"),
                (closed.replace("Shared<ByteVec>", "ByteVec"), "{ base::keep::<ByteVec>(anchor, item) }"),
                (closed.replace("Shared<ByteVec>", "Shared<I32>"), "{ base::keep::<ByteVec>(anchor, item) }"),
            ]
        ):
            err = apply(
                c,
                start,
                "wrong" + str(i),
                [io.PLAIN, *io.linux_function("relay", "wrong", sig, body)],
                succeeds=False,
            )
            assert err["code"] in ["InvalidArguments", "ValidationFailed"], err
        forward = io.linux_function("relay", "forward", PAIR, "{ base::flip::<T>(anchor, item) }")
        mid = apply(c, start, "forward", [io.PLAIN, *forward])
        calls = []
        paths = [("relay", "forward", "base", "flip", ["T"], [0, 1])]
        for name, sig, _ in CASES:
            owner, target = ("relay", "forward") if name == "flip" else ("base", name)
            for n, arg in enumerate(["ByteVec", "Option<ByteVec>", "I32"]):
                label = name + str(n)
                args = "anchor, item"
                calls.extend(
                    io.linux_function(
                        "relay",
                        label,
                        sig[3:].replace("T", arg),
                        "{ " + owner + "::" + target + "::<" + arg + ">(" + args + ") }",
                    )
                )
                paths.append(("relay", label, owner, target, [arg], [0, 1]))
        stage = apply(c, mid, "instantiate", [io.PLAIN, *calls])
        result = verify(c, stage)
        root = publish(c, stage)
        print("relay", root["version_hash"], flush=True)
        states = {
            "base": ws["identities"],
            "relay": {**start["identities"], **mid["identities"], **stage["identities"]},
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
        assert len({e["obligation"] for e in edges}) == 7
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
        iterators=iterator_chain(server, work, store, current["base"], replacement, states, revised[1]),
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
        digest = hashed("adr046-borrow-input", results[0])
        print(results[0]["iterators"])
        assert digest == "c7bf3db5340990f9668fc46fd598996785ea167d43c1b85b261d5a6a381a0051"
        print(results[0]["versions"])
        print("Matched File and SQLite borrow receipts", digest)
