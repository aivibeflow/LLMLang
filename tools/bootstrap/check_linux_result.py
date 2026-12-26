"""Publish portable result, push and bounded append without replacing Linux implementations."""

import argparse
from pathlib import Path
import subprocess

import regenerate_linux_catalog as catalog
import regenerate_linux_io as io
from unified_cycle_e2e import verify
from unified_first_block_e2e import archived, current_spelling, package_tables, stock_body

VERSION = "f3714d34494b63bd0785eb13a39258d708346bf041bbc5ab9d8f99645aa6c2fd"
IMPLEMENTATION = "6e9922db409a09f8bfaccd7f7f1932b0553e9e388f60bf96f31aa54695984353"
INTERFACE = "88f9cb5496f8745cd6c96876fdb7b77af21d3fdfc1b063858cb80ee1e329cbbf"


def author(client):
    signature, body, contract = stock_body("0f467c51")
    (interface,) = (i for i in archived("interfaces") if i["name"] == "stdlib.ok")
    assert contract == interface["publicContractHash"]
    assert not any(r["contractHash"] == contract for r in archived("contract_rules"))
    workspace = client.call("open_workspace", {"package_name": "stdlib"})
    function, api, binding = io.public_function("stdlib", "ok", signature, body)
    for key, changed in (
        ("discard-success", body.replace("Some(item)", "None")),
        ("reversed-pattern", body.replace("Ok(item)", "Err(item)")),
    ):
        assert changed != body
        refusal = io.apply(
            client, workspace, key, [io.PLAIN, dict(function, canonical_body=changed)], succeeds=False
        )
        assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
    staged = io.apply(client, workspace, "portable-ok", [io.PLAIN, function, api, binding])
    assert staged["identities"] == {"plain": contract, "ok": IMPLEMENTATION, "ok_api": INTERFACE}
    report = verify(client, staged)["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED"
    publication = io.publish(client, staged)
    assert publication["version_hash"] == VERSION
    return publication


PORTABLE = {
    "push_value": ("9ec49a7e", "99ff685409b7ffb77cb16beba36d9c71dc7478ecc9e02494af808c24e6179586"),
    "append_bytes": ("b2328050", "c7d2343012155cd5789a531748e5c513912a42068be185b0635d62ad9e63ca9a"),
}
COMBINED = "c9abb7f3fb74babb399e5ccdeae4be9d7e88b5e8ba5a8b92f99297cb43014f2f"


def portable_operations(client, *, combined):
    workspace = (
        client.call("open_workspace", {"package_name": "stdlib"}) if combined else io.create(client, "stdlib")
    )
    tables = package_tables(client, "stdlib") if combined else None
    for role, (prefix, implementation) in PORTABLE.items():
        signature, body, contract = stock_body(prefix)
        rules = [
            {"kind": row["kind"], "predicate": row["predicate"]["expression"]}
            for row in archived("contract_rules")
            if row["contractHash"] == contract
        ]
        assert rules
        rule = dict(io.PLAIN, rules=rules)
        function, api, binding = io.public_function(
            "stdlib", role, current_spelling(signature), current_spelling(body)
        )
        operations = [rule, function]
        if combined:
            (interface,) = (r for r in tables["interfaces"].values() if r["name"] == api["name"])
            assert interface["publicContractHash"] == contract
            binding["interface"] = interface["interfaceHash"]
        else:
            operations.append(api)
        workspace = io.apply(client, workspace, role, [*operations, binding])
        assert workspace["identities"][role] == implementation
        assert workspace["identities"]["plain"] == contract
    report = verify(client, workspace)["report"]["report"]
    if not combined:
        assert sorted(
            (r["implementation_hash"], r["kind"], r["status"]) for r in report["sequence_checks"]
        ) == sorted(
            (pin, kind, "VERIFIED")
            for _, pin in PORTABLE.values()
            for kind in ("body_conformance", "public_refinement")
        )
    assert report["status"] == ("PARTIALLY_VERIFIED" if combined else "VERIFIED")
    publication = io.publish(client, workspace)
    assert publication["version_hash"] == (
        COMBINED if combined else "81c7733ac30cc66e020314caf22ad7268d17189058118de761bf7b46f1b8fddc"
    )
    return publication


def observe(work, artifact, level):
    symbol = artifact["exports"]["stdlib.ok"]
    assert symbol == "llmlang_source_" + IMPLEMENTATION
    assert artifact["exports"]["stdlib.result_ok"] != symbol
    executable = io.compile_witness(
        work,
        artifact,
        level,
        "result",
        f"use restored::{symbol} as ok;" + """
use std::cell::Cell;
struct Count<'a>(&'a Cell<u8>);
impl Drop for Count<'_> { fn drop(&mut self) { self.0.set(self.0.get()+1); } }
fn main() {
    let drops = Cell::new(0);
    let payload = ok(Ok::<_,u8>(Count(&drops))).unwrap();
    assert_eq!(drops.get(),0);
    drop(payload);
    assert_eq!(drops.get(),1);
    assert!(ok(Err::<u8,_>(Count(&drops))).is_none());
    assert_eq!(drops.get(),2);
    let owned = vec![0u8, 127, 255];
    let address = owned.as_ptr();
    let moved = ok(Ok::<_, String>(owned)).unwrap();
    assert_eq!(moved.as_ptr(), address);
    assert_eq!(moved, [0,127,255]);
}
""",
    )
    subprocess.run([executable], check=True, timeout=10)


def run(server, base, work):
    work.mkdir()
    with io.session(server, work / "isolated", shutdown_timeout=60) as client:
        isolated = portable_operations(client, combined=False)
        artifact = io.build(client, isolated, False)
        assert artifact["exports"] == {
            "stdlib." + name: "llmlang_source_" + pin for name, (_, pin) in PORTABLE.items()
        }
        push = artifact["exports"]["stdlib.push_value"]
        executable = io.compile_witness(
            work,
            artifact,
            "O0",
            "portable",
            f"use restored::{push} as push;" + """
fn main() {
    let mut data = Vec::new();
    for byte in 0..=255u8 { push(&mut data,byte); }
    assert!(data.iter().copied().eq(0..=255));
    let first=Box::new(1u64);
    let second=Box::new(u64::MAX);
    let pointers=(&*first as *const u64, &*second as *const u64);
    let mut owners=vec![first];
    push(&mut owners,second);
    assert_eq!(owners.len(),2);
    assert_eq!((&*owners[0] as *const u64,&*owners[1] as *const u64),pointers);
}
""",
        )
        subprocess.run([executable], check=True, timeout=10)
    graph = {}
    with io.session(server, work / "author", shutdown_timeout=60) as client:
        for name in ("builtin", "syscalls", "stdlib"):
            path = base / "packages" / name / "@unified"
            package = client.call("import_package", {"path": str(path)})
            version, _, providers = catalog.SELECTION[name]
            assert package["version_hash"] == (catalog.recipe.NUMERIC_STDLIB if name == "stdlib" else version)
            assert package["imports"] == {p + ":native_package": catalog.SELECTION[p][0] for p in providers}
            graph[name] = dict(package, package_name=name, package_path=path)
        publication = author(client)
        assert publication["imports"] == graph["stdlib"]["imports"]
        publication = portable_operations(client, combined=True)
        assert publication["imports"] == graph["stdlib"]["imports"]
        graph["stdlib"] = publication
        catalog.recipe.export_catalog(work, graph.values())
    with io.session(server, work / "cold", shutdown_timeout=60) as client:
        for name, package in graph.items():
            path = work / "catalog" / "packages" / name / "@unified"
            actual = client.call("import_package", {"path": str(path)})
            assert all(actual[key] == package[key] for key in ("version_hash", "imports"))
        rows, _ = catalog.roster.read_active_package(
            client,
            "stdlib",
            dict(publication, package_path=work / "catalog" / "packages" / "stdlib" / "@unified"),
            witness=lambda artifact, level: observe(work, artifact, f"O{level}"),
            levels=("O0",),
        )
        assert len(rows["rows"]) == 30
        tables = package_tables(client, "stdlib")
        for role, pin, linux in (
            ("ok", IMPLEMENTATION, "1947213cf368f2656ee0d83f25f0f9561395c974f29fdde9be3d48e35bcdfca6"),
            (
                "append_bytes",
                PORTABLE["append_bytes"][1],
                "c9272f7797e3d75f84560efffdd7dec6bfcd8e4295d5076bd1cf6a5bb0cfb18a",
            ),
            (
                "push_value",
                PORTABLE["push_value"][1],
                "eb4f54d3cf9b690ded8d7dd3fb711368d07a0ef2411b1ab89174a8e15497d159",
            ),
        ):
            portable = tables["functions"][pin]
            original = tables["functions"][linux]
            assert portable["arch"] == portable["os"] == ""
            assert portable["canonicalTextVersion"] == 1
            assert all(
                portable[k] == original[k] for k in ("bodyHash", "functionSignatureHash", "providedContractHash")
            )
            assert rows["rows"][linux]["selected_as_binding"] == ["O0"]
            assert rows["rows"][pin]["selected_as_binding"] == (["O0"] if role == "ok" else [])
        print("Cold File/O0 portable stdlib", COMBINED)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("server", "catalog", "work"):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    run(args.server.resolve(), args.catalog.resolve(), args.work.resolve())
