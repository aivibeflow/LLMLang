"""Author the local 0006 frame predicates. No syscall authority is issued."""

import argparse
from pathlib import Path
import subprocess

from check_syscall_examples import (
    PACKAGE,
    ROOT,
    VERSIONS,
    group,
    io,
    operations,
    package_tables,
    session,
    verify,
)

NAME = "pipe_frame"
PIN = "927a82b24b237b9dbf145595bbfd8fc35d4323c1a503f0993e03df4743b00ceb"
IMPORTS = {PACKAGE + ":native_package": VERSIONS[PACKAGE]}
# Prefix and release are *premises* supplied by a future checked boundary.
# The array itself starts fully initialized, including on failure.
CHECKS = {
    "pair_prefix": (
        "(raw: I64, produced: I32, released: Bool) -> Bool",
        """{ if raw != 0 { return false; }
        if produced != 8i32 { return false; }
        return released; }""",
        "result == (raw == 0 and produced == 8 and released)",
    ),
    "pair_fields": (
        "(reader: I32, writer: I32) -> Bool",
        """{ if reader < 0i32 { return false; }
        if writer < 0i32 { return false; }
        return reader != writer; }""",
        "result == (reader >= 0 and writer >= 0 and reader != writer)",
    ),
    "poll_frame": (
        "(reader: I32, fd: I32, events: I16, offset: I32, extent: I32, released: Bool) -> Bool",
        """{ if reader < 0i32 { return false; }
        if fd != reader { return false; }
        if events != 1i16 { return false; }
        if offset != 6i32 { return false; }
        if extent != 2i32 { return false; }
        return released; }""",
        "result == (reader >= 0 and fd == reader and events == 1 and offset == 6 and extent == 2 and released)",
    ),
    "poll_continue": (
        "(second: Bool, timeout: I32, raw: I64, revents: I16) -> Bool",
        """{ if second {
            if timeout != 1000i32 { return false; }
            if raw != 1 { return false; }
            return revents - (revents / 2i16) * 2i16 != 0i16;
        }
        if timeout != 10i32 { return false; }
        if raw != 0 { return false; }
        return revents == 0i16; }""",
        "result == ((second and timeout == 1000 and raw == 1 and revents != quotient(revents, 2) * 2) or (not second and timeout == 10 and raw == 0 and revents == 0))",
    ),
    "finish": (
        "(created: I64, passed: Bool, output: I64, input: I64) -> I64",
        """{ if created != 0 { return 1; }
        return syscall_example_ops::pipe_result(passed, output, input); }""",
        "((result == 0) == (created == 0 and passed and output == 0 and input == 0)) and (result == 0 or result == 1)",
    ),
}


def function(name):
    signature, body, post = CHECKS[name]
    fn, api, binding = io.linux_function(NAME, name, signature, body)
    rule = dict(io.PLAIN, id="post_" + name, rules=[dict(kind="ensures", predicate=post)])
    fn["provided_contract"] = api["public_contract"] = io.local(rule["id"])
    return [rule, fn, api, binding]


def check(c, ws):
    report = verify(c, ws)["report"]["report"]
    assert report["status"] == "VERIFIED" and len(report["checks"]) == len(CHECKS)
    assert all(r["body"] == r["refinement"] == "verified" for r in report["checks"])
    print(report["boogie_summary"], flush=True)


def author(server, work):
    with session(server, work / "author") as c:
        assert c.call("import_package", dict(path=str(ROOT / PACKAGE)))["version_hash"] == VERSIONS[PACKAGE]
        rule, _, api, _ = operations("pipe_result")
        deps = [
            dict(op="put_import", type="native_package", library=PACKAGE, version=VERSIONS[PACKAGE]),
            rule,
            api,
        ]
        ws = io.apply(c, io.create(c, NAME), "provider", deps)
        ws = io.apply(c, ws, "frame", [op for name in CHECKS for op in function(name)])
        check(c, ws)
        return io.publish(c, ws)


def negative(server, work):
    for name, old, new in (
        ("pair_prefix", "8i32", "4i32"),
        ("pair_fields", "reader != writer", "reader == writer"),
        ("poll_frame", "6i32", "4i32"),
        ("poll_continue", "1000i32", "10i32"),
        ("poll_continue", "raw != 1", "raw == -4 { return true; } if raw != 1"),
        ("poll_frame", "return released;", "return true;"),
    ):
        with session(server, work / (name + "-" + old.split()[0])) as c:
            ops = function(name)
            assert old in ops[1]["canonical_body"]
            ops[1]["canonical_body"] = ops[1]["canonical_body"].replace(old, new)
            ws = io.apply(c, io.create(c, NAME), "mutant", ops)
            r = c.call("verify_workspace", io.scope(ws))["report"]
            assert not r["ok"] and r["report"]["boogie_summary"]["errors"] > 0
            assert c.call("commit_workspace", io.scope(ws), succeeds=False)["code"] == "VerificationFailed"
            assert c.call("inspect_spg", {})["packages"] == []
            print("rejected", name, old, flush=True)


def native(work, built, level):
    work.mkdir(parents=True)
    source = work / "witness.rs"
    imports = [f"use restored::{s} as {r.split('.')[-1]};" for r, s in built["exports"].items()]
    source.write_text(
        "\n".join(imports) + "\n" + Path(__file__).with_name("pipe_frame_witness.rs").read_text()
    )
    subprocess.run(
        [
            "rustc",
            "--edition=2021",
            "--extern",
            "restored=" + built["artifact"],
            "-C",
            f"opt-level={level}",
            str(source),
            "-o",
            str(work / "check"),
        ],
        check=True,
        timeout=60,
    )
    subprocess.run([work / "check"], check=True, timeout=10)


def replay(server, work, store, graph, prior):
    from check_syscall_examples import blocked
    from syscall_entry_flow import call_references

    with session(server, work / store, store) as c:
        group.restore(c, graph)
        tables = package_tables(c, NAME)
        provider = package_tables(c, PACKAGE)
        (api,) = (r for r in provider["interfaces"].values() if r["name"] == PACKAGE + ".pipe_result")
        assert tables["interfaces"][api["interfaceHash"]] == api
        (ref,) = (ref for f in tables["functions"].values() for ref in call_references(f["semanticBody"]))
        assert ref["required_interface_hash"] == api["interfaceHash"]
        assert ref["required_contract_hash"] == api["publicContractHash"]
        assert ref["function_signature_hash"] == api["functionSignatureHash"]
        check(c, c.call("open_workspace", dict(package_name=NAME)))
        inputs = {}
        for level in (0, 3):
            b = io.build(c, graph[NAME], level == 3, prior[level] if prior else None)
            assert b["verification_status"] == "unchecked"
            inputs[level] = b["build_inputs"]
            group.check_source_identities(
                tables, inputs[level], group.archived_function_rows(graph[NAME]["package_path"])
            )
            assert inputs[level]["resolved_dependencies"] == [
                dict(importer=NAME, library=PACKAGE, version_hash=VERSIONS[PACKAGE], imports={})
            ]
            assert len(inputs[level]["bindings"]) == len(CHECKS) + 1
            assert {
                (r["package_name"], r["interface_hash"], r["impl_hash"]) for r in inputs[level]["bindings"]
            } == {
                (n, binding["interfaceHash"], binding["implHash"])
                for n, t in [(NAME, tables), (PACKAGE, provider)]
                for binding in t["bindings"].values()
                if n == NAME or binding["interfaceHash"] == api["interfaceHash"]
            }
            if level == 0:
                stale = dict(
                    inputs[level],
                    bindings=[
                        dict(b, impl_hash=PIN) if b["package_name"] == PACKAGE else b
                        for b in inputs[level]["bindings"]
                    ],
                )
                err = c.call(
                    "build_package",
                    dict(
                        package_name=NAME,
                        target="linux-x86_64",
                        optimize=False,
                        expected_version_hash=PIN,
                        expected_imports=IMPORTS,
                        expected_build_inputs=stale,
                    ),
                    succeeds=False,
                )
                assert err["code"] == "MissingDependency" and "recorded build inputs" in err["message"]
            native(work / "native" / store / str(level), b, level)
        blocked(c, {"syscalls": package_tables(c, "syscalls")}, only="0006")
        assert prior is None or prior == inputs
        print(store, "passed", flush=True)
        return inputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    server, work = args.server.resolve(), args.work.resolve()
    work.mkdir(parents=True)
    pub = author(server, work)
    assert pub["version_hash"] == PIN and pub["imports"] == IMPORTS
    assert group.semantic_files(Path(pub["package_path"])) == group.semantic_files(ROOT / NAME)
    negative(server, work / "negative")
    graph = {}
    for k, v in {**group.raw.BASE, PACKAGE: VERSIONS[PACKAGE], NAME: PIN}.items():
        path = (group.BASE if k in group.raw.BASE else ROOT) / k
        deps = (
            IMPORTS
            if k == NAME
            else {n + ":native_package": group.raw.BASE[n] for n in group.DIRECT.get(k, ())}
        )
        pub = dict(package_name=k, package_path=path, version_hash=v, imports=deps)
        checkout = io.clean_git_package(work / "git" / k, pub)
        assert io.archive_files(checkout) == io.archive_files(path)
        graph[k] = dict(pub, package_path=checkout)
    inputs = replay(server, work, "file", graph, None)
    replay(server, work, "sqlite", graph, inputs)


if __name__ == "__main__":
    main()
