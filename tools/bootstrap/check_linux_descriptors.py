"""Publish the two reviewed Linux wrapper sets under one exact syscall import."""

import argparse
from copy import deepcopy
import json
from pathlib import Path
import shutil
import subprocess

import check_linux_approved_scalars as scalar
import check_linux_errno as errno
import check_libc_decisions as decisions
from active_size_closure import catalog, frames, io
from unified_cycle_e2e import verify
from unified_first_block_e2e import package_tables

PROFILES = io.ROOT / "draft/packages/profiles"
BASE = PROFILES / "linux-framing"
GROUP = PROFILES / "linux-descriptors"
RECEIPT = io.ROOT / "draft/reports/implementation-080-linux-descriptors.json"
VERSIONS = {
    "builtin": errno.BASE["builtin"],
    "syscalls": "d314db903912958e9b19e98dc370d886a0fa6dab5123d2788029ccd971e772e1",
    "libc": "9b3af87aa29504033e921cf66cb08c9b63a2e7a3d8481d86dd3ac92852692f47",
}
OPERATIONS = errno.OPS | scalar.scalar_operations()


def workspace(c, name):
    return c.call("open_workspace", dict(package_name=name))


def runs(tables):
    # Run IDs and timestamps differ across independent commits.
    return sorted(
        (r["obligationHash"], r["toolchainDigest"], r["status"]) for r in tables["verification_runs"].values()
    )


def extend_syscalls(c):
    ws = workspace(c, "syscalls")
    sources = scalar.sources()
    ops = [io.PLAIN]
    for role, row in scalar.PRIOR["pending"]["wrappers"].items():
        body = sources[row["historical"]]["canonicalBody"]
        ops.extend(io.linux_function("syscalls", role, row["signature"], body))
    return io.apply(c, ws, "approved", ops)


def author(server, work):
    with frames.graph_session(server, work, "file") as c:
        for name, version in errno.BASE.items():
            pub = c.call("import_package", dict(path=str(BASE / name)))
            assert pub["version_hash"] == version
        before = package_tables(c, "syscalls")
        ws = extend_syscalls(c)
        assert len(verify(c, ws)["report"]["report"]["ordinary_transfers"]) == 14
        syscalls = io.publish(c, ws)
        current = package_tables(c, "syscalls")
        for key in ("functions", "interfaces", "verification_obligations"):
            assert all(current[key][k] == v for k, v in before[key].items())
        errno.diagnostic(c, "libc")
        ws = scalar.link(
            c,
            "libc",
            [
                (
                    dict(package_name="builtin", version_hash=VERSIONS["builtin"]),
                    ["libc_thread_errno_slot", "libc_task_errno_slot"],
                ),
                (syscalls, ["close", "lseek", *scalar.ROLES]),
            ],
            workspace=workspace(c, "libc"),
        )
        for name, (sig, pred, body) in OPERATIONS.items():
            contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=pred)])
            ws = io.apply(
                c, ws, name, [contract, *io.linux_function("libc", name, sig, "{ unsafe " + body + " }")]
            )
        ws = decisions.stage(c, ws)
        assert verify(c, ws)["report"]["report"]["scalar_status"] == "VERIFIED"
        libc = io.publish(c, ws)
        for item in [syscalls, libc]:
            name = item["package_name"]
            assert item["version_hash"] == VERSIONS[name]
            assert catalog.semantics(Path(item["package_path"])) == catalog.semantics(GROUP / name)
            assert (
                catalog.fingerprint(runs(package_tables(c, name)))
                == json.loads(RECEIPT.read_text())[name]["runs"]
            )
            print("reproduced", name, item["version_hash"], flush=True)


def evidence(name, path, t, report, built):
    assert list(t["versions"]) == [VERSIONS[name]]
    selected = {}
    for b in t["bindings"].values():
        api = t["interfaces"][b["interfaceHash"]]
        role = api["name"]
        scope = ["", ""] if role == "builtin.trap" else ["x86_64", "linux"]
        assert role not in selected and b["versionHash"] == VERSIONS[name]
        fn = t["functions"][b["implHash"]]
        assert scope == [b["arch"], b["os"]] == [fn["arch"], fn["os"]]
        assert fn["providedContractHash"] == api["publicContractHash"]
        selected[role] = dict(
            scope=scope,
            implementation=b["implHash"],
            interface=b["interfaceHash"],
            contract=api["publicContractHash"],
        )
    private = sorted(set(t["functions"]) - {r["implementation"] for r in selected.values()})
    assert (len(selected), len(private)) == {"builtin": (4, 0), "syscalls": (14, 0), "libc": (11, 3)}[name]
    assert {b["impl_hash"] for b in built["build_inputs"]["bindings"] if b["package_name"] == name} == {
        r["implementation"] for r in selected.values()
    }
    proof = {}
    for row in report["primitive_boundaries"]:
        assert row["status"] == "ASSUMED"
    if name == "builtin":
        assert len(report["primitive_boundaries"]) == 4
        proof["boundaries"] = report["primitive_boundaries"]
    if name == "syscalls":
        transfers = report["ordinary_transfers"]
        assert len(transfers) == 14
        for role, row in selected.items():
            transfer = transfers[row["implementation"]]
            assert transfer["status"] == "CONDITIONAL"
            edge = t["verification_obligations"][transfer["obligation_hash"]]
            assert edge["callerImplHash"] == row["implementation"]
            proof[role] = transfer["query_hash"]
    if name != "libc":
        assert report["status"] == "ASSUMPTIONS_RECORDED"
    else:
        assert report["status"] == "PARTIALLY_VERIFIED" and report["scalar_status"] == "VERIFIED"
        assert len(report["checks"]) == 3 and all(
            r["body"] == r["refinement"] == "verified" for r in report["checks"]
        )
        assert len(report["sequence_checks"]) == 2 and all(
            r["status"] == "VERIFIED" for r in report["sequence_checks"]
        )
        assert len(report["syscall_checks"]) == len(report["pointer_origin_checks"]) == 20
        assert (
            sorted(report["identities"][r["function"]]["implementation_hash"] for r in report["checks"])
            == private
        )
        proof["private_source"] = report["boogie_source_sha256"]
        proof["diagnostic"] = catalog.fingerprint(report["sequence_checks"])
        for role, (_, predicate, _) in OPERATIONS.items():
            pin = selected["libc." + role]["implementation"]
            for section, status in [
                ("syscall_checks", "PROVED_UNDER_ASSUMPTION"),
                ("pointer_origin_checks", "VERIFIED"),
            ]:
                rows = [r for r in report[section] if r["implementation_hash"] == pin]
                assert sorted(r["kind"] for r in rows) == ["body_conformance", "public_refinement"]
                assert all(r["status"] == status for r in rows)
                for r in rows:
                    adapter = r["errno_adapter"]
                    assert adapter["operation"] == "libc." + role
                    query = adapter["query_hash"]
                    assert proof.setdefault(role, query) == query
                    if section == "syscall_checks":
                        assert r["predicate"] == predicate
                    for call in adapter["calls"]:
                        interface = call["binding"]["interface"]
                        package = interface["name"].split(".")[0]
                        assert interface["version_hash"] == VERSIONS[package]
                        assert (
                            dict(
                                package_name=package,
                                impl_hash=call["callee_impl_hash"],
                                interface_hash=interface["interface_hash"],
                            )
                            in built["build_inputs"]["bindings"]
                        )
    if name != "builtin":
        for role, old in scalar.PUBLICATIONS[name]["operations"].items():
            item = selected[name + "." + role]
            assert item["implementation"] == old["implementation"] and item["interface"] == old["interface"]
            assert proof[role if name == "libc" else name + "." + role] != old["query"]
    return dict(
        version=VERSIONS[name],
        imports=built["imports"],
        selected=selected,
        private=private,
        proof=proof,
        status=report["status"],
        semantic_files=catalog.semantics(path),
        obligations=catalog.fingerprint(t["verification_obligations"]),
        runs=catalog.fingerprint(runs(t)),
        inputs=catalog.fingerprint(built["build_inputs"]),
        source=built["build_inputs"]["generated_source_sha256"],
    )


def native(work, built, level):
    uses = "".join(
        f"use restored::{sym} as {role.split('.')[-1]};\n" for role, sym in built["exports"].items()
    )
    src = Path(__file__).with_name("linux_descriptors_witness.rs").read_text()
    exe = io.compile_witness(work, built, level, "descriptors", uses + src)
    cwd = work / level
    cwd.mkdir()
    subprocess.run([exe], cwd=cwd, check=True, timeout=15)


def stale(server, work, store, paths):
    with frames.graph_session(server, work, store) as c:
        c.call("import_package", dict(path=str(paths["builtin"])))
        # An otherwise valid nine-wrapper proof table cannot cover fourteen calls.
        broken = work / "short" / "syscalls"
        shutil.copytree(paths["syscalls"], broken)
        for filename in ("verification_obligations.dump", "verification_obligations.index.pb"):
            shutil.copyfile(BASE / "syscalls" / filename, broken / filename)
        error = c.call("import_package", dict(path=str(broken)), succeeds=False)
        assert error["code"] == "ValidationFailed" and "primitive call obligation" in error["message"]
        previous = c.call("import_package", dict(path=str(BASE / "syscalls")))
        assert previous["version_hash"] == errno.BASE["syscalls"]
        error = c.call("import_package", dict(path=str(paths["libc"])), succeeds=False)
        assert error["code"] == "MissingDependency" and VERSIONS["syscalls"] in error["message"]
        error = c.call("import_package", dict(path=str(paths["syscalls"])), succeeds=False)
        assert error["code"] == "Conflict"
        assert list(package_tables(c, "syscalls")["versions"]) == [errno.BASE["syscalls"]]
        print(store, "three stale imports refused", flush=True)


def replay(server, work, store, paths):
    receipt = json.loads(RECEIPT.read_text())
    with frames.graph_session(server, work, store) as c:
        for name, path in paths.items():
            pub = c.call("import_package", dict(path=str(path)))
            pub["package_path"] = path
            assert pub["version_hash"] == VERSIONS[name]
            ws = workspace(c, name)
            proof = verify(c, ws)["report"]["report"]
            tables = package_tables(c, name)
            built = io.build(c, pub, False)
            row = catalog.check_rows(c, pub, built)
            assert row["verification_status"] == "unchecked"
            assert evidence(name, path, tables, proof, built) == receipt[name], name
            print(store, name, len(row["selected"]), "selected", flush=True)
        for previous in [errno.BASE["syscalls"], scalar.PUBLICATIONS["syscalls"]["version"]]:
            imports = pub["imports"] | {"syscalls:native_package": previous}
            catalog.refuse(c, pub, expected_imports=imports)
        wrong = deepcopy(built["build_inputs"])
        selected = receipt["syscalls"]["selected"]
        edge = next(
            b for b in wrong["bindings"] if b["impl_hash"] == selected["syscalls.dup"]["implementation"]
        )
        edge["impl_hash"] = selected["syscalls.close"]["implementation"]
        catalog.refuse(c, pub, expected_build_inputs=wrong)
        catalog.refuse(c, pub, expected_version_hash=errno.VERSION)
        sig, _, expr = OPERATIONS["dup"]
        fn, *_ = io.linux_function("libc", "dup", sig, "{ unsafe " + expr + " }")
        scalar.reject(c, ws, "unsupported-plain", [io.PLAIN, fn])
        scalar.reject(
            c,
            workspace(c, "syscalls"),
            "unapproved",
            [io.PLAIN, *io.linux_function("syscalls", "getpid", "() -> I64", "{ builtin::syscall(39) }")],
        )
        again = io.build(c, pub, False, built["build_inputs"])
        assert again["build_inputs"] == built["build_inputs"]
        native(work, again, "O0")
        native(work, io.build(c, pub, True), "O3")
        print(store, "six refusals, O0 and O3 passed", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--store", choices=["file", "sqlite"])
    args = parser.parse_args()
    if not __debug__ or args.work.exists():
        parser.error("requires assertions and fresh output")
    server, work = args.server.resolve(), args.work.resolve()
    if not args.store:
        author(server, work / "author")
    paths = {
        name: io.clean_git_package(
            work / name, dict(package_name=name, package_path=(BASE if name == "builtin" else GROUP) / name)
        )
        for name in VERSIONS
    }
    for store in ([args.store] if args.store else ["file", "sqlite"]):
        stale(server, work / (store + "-stale"), store, paths)
        replay(server, work / store, store, paths)
