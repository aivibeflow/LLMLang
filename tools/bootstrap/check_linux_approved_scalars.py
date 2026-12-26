"""Author, publish and cold-check the five approved Linux descriptor adapters."""

import argparse
from pathlib import Path
import subprocess

from check_linux_errno import EXPECTED, OPS, SLOT
from check_linux_scalar_review import PRIOR, DESCRIPTORS, frames, io, old, sources, contracts
from unified_cycle_e2e import verify
from unified_first_block_e2e import package_tables

APPROVAL = old.read(io.REVIEW.with_name("implementation-080-scalar-approved.json"))
PUBLICATIONS = old.read(io.REVIEW.with_name("implementation-080-scalar-publications.json"))
ROLES = {
    "dup": ("fd: I32", "fd as U32"),
    "dup3": ("oldfd: I32, newfd: I32, flags: I32", "oldfd as U32, newfd as U32, flags"),
    "fsync": ("fd: I32", "fd as U32"),
    "ftruncate": ("fd: I32, length: I64", "fd as U32, length"),
    "fchmod": ("fd: I32, mode: U32", "fd as U32, mode as U16"),
}


def reject(client, ws, label, ops):
    failure = io.apply(client, ws, label, ops, succeeds=False)
    assert failure["code"] in ("InvalidArguments", "ValidationFailed"), failure


def link(client, name, providers, *, workspace=None):
    ops = [io.PLAIN]
    for pub, roles in providers:
        package = pub["package_name"]
        table = package_tables(client, package)
        ops.append(dict(op="put_import", library=package, type="native_package", version=pub["version_hash"]))
        for role in roles:
            (api,) = (a for a in table["interfaces"].values() if a["name"] == package + "." + role)
            signature = table["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"]
            ops.append(
                dict(
                    op="put_interface",
                    id="provider_" + role,
                    name=api["name"],
                    signature=signature,
                    public_contract=io.local("plain"),
                )
            )
    return io.apply(client, workspace or io.create(client, name), "links", ops)


def reproduce(client):
    """Re-key only the five original declaration rows and rehash the published preimages."""
    receipt = old.read(io.REVIEW.with_name("implementation-080-scalar-review.json"))
    registry = old.load_registry()
    wrappers = PRIOR["pending"]["wrappers"]
    registry["wrappers"] = {r["historical"]: registry["wrappers"][r["historical"]] for r in wrappers.values()}
    identities = {r["historical"]: dict(impl_hash=r["comparison"]) for r in wrappers.values()}
    catalog = old.candidate_catalog(registry, identities, receipt["builtin"]["implementations"])
    assert old.digest(catalog) == receipt["comparison_catalog"] == APPROVAL["catalog_digest"]
    manifest = old.read(old.PACKAGES / "syscalls/manifest.json")
    rules = old.boundary_rows(manifest, catalog)
    assert rules == APPROVAL["contract_rules"] and sorted(rules) == receipt["rule_pairs"]
    table = package_tables(client, "syscalls")
    candidates, pairs = {}, {}
    for name, row in wrappers.items():
        pin = row["proposed"]
        fn = table["functions"][pin["impl_hash"]]
        ast = fn["semanticBody"]
        assert old.semantic_identity(fn, ast) == dict(impl_hash=pin["impl_hash"], body_hash=pin["body_hash"])
        assert (
            old.interface_hash("syscalls." + name, fn["providedContractHash"], fn["functionSignatureHash"])
            == pin["interface_hash"]
        )
        approved = APPROVAL["wrappers"][name]
        assert all(approved[k] == v for k, v in row.items())
        edge = approved["primitive_obligation"]
        assert edge["obligation_hash"] == pin["obligation_hash"]
        candidates[name] = dict(
            body=ast, body_hash=fn["bodyHash"], implementation_hash=fn["implHash"], call_compatibility=edge
        )
        pairs[name] = (ast, catalog["wrappers"][row["comparison"]])
    proposal = dict(
        admission=False, catalog=catalog, rules=rules, ordinary=candidates, builtin=receipt["builtin"]
    )
    assert old.digest(proposal) == receipt["proposal"] == APPROVAL["proposal_digest"]
    result = contracts.run(pairs)
    assert result["checks"] == receipt["conditional"]["checks"]
    print(
        "reproduced",
        old.digest(proposal),
        "z3",
        result["solver"],
        sum(map(len, result["checks"].values())),
        flush=True,
    )


def wrappers(client, builtin):
    ws = link(client, "syscalls", [(builtin, ["syscall"])])
    other = link(client, "other", [(builtin, ["syscall"])])
    reject(
        client,
        ws,
        "unapproved_getpid",
        [io.PLAIN, *io.linux_function("syscalls", "getpid", "() -> I64", "{ builtin::syscall(39) }")],
    )
    functions = sources()
    operations = [io.PLAIN]
    for name, row in PRIOR["pending"]["wrappers"].items():
        source = functions[row["historical"]]["canonicalBody"]
        fn, api, bind = io.linux_function("syscalls", name, row["signature"], source)
        reject(client, ws, name + "target", [io.PLAIN, dict(fn, arch="i686")])
        reject(
            client,
            ws,
            name + "width",
            [io.PLAIN, dict(fn, signature=row["signature"].replace("U32", "I32", 1))],
        )
        if name == "dup":
            reject(
                client,
                other,
                "owner",
                [io.PLAIN, *io.linux_function("other", name, row["signature"], source)],
            )
            reject(client, ws, "alias", [io.PLAIN, fn, dict(api, name="syscalls.fsync"), bind])
        if name == "dup3":
            reject(
                client,
                ws,
                "wrong_order",
                [io.PLAIN, dict(fn, canonical_body=source.replace("oldfd, newfd", "newfd, oldfd"))],
            )
        operations.extend([fn, api, bind])
    ws = io.apply(client, ws, "wrappers", operations)
    report = verify(client, ws)["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED"
    assert len(report["ordinary_transfers"]) == 5
    for name, row in PRIOR["pending"]["wrappers"].items():
        pin = row["proposed"]
        assert ws["identities"][name] == pin["impl_hash"]
        assert ws["identities"][name + "_api"] == pin["interface_hash"]
        checked = report["ordinary_transfers"][pin["impl_hash"]]
        assert checked["obligation_hash"] == pin["obligation_hash"]
        proof = checked["correspondence"]
        assert proof["reviewed_implementation_hash"] == row["comparison"]
        assert proof["catalog_digest"] == PRIOR["pending"]["comparison_catalog"]
        assert proof["review_digest"] == old.digest(APPROVAL)
        assert proof["conditional_scalar"]["rule"]["syscall"] == name
    pub = io.publish(client, ws)
    print("syscalls", pub["version_hash"], flush=True)
    reproduce(client)
    return pub


def scalar_operations():
    operations = {}
    for name, (params, args) in ROLES.items():
        names = ", ".join(p.split(":")[0] for p in params.split(", "))
        operations[name] = (
            f"({params}) -> I32",
            f"{name}_with_errno({names})",
            f"""{{let raw=syscalls::{name}({args});
if raw >= -4095i64 && raw < 0i64 {{ let slot={SLOT}; *slot=(-raw) as I32; -1i32 }} else {{raw as I32}} }}""",
        )
    return operations


def callers(client, builtin, syscalls):
    ws = link(
        client, "libc", [(builtin, ["libc_task_errno_slot", "libc_thread_errno_slot"]), (syscalls, ROLES)]
    )
    operations = {n: OPS[n] for n in ("errno_location", "errno_get", "errno_set")}
    operations.update(scalar_operations())
    pins = {}
    for name, (signature, predicate, expression) in operations.items():
        source = "{ unsafe " + expression + " }"
        fn, api, bind = io.linux_function("libc", name, signature, source)
        contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=predicate)])
        if name in ROLES:
            if name == "dup":
                reject(
                    client,
                    ws,
                    "wrong_role",
                    [contract, dict(fn, canonical_body=source.replace("syscalls::dup", "syscalls::fsync"))],
                )
            reject(client, ws, name + "target", [contract, dict(fn, os="darwin")])
            reject(client, ws, name + "plain", [io.PLAIN, fn])
            for i, (before, after) in enumerate(
                [
                    ("-4095", "-4096"),
                    ("(-raw)", "raw"),
                    ("raw as I32", "0i32"),
                    ("c_is_null(task)", "!c_is_null(task)"),
                    ("oldfd as U32" if name == "dup3" else "fd as U32", "0u32"),
                    ("raw as I32", f"let slot={SLOT}; *slot=0i32; raw as I32"),
                ]
            ):
                assert before in source
                reject(
                    client,
                    ws,
                    name + "mutation" + str(i),
                    [contract, dict(fn, canonical_body=source.replace(before, after))],
                )
        ws = io.apply(client, ws, name, [contract, fn, api, bind])
        pins[name] = ws["identities"][name]
        if name in EXPECTED:
            assert pins[name] == EXPECTED[name]
    report = verify(client, ws)["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED"
    for name in ROLES:
        checks = [r for r in report["syscall_checks"] if r["implementation_hash"] == pins[name]]
        origins = [r for r in report["pointer_origin_checks"] if r["implementation_hash"] == pins[name]]
        for rows in (checks, origins):
            assert sorted(r["kind"] for r in rows) == ["body_conformance", "public_refinement"]
        for check in checks:
            assert check["status"] == "PROVED_UNDER_ASSUMPTION" and check["predicate"] == operations[name][1]
            proof = check["errno_adapter"]
            assert (
                proof["providers"][0]["ordinary_implementation_hash"]
                == PRIOR["pending"]["wrappers"][name]["proposed"]["impl_hash"]
            )
            assert proof["bounds"]["caller_premises"] == [
                "exclusive_current_errno_slot",
                "no_intervening_slot_change",
            ]
            assert proof["bounds"]["unchanged"] == [[0, 2147483647 if name in ("dup", "dup3") else 0]]
            assert all(
                r["status"] == "VERIFIED" and r["access"] == "error_store" and r["errno_adapter"] == proof
                for r in origins
            )
    pub = io.publish(client, ws)
    print("libc", pub["version_hash"], flush=True)
    return pub


def witness(work, store, built):
    assert set(built["exports"]) == {
        "libc." + n for n in [*ROLES, "errno_location", "errno_get", "errno_set"]
    }
    uses = "".join(
        f"use restored::{sym} as {role.split('.')[-1]};\n" for role, sym in built["exports"].items()
    )
    source = Path(__file__).with_name("linux_approved_scalars_witness.rs").read_text()
    exe = io.compile_witness(work, built, "O0", "scalars_" + store, uses + source)
    subprocess.run([exe], cwd=work / store, check=True, timeout=15)
    injections(work, store, exe)


def injections(work, store, exe):
    for name in ROLES:
        for raw in [-4095, -1, 0] + ([2147483647] if name in ("dup", "dup3") else []):
            trace = work / f"{store}-{name}-{raw}.log"
            subprocess.run(
                [
                    "strace",
                    "-qq",
                    "-e",
                    "trace=" + name,
                    "-e",
                    "raw=" + name,
                    "-e",
                    f"inject={name}:retval={raw}",
                    "-o",
                    trace,
                    exe,
                    name,
                    str(raw),
                ],
                check=True,
                timeout=15,
            )
            (line,) = (line for line in trace.read_text().splitlines() if "INJECTED" in line)
            args = {
                "dup3": ", 0xd3, 0xffffffffffffffff",
                "ftruncate": ", 0x8000000000000000",
                "fchmod": ", 0x1a4",
            }.get(name, "")
            assert line.startswith(f"{name}(0xffffffff{args})"), line
    print(store, "native success, EBADF and 17 injected controls passed", flush=True)


def check_publication(pub, table, report):
    """Match selected implementations, exact obligation sets and verification queries."""
    pkg = pub["package_name"]
    expected = PUBLICATIONS[pkg]
    assert pub["version_hash"] == expected["version"] and pub["imports"] == expected["imports"]
    assert old.digest(table["verification_obligations"]) == expected["obligations"]
    assert old.digest(table["bindings"]) == expected["bindings"]
    assert set(expected["operations"]) == set(ROLES)
    for name, entry in expected["operations"].items():
        pin = entry["implementation"]
        assert table["interfaces"][entry["interface"]]["name"] == pkg + "." + name
        (binding,) = (b for b in table["bindings"].values() if b["interfaceHash"] == entry["interface"])
        assert binding["implHash"] == pin and binding["arch"] == "x86_64" and binding["os"] == "linux"
        if pkg == "syscalls":
            assert report["ordinary_transfers"][pin]["query_hash"] == entry["query"]
        else:
            checks = [r for r in report["syscall_checks"] if r["implementation_hash"] == pin]
            assert len(checks) == 2 and all(
                r["errno_adapter"]["query_hash"] == entry["query"] for r in checks
            )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    server, work = args.server.resolve(), args.work.resolve()
    if not __debug__ or work.exists():
        parser.error("requires assertions and a fresh work path")
    assert set(ROLES) == DESCRIPTORS == set(APPROVAL["wrappers"])
    with frames.graph_session(server, work / "author", "file") as client:
        builtin = io.author_builtin(client, old.read(io.REVIEW)["descriptor_catalog"])
        syscalls = wrappers(client, builtin)
        libc = callers(client, builtin, syscalls)
        packages = [
            (p, io.clean_git_package(work / p["package_name"], p), package_tables(client, p["package_name"]))
            for p in (builtin, syscalls, libc)
        ]
    for store in ("file", "sqlite"):
        with frames.graph_session(server, work / store, store) as client:
            for pub, path, tables in packages:
                restored = client.call("import_package", dict(path=str(path)))
                assert all(restored[k] == pub[k] for k in ("version_hash", "imports"))
                recovered = package_tables(client, pub["package_name"])
                for key in ("functions", "interfaces", "bindings", "verification_obligations"):
                    assert recovered[key] == tables[key]
            for pub in (syscalls, libc):
                ws = client.call("open_workspace", dict(package_name=pub["package_name"]))
                first = verify(client, ws)
                second = verify(client, ws)
                stats = second["cache_stats"]["generation"]
                assert stats["hits"] > 0 and stats["misses"] == 0, stats
                print(store, pub["package_name"], stats, flush=True)
                check_publication(
                    pub, package_tables(client, pub["package_name"]), second["report"]["report"]
                )
                for key in ("ordinary_transfers", "syscall_checks", "pointer_origin_checks"):
                    assert first["report"]["report"].get(key) == second["report"]["report"].get(key)
            built = io.build(client, libc, False)
            assert (
                io.build(client, libc, False, built["build_inputs"])["build_inputs"] == built["build_inputs"]
            )
            for field, value in [
                ("expected_version_hash", "0" * 64),
                ("expected_imports", dict(libc["imports"], **{"syscalls:native_package": "0" * 64})),
                ("target", "darwin-x86_64"),
            ]:
                request = dict(
                    package_name="libc",
                    target="linux-x86_64",
                    optimize=False,
                    expected_version_hash=libc["version_hash"],
                    expected_imports=libc["imports"],
                )
                request[field] = value
                err = client.call("build_package", request, succeeds=False)
                assert err["code"] == (
                    "UnsupportedProfile" if field == "target" else "MissingDependency"
                ), err
            witness(work, store, built)


if __name__ == "__main__":
    main()
