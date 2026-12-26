"""Audit shipped stdlib roles and replay the compatible iterator extension in fresh stores."""

import argparse
import json
import subprocess
from pathlib import Path

from check_linux_stdlib_closure import active, frames, io, operations, verify
from current_compiler_catalog_e2e import MAGIC, independent_decoder, wire_spans, frames as blocks
from bootstrap_current_unified_boundary_e2e import archived_function_rows
from unified_first_block_e2e import archived

BASE = io.ROOT / "draft/packages/profiles"
APP = "linux-examples"
CORE = "linux-core"
FRAME = "linux-framing"
SEARCH = "stdlib.position_iter"
PIN = "98ffd638e86aa16a997b72dc63bf399ef37583eea80b355a2ca8236f040070f4"


def inventory(path, target):
    """Decode both binding scopes independently of the server's native selection."""
    decode = independent_decoder()

    def rows(name, tags):
        for block in blocks((path / (name + ".dump")).read_bytes()):
            raw = decode(MAGIC + block)
            yield tuple(raw[a:b].decode() for a, b in wire_spans(raw, tags))

    functions = archived_function_rows(path)
    interfaces = {i: (n, c, s) for i, n, c, s in rows("interfaces", (2, 3, 4, 5))}
    versions = set()
    roles = {}
    for version, interface, pin, arch, system in rows("bindings", (2, 3, 4, 6, 7)):
        versions.add(version)
        name, contract, sig = interfaces[interface]
        signature, body, provided, a, o, _ = functions[pin]
        assert (sig, contract, arch, system) == (signature, provided, a, o)
        assert (arch, system) in [("", ""), target]
        role = roles.setdefault(name, dict(interface=interface, contract=contract, signature=sig))
        key = system or "portable"
        assert interface == role["interface"] and key not in role
        role[key] = dict(implementation=pin, body=body)
    (version,) = versions
    assert {k for k, v in interfaces.items() if v[0].startswith("stdlib.")} == {
        r["interface"] for r in roles.values()
    }
    assert set(functions) == {
        r[k]["implementation"] for r in roles.values() for k in ("portable", target[1]) if k in r
    }
    for role in roles.values():
        role["selected"] = role.get(target[1], role.get("portable"))["implementation"]
    return dict(version=version, count=len(functions), roles=roles)


def audit():
    originals = {i["interfaceHash"]: i for i in archived("interfaces")}
    labels = {}
    for b in archived("bindings"):
        if b["os"] not in ("", "linux"):
            continue
        api = originals[b["interfaceHash"]]
        assert api["name"] not in labels
        labels[api["name"]] = dict(binding=b, public=api["publicContractHash"])
    assert len(labels) == 42
    profiles = {}
    for profile, count in [(FRAME, 25), (APP, 43), (CORE, 44), ("darwin", 21)]:
        target = ("aarch64", "macos") if profile == "darwin" else ("x86_64", "linux")
        p = inventory(BASE / profile / "stdlib", target)
        assert p["count"] == count
        profiles[profile] = p
    core = profiles[CORE]["roles"]
    assert labels.keys() - core.keys() == {"stdlib.io.read_exact"}
    assert core.keys() - labels.keys() == {"stdlib.result_ok"}
    assert {k for k in labels.keys() & core.keys() if labels[k]["public"] != core[k]["contract"]} == {
        "stdlib.and_then"
    }
    assert core[SEARCH]["selected"] == PIN
    assert profiles["darwin"]["roles"][SEARCH] == core[SEARCH]
    app = profiles[APP]["roles"]
    assert core.keys() - app.keys() == {SEARCH} and not app.keys() - core.keys()
    assert {k for k in app if app[k] != core[k]} == {"stdlib.join"}
    return dict(labels=labels, profiles=profiles)


def stage(c):
    ws = c.call("open_workspace", dict(package_name="stdlib"))
    contract, fn, api, bind = operations("position_iter")
    for index, (before, after) in enumerate(
        [
            ("index: USize", "index: U64"),
            ("index + 1", "index + 0"),
            ("Some(index)", "Some(index + 1)"),
            ("if predicate(item)", "if predicate(item) && predicate(item)"),
        ]
    ):
        source = fn["canonical_body"]
        assert before in source
        failed = io.apply(
            c,
            ws,
            f"bad{index}",
            [contract, dict(fn, canonical_body=source.replace(before, after)), api, bind],
            succeeds=False,
        )
        assert failed["code"] in ("ValidationFailed", "InvalidArguments"), failed
    for index, kind in enumerate(["Option<U64>", "Option<Usize>", "Option<T>"]):
        signature = fn["signature"].replace("Option<USize>", kind)
        failed = io.apply(
            c,
            ws,
            f"type{index}",
            [contract, dict(fn, signature=signature), dict(api, signature=signature), bind],
            succeeds=False,
        )
        assert failed["code"] in ("ValidationFailed", "InvalidArguments"), failed
    wrong = dict(contract, rules=[dict(kind="ensures", predicate="first_iterator_event(value)")])
    error = io.apply(c, ws, "wrongcondition", [wrong, fn, api, bind], succeeds=False)
    assert error["message"] == "missing exact sequence provider postcondition", error
    _, old, _, _ = operations("and_then")
    failed = io.apply(c, ws, "empty", [io.PLAIN, old], succeeds=False)
    assert failed["message"] == "missing exact sequence provider postcondition", failed
    assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    ws = io.apply(c, ws, "search", [contract, fn, api, bind])
    assert ws["identities"]["position_iter"] == PIN
    check(verify(c, ws)["report"]["report"])
    return io.publish(c, ws)


def check(report):
    assert report["status"] == "PARTIALLY_VERIFIED"
    checks = [r for r in report["sequence_checks"] if r["implementation_hash"] == PIN]
    assert sorted((r["kind"], r["status"]) for r in checks) == [
        ("body_conformance", "VERIFIED"),
        ("public_refinement", "VERIFIED"),
    ]
    return [
        {k: v for k, v in r.items() if k not in ("solver", "solver_check")}
        for r in sorted(checks, key=lambda x: x["kind"])
    ]


def restore(c, paths):
    for name, path in paths.items():
        item = c.call("import_package", dict(path=str(path)))
        assert item["package_name"] == name
    return dict(item, package_path=path)


def replay(server, work, store, profiles):
    work.mkdir()
    paths = {
        name: io.clean_git_package(work / name, dict(package_name=name, package_path=BASE / profile / name))
        for name, profile in [("builtin", FRAME), ("syscalls", FRAME), ("stdlib", APP)]
    }
    core = io.clean_git_package(
        work / "core", dict(package_name="stdlib", package_path=BASE / CORE / "stdlib")
    )
    with frames.graph_session(server, work / "maintained", store) as c:
        shipped = restore(c, paths | {"stdlib": core})
        assert shipped["version_hash"] == profiles[CORE]["version"]
        ws = c.call("open_workspace", dict(package_name="stdlib"))
        maintained = check(verify(c, ws)["report"]["report"])
        built = io.build(c, shipped, False)
        row = active.catalog.check_rows(c, shipped, built)
        assert row["selected"] == sorted(r["selected"] for r in profiles[CORE]["roles"].values())
        witness(work / "core", built, "O0")
        print(store, "core", shipped["version_hash"], flush=True)
    with frames.graph_session(server, work / "author", store) as c:
        before = restore(c, paths)
        assert before["version_hash"] == profiles[APP]["version"] and before["imports"] == shipped["imports"]
        pub = stage(c)
        print(store, pub["version_hash"], flush=True)
        paths["stdlib"] = io.clean_git_package(work / "new", pub)
    candidate = inventory(paths["stdlib"], ("x86_64", "linux"))
    assert (
        candidate["version"]
        == pub["version_hash"]
        == "7bbedcb422bac0b005a549133916fd2369bf7778b1efdeec80e34120adf05314"
    )
    assert candidate["roles"] == profiles[APP]["roles"] | {SEARCH: profiles[CORE]["roles"][SEARCH]}
    with frames.graph_session(server, work / "cold", store) as c:
        item = restore(c, paths)
        assert item["version_hash"] == candidate["version"] and item["imports"] == before["imports"]
        ws = c.call("open_workspace", dict(package_name="stdlib"))
        checks = check(verify(c, ws)["report"]["report"])
        assert checks == maintained
        assert checks[0]["contract_hash"] == candidate["roles"][SEARCH]["contract"]
        assert checks[1]["interface_hash"] == candidate["roles"][SEARCH]["interface"]
        for profile in (APP, CORE):
            active.catalog.refuse(c, item, expected_version_hash=profiles[profile]["version"])
        receipts = {}
        for level in ("O0", "O3"):
            built = io.build(c, item, level == "O3")
            assert built["verification_status"] == "unchecked"
            row = active.catalog.check_rows(c, item, built)
            assert row["selected"] == sorted(r["selected"] for r in candidate["roles"].values())
            inputs = row["build_inputs"]
            receipts[level] = active.catalog.fingerprint(inputs)
            if level == "O0":
                stale = json.loads(json.dumps(inputs))
                (edge,) = [b for b in stale["bindings"] if b["impl_hash"] == PIN]
                edge["impl_hash"] = candidate["roles"]["stdlib.position"]["selected"]
                active.catalog.refuse(c, item, expected_build_inputs=stale)
            witness(work, built, level)
            print(store, level, receipts[level], flush=True)
    return dict(version=candidate["version"], imports=item["imports"], checks=checks, receipts=receipts)


def witness(work, built, level):
    imports = "".join(
        f"use restored::{built['exports']['stdlib.'+name]} as {name};\n"
        for name in ("position", "position_iter", "iter", "next")
    )
    source = imports + r"""
fn main() {
    for mask in 0u16..256 {
        let data: [bool;8] = std::array::from_fn(|i| mask & (1 << i) != 0);
        let expected = data.iter().position(|b| *b).map(|i| i as u64);
        let direct: Option<u64> = position::<bool>(&data,|b| *b);
        let mut cursor=iter::<bool>(&data);
        let mut seen=0;
        let by_iter: Option<u64> = position_iter::<&bool>(&mut cursor,|b| { seen+=1; *b });
        let copy=by_iter;
        assert_eq!((direct,by_iter,copy),(expected,expected,expected));
        let used=expected.map_or(8,|i| i as usize+1);
        assert_eq!(seen,used);
        assert_eq!(next::<&bool>(&mut cursor),data.get(used));
    }
    let mut events=[Some(0u64),None,Some(u64::MAX),Some(1)].into_iter();
    let mut cursor=std::iter::from_fn(||events.next().flatten());
    assert_eq!(position_iter::<u64>(&mut cursor,|x|x==u64::MAX),None);
    assert_eq!(position_iter::<u64>(&mut cursor,|x|x==u64::MAX),Some(0));
    assert_eq!(next::<u64>(&mut cursor),Some(1));
}
"""
    subprocess.run([io.compile_witness(work, built, level, "search", source)], check=True, timeout=30)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("store", choices=["file", "sqlite"])
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    data = audit()
    work = args.work.resolve()
    data["candidate"] = replay(args.server.resolve(), work, args.store, data["profiles"])
    (work / "audit.json").write_text(json.dumps(data, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
