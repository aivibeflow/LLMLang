"""Publish and recover checked iterator and Option providers via ordinary Linux MCP."""

import argparse
from pathlib import Path
import subprocess
import regenerate_linux_io as io
from bootstrap_stock_launcher_process_e2e import session
from unified_cycle_e2e import verify
from unified_first_block_e2e import archived, stock_body, current_spelling

NAMES = ("iter", "iter_mut", "next", "position", "filter", "split", "zip", "and_then")


def provider(name):
    (api,) = (a for a in archived("interfaces") if a["name"] == "stdlib." + name)
    (bind,) = (b for b in archived("bindings") if b["interfaceHash"] == api["interfaceHash"])
    sig, source, contract = stock_body(bind["implHash"])
    assert api["publicContractHash"] == contract
    rules = [
        dict(kind=r["kind"], predicate=r["predicate"]["expression"])
        for r in archived("contract_rules")
        if r["contractHash"] == contract
    ]
    if name == "and_then":
        assert not rules
        rules = [dict(kind="ensures", predicate="chains_option_once(value, other)")]
    assert len(rules) == 1
    return current_spelling(sig), current_spelling(source), rules[0]["predicate"]


def author(client, combined=False):
    ws = client.call("open_workspace", dict(package_name="stdlib")) if combined else io.create(client, "stdlib")
    ids = {}
    for name in NAMES:
        sig, source, rule = provider(name)
        fn, api, bind = io.public_function("stdlib", name, sig, source)
        provided = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=rule)])
        if not combined:
            empty = io.apply(client, ws, "empty" + name, [io.PLAIN, fn, api, bind], succeeds=False)
            assert empty["code"] in ("InvalidArguments", "ValidationFailed"), empty
            mutations = {
                "iter": ("index + 1", "index + 2"),
                "iter_mut": ("Some(tail)", "None"),
                "next": ("return Some(item)", "return None"),
                "position": ("Some(index)", "Some(length)"),
                "filter": ("if predicate", "if !predicate"),
                "split": ("end + 1", "end + 2"),
                "zip": ("Some((a, b))", "Some((b, a))"),
                "and_then": ("other(item)", "None"),
            }
            old, new = mutations[name]
            assert old in source
            error = io.apply(
                client,
                ws,
                "bad" + name,
                [provided, dict(fn, canonical_body=source.replace(old, new)), api, bind],
                succeeds=False,
            )
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
        ws = io.apply(client, ws, name, [provided, fn, api, bind])
        print(name, ws["identities"])
        ids[name] = ws["identities"][name]
    report = verify(client, ws)["report"]["report"]
    print(report["status"])
    checks = report["sequence_checks"]
    assert len([c for c in checks if c["implementation_hash"] in ids.values()]) == 2 * len(ids)
    for pin in ids.values():
        assert sorted((c["kind"], c["status"]) for c in checks if c["implementation_hash"] == pin) == [
            ("body_conformance", "VERIFIED"),
            ("public_refinement", "VERIFIED"),
        ]
    pub = io.publish(client, ws)
    print(pub["version_hash"])
    return pub


def observe(work, built):
    assert set(built["exports"]) == {"stdlib." + n for n in NAMES}
    witness(work, built)


def witness(work, built):
    imports = "\n".join(f"use restored::{built['exports']['stdlib.'+n]} as {n};" for n in NAMES)
    executable = io.compile_witness(
        work,
        built,
        "O0",
        "iterator",
        imports + """
fn main() {
 let mut values=[1,2,3];
 {
  let mut it=iter_mut(&mut values);
  let a=next(&mut it).unwrap();
  let b=next(&mut it).unwrap();
  *a+=3;
  *b+=2;
 }
 assert_eq!(iter(&values).copied().collect::<Vec<_>>(), [4,4,3]);
 let mut tested=0;
 assert_eq!(position(&values,|x|{tested+=1; *x==4}),Some(0));
 assert_eq!(tested,1);
 assert_eq!(position(&values,|_|false),None);
 let mut calls=0;
 assert_eq!(and_then(None::<i32>,|n|{calls+=1;Some(n)}),None);
 assert_eq!(and_then(Some(3),|n|{calls+=1;Some(n+1)}),Some(4));
 assert_eq!(calls,1);
 let mut events=[Some(2),None,Some(3)].into_iter();
 let mut it=filter(std::iter::from_fn(||events.next().flatten()),|x|*x>2);
 assert_eq!(next(&mut it),None);
 assert_eq!(next(&mut it),Some(3));
 let mut left=1..4;
 assert_eq!(next(&mut zip(&mut left,[0i32;0])),None);
 assert_eq!(left.next(),Some(2));
 for data in [&b""[..],b",a,,b,",b"abc"] {
  assert_eq!(split(data,|x|*x==b',').collect::<Vec<_>>(),data.split(|x|*x==b',').collect::<Vec<_>>());
 }
}
""",
    )
    subprocess.run([executable], check=True, timeout=10)
    print("cold iterator controls passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "work"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server, work = args.server.resolve(), args.work.resolve()
    with session(server, work / "author") as c:
        pub = author(c)
    with session(server, work / "cold") as c:
        assert pub["version_hash"] == "b0c1733a161488f4cacbf7ca9590a4492d32dac8b9f940ff3aa9a918b8eca6be"
        path = io.clean_git_package(work, pub)
        restored = c.call("import_package", dict(path=str(path)))
        assert restored["version_hash"] == pub["version_hash"]
        built = io.build(c, pub, False)
        observe(work, built)


if __name__ == "__main__":
    main()
