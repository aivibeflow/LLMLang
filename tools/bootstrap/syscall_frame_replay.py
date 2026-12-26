"""Shared ordinary MCP and exact binding replay for local syscall callers."""

from dataclasses import dataclass
import argparse
import json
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

IMPORTS = {PACKAGE + ":native_package": VERSIONS[PACKAGE]}


@dataclass(frozen=True)
class Frame:
    name: str
    pin: str
    role: str
    example: str | None
    checks: dict
    mutants: tuple

    def function(self, name):
        signature, body, post = self.checks[name]
        fn, api, binding = io.linux_function(self.name, name, signature, body)
        rule = dict(io.PLAIN, id="post_" + name, rules=[dict(kind="ensures", predicate=post)])
        fn["provided_contract"] = api["public_contract"] = io.local(rule["id"])
        return [rule, fn, api, binding]

    def check(self, c, ws):
        report = verify(c, ws)["report"]["report"]
        assert report["status"] == "VERIFIED" and len(report["checks"]) == len(self.checks)
        assert all(r["body"] == r["refinement"] == "verified" for r in report["checks"])
        print(report["boogie_summary"], flush=True)

    def provider(self, c):
        assert c.call("import_package", dict(path=str(ROOT / PACKAGE)))["version_hash"] == VERSIONS[PACKAGE]
        rule, _, api, _ = operations(self.role)
        deps = [
            dict(op="put_import", type="native_package", library=PACKAGE, version=VERSIONS[PACKAGE]),
            rule,
            api,
        ]
        return io.apply(c, io.create(c, self.name), "provider", deps)

    def author(self, server, work):
        with session(server, work / "author") as c:
            ws = self.provider(c)
            ws = io.apply(c, ws, "frame", [op for name in self.checks for op in self.function(name)])
            self.check(c, ws)
            return io.publish(c, ws)

    def negative(self, server, work, store):
        for index, (name, old, new) in enumerate(self.mutants):
            with session(server, work / str(index), store) as c:
                ops = self.function(name)
                assert old in ops[1]["canonical_body"]
                ops[1]["canonical_body"] = ops[1]["canonical_body"].replace(old, new)
                ws = (
                    self.provider(c)
                    if PACKAGE + "::" in ops[1]["canonical_body"]
                    else io.create(c, self.name)
                )
                before = c.call("inspect_spg", {})["packages"]
                ws = io.apply(c, ws, "mutant", ops)
                r = c.call("verify_workspace", io.scope(ws))["report"]
                assert not r["ok"] and r["report"]["boogie_summary"]["errors"] > 0
                assert (
                    c.call("commit_workspace", io.scope(ws), succeeds=False)["code"] == "VerificationFailed"
                )
                assert c.call("inspect_spg", {})["packages"] == before
                print("rejected", name, old, flush=True)

    def native(self, work, built, level):
        work.mkdir(parents=True)
        source = work / "witness.rs"
        imports = [f"use restored::{s} as {r.split('.')[-1]};" for r, s in built["exports"].items()]
        source.write_text(
            "\n".join(imports) + "\n" + Path(__file__).with_name(self.name + "_witness.rs").read_text()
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

    def replay(self, server, work, store, graph, prior):
        from check_syscall_examples import blocked
        from syscall_entry_flow import call_references

        with session(server, work / store, store) as c:
            group.restore(c, graph)
            tables = package_tables(c, self.name)
            provider = package_tables(c, PACKAGE)
            (api,) = (r for r in provider["interfaces"].values() if r["name"] == PACKAGE + "." + self.role)
            assert tables["interfaces"][api["interfaceHash"]] == api
            (ref,) = (ref for f in tables["functions"].values() for ref in call_references(f["semanticBody"]))
            assert ref["required_interface_hash"] == api["interfaceHash"]
            assert ref["required_contract_hash"] == api["publicContractHash"]
            assert ref["function_signature_hash"] == api["functionSignatureHash"]
            self.check(c, c.call("open_workspace", dict(package_name=self.name)))
            wrong = io.create(c, self.name + "_bad_import")
            err = io.apply(
                c,
                wrong,
                "bad-pin",
                [dict(op="put_import", type="native_package", library=PACKAGE, version=self.pin)],
                succeeds=False,
            )
            assert err["code"] == "MissingDependency"
            inputs = {}
            for level in (0, 3):
                b = io.build(c, graph[self.name], level == 3, prior[level] if prior else None)
                assert b["verification_status"] == "unchecked"
                inputs[level] = b["build_inputs"]
                group.check_source_identities(
                    tables, inputs[level], group.archived_function_rows(graph[self.name]["package_path"])
                )
                assert inputs[level]["resolved_dependencies"] == [
                    dict(importer=self.name, library=PACKAGE, version_hash=VERSIONS[PACKAGE], imports={})
                ]
                assert len(inputs[level]["bindings"]) == len(self.checks) + 1
                assert {
                    (r["package_name"], r["interface_hash"], r["impl_hash"])
                    for r in inputs[level]["bindings"]
                } == {
                    (n, binding["interfaceHash"], binding["implHash"])
                    for n, t in [(self.name, tables), (PACKAGE, provider)]
                    for binding in t["bindings"].values()
                    if n == self.name or binding["interfaceHash"] == api["interfaceHash"]
                }
                if level == 0:
                    stale = dict(
                        inputs[level],
                        bindings=[
                            dict(b, impl_hash=self.pin) if b["package_name"] == PACKAGE else b
                            for b in inputs[level]["bindings"]
                        ],
                    )
                    err = c.call(
                        "build_package",
                        dict(
                            package_name=self.name,
                            target="linux-x86_64",
                            optimize=False,
                            expected_version_hash=self.pin,
                            expected_imports=IMPORTS,
                            expected_build_inputs=stale,
                        ),
                        succeeds=False,
                    )
                    assert err["code"] == "MissingDependency" and "recorded build inputs" in err["message"]
                self.native(work / "native" / store / str(level), b, level)
            if self.example is None:
                matrix = blocked(c, {n: package_tables(c, n) for n in graph if n != self.name})
                (work / (store + ".json")).write_text(json.dumps(matrix, indent=2, sort_keys=True) + "\n")
            else:
                blocked(c, {n: package_tables(c, n) for n in group.raw.BASE}, only=self.example)
            assert prior is None or prior == inputs
            print(store, "passed", flush=True)
            return inputs

    def main(self):
        parser = argparse.ArgumentParser(description=self.name)
        parser.add_argument("server", type=Path)
        parser.add_argument("work", type=Path)
        args = parser.parse_args()
        if not __debug__:
            parser.error("requires assertions")
        server, work = args.server.resolve(), args.work.resolve()
        work.mkdir(parents=True)
        pub = self.author(server, work)
        assert pub["version_hash"] == self.pin and pub["imports"] == IMPORTS
        assert group.semantic_files(Path(pub["package_path"])) == group.semantic_files(ROOT / self.name)
        for store in ("file", "sqlite"):
            self.negative(server, work / "negative" / store, store)
        graph = {}
        for k, v in {**group.raw.BASE, PACKAGE: VERSIONS[PACKAGE], self.name: self.pin}.items():
            path = (group.BASE if k in group.raw.BASE else ROOT) / k
            deps = (
                IMPORTS
                if k == self.name
                else {n + ":native_package": group.raw.BASE[n] for n in group.DIRECT.get(k, ())}
            )
            pub = dict(package_name=k, package_path=path, version_hash=v, imports=deps)
            checkout = io.clean_git_package(work / "git" / k, pub)
            assert io.archive_files(checkout) == io.archive_files(path)
            graph[k] = dict(pub, package_path=checkout)
        if self.example is None:
            from check_syscall_examples import PROVIDERS

            for k in ("stdlib", "libc", "linux_net"):
                pub = (
                    dict(group.selected(k), package_path=PROVIDERS / k)
                    if k == "stdlib"
                    else dict(package_name=k, version_hash=VERSIONS[k], imports={}, package_path=ROOT / k)
                )
                checkout = io.clean_git_package(work / "git" / k, pub)
                assert io.archive_files(checkout) == io.archive_files(pub["package_path"])
                graph[k] = dict(pub, package_path=checkout)
        inputs = self.replay(server, work, "file", graph, None)
        self.replay(server, work, "sqlite", graph, inputs)
        if self.example is None:
            assert (work / "file.json").read_bytes() == (work / "sqlite.json").read_bytes()
