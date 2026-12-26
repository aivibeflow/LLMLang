"""Publish the two reviewed Linux wrapper sets under one exact syscall import."""

import argparse
from copy import deepcopy
import json
from hashlib import sha256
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


def compose(c):
    return compose_checked(c)[:2]


def compose_checked(c):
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
    proof = verify(c, ws)["report"]["report"]
    assert proof["scalar_status"] == "VERIFIED"
    libc = io.publish(c, ws)
    return syscalls, libc, proof


def author(server, work):
    with frames.graph_session(server, work, "file") as c:
        syscalls, libc = compose(c)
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


def correspondence_hash(data, call):
    # Rust serializes the Value in key order and ResolvedCall in declaration order.
    ordered = json.loads(json.dumps(data, sort_keys=True))
    encoded = json.dumps(["llmlang-ordinary-scalar-correspondence/v1", ordered, call],
                         ensure_ascii=False, separators=(",", ":"))
    return sha256(encoded.encode()).hexdigest()


def reconcile(name, tables, report, inputs, receipt, transfers):
    """Recompute semantic IDs and call rows without trusting stored run statuses."""
    from check_sum_calls import hashed

    def resolve(target):
        package = target.split(".")[0]
        pub = receipt[package]
        pin = pub["selected"][target]
        binding = dict(target_arch="x86_64", target_os="linux", binding_arch="x86_64", binding_os="linux",
                       interface=dict(name=target, version_hash=pub["version"], interface_hash=pin["interface"],
                                      required_contract_hash=pin["contract"]),
                       provider_inputs_hash=hashed("llmlang-dependent-provider-inputs/v1", pub["version"], pub["imports"]))
        return dict(callee_impl_hash=pin["implementation"], required_contract_hash=pin["contract"], binding=binding)

    def edge(caller, target, query=None):
        call = resolve(target)
        context = {k: inputs[k] for k in ("language_version", "language_component_registry_digest")}
        context.update(binding=call["binding"], caller_provided_contract_hash=caller["contract"],
                       callee_provided_contract_hash=call["required_contract_hash"])
        ctx = hashed("llmlang-verification-context/v1", context)
        if query is not None:
            ctx = hashed("llmlang-errno-context/v1", ctx, query)
        row = dict(kind="call_compatibility", caller_impl_hash=caller["implementation"],
                   callee_impl_hash=call["callee_impl_hash"], caller_required_contract_hash=call["required_contract_hash"],
                   verification_context_hash=ctx)
        key = hashed("llmlang-verification-obligation/v1", row)
        assert tables["verification_obligations"][key] == dict(
            kind=row["kind"], callerImplHash=row["caller_impl_hash"], calleeImplHash=call["callee_impl_hash"],
            callerRequiredContractHash=call["required_contract_hash"], verificationContextHash=ctx, obligationHash=key)
        return key

    selected = receipt[name]["selected"]
    approved = scalar.APPROVAL
    rules = {b["entry"]["syscall"]: b for r in approved["contract_rules"].values()
             for b in [r["predicate"]["syscall_boundary"]]}
    expected = set()
    checks = 0
    for role, caller in selected.items():
        op = role.split(".")[1]
        if name == "libc" and op not in OPERATIONS:
            continue
        pin = caller["implementation"]
        fn = tables["functions"][pin]
        ast = fn["semanticBody"]
        assert scalar.old.semantic_identity(fn, ast) == dict(impl_hash=pin, body_hash=fn["bodyHash"])
        if name == "syscalls":
            key = edge(caller, "builtin.syscall")
            expected.add(key)
            raw = report["ordinary_transfers"][pin]
            assert raw["obligation_hash"] == key
            if op in rules:
                proof = raw["correspondence"]
                rule = rules[op]
                assert proof["catalog_digest"] == approved["catalog_digest"]
                assert proof["reviewed_implementation_hash"] == rule["implementation_hash"]
                assert proof["conditional_scalar"]["rule"] == rule["entry"]
                # Replay the precise provider query, including its approved possible effects.
                data = deepcopy(proof)
                query = data.pop("query_hash")
                assert correspondence_hash(data, resolve("builtin.syscall")) == query
                data["conditional_scalar"]["rule"]["effects"] = []
                assert correspondence_hash(data, resolve("builtin.syscall")) != query
                assert proof["conditional_scalar"]["assumptions"] == rule["assumptions"]
                checks += len(scalar.contracts.prove(op, ast, rule["entry"], scalar_only=True))
            continue
        check, = [r for r in report["syscall_checks"]
                    if r["implementation_hash"] == pin and r["kind"] == "public_refinement"]
        adapter = check["errno_adapter"]
        assert check["interface_hash"] == caller["interface"] and check["contract_hash"] == caller["contract"]
        if op in ("dup", "dup3"):
            assert check["descriptor_authority"]["status"] == "UNSUPPORTED"
            assert check["descriptor_authority"]["scalar_query_hash"] == adapter["query_hash"]
        roles = ["builtin.libc_task_errno_slot", "builtin.libc_thread_errno_slot"]
        if op in rules or op in ("close", "lseek"):
            roles.insert(0, "syscalls." + op)
            raw_pin = receipt["syscalls"]["selected"][roles[0]]["implementation"]
            assert adapter["providers"][0] == transfers[raw_pin]["correspondence"]
        assert [call["reference"]["qualified_interface"] for call in ast["body"]["calls"]] == roles
        assert [call["binding"]["interface"]["name"] for call in adapter["calls"]] == roles
        if op in rules:
            assert adapter["providers"][0]["conditional_scalar"]["rule"] == rules[op]["entry"]
            assert adapter["bounds"]["unchanged"] == [[0, rules[op]["entry"]["outcome"]["max_success"]]]
            assert adapter["bounds"]["caller_premises"] == ["exclusive_current_errno_slot", "no_intervening_slot_change"]
        expected.update(edge(caller, role, adapter["query_hash"]) for role in roles)
    actual = {key for key, row in tables["verification_obligations"].items() if row["kind"] == "call_compatibility"
              and row["callerImplHash"] in {v["implementation"] for v in selected.values()}}
    assert actual == expected and len(expected) == (14 if name == "syscalls" else 27)
    print(name, len(expected), "reconstructed call edges", checks, "scalar checks", flush=True)


def refuse_mappings(c, ws, pub, built, receipt):
    selected = receipt["syscalls"]["selected"]
    calls = ["close", "lseek", *scalar.ROLES]
    for role, other in zip(calls, calls[1:] + calls[:1]):
        signature, predicate, body = OPERATIONS[role]
        contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=predicate)])
        source = "{ unsafe " + body + " }"
        fn, *_ = io.linux_function("libc", role, signature, source)
        for i, (before, after) in enumerate([
            ("-4095i64", "-4096i64"), ("raw < 0i64", "raw <= 0i64"),
            ("(-raw)", "raw"), ("*slot=(-raw)", "*slot=1i64"),
            ("-1i", "0i"), ("c_is_null(task)", "!c_is_null(task)"),
        ]):
            assert source.count(before) == 1
            scalar.reject(c, ws, f"{role}-malformed-{i}",
                          [contract, dict(fn, canonical_body=source.replace(before, after))])
        wrong = deepcopy(built["build_inputs"])
        target, = [b for b in wrong["bindings"] if b["impl_hash"] == selected["syscalls." + role]["implementation"]]
        target["impl_hash"] = selected["syscalls." + other]["implementation"]
        catalog.refuse(c, pub, expected_build_inputs=wrong)
    assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]


def stdlib_boundary(c, path, receipt):
    # The combined provider is present but the five scalar and libc adapters
    # are not premises of this independent stdlib selection.
    expected = json.loads(RECEIPT.with_name("implementation-080-descriptor-consumers.json").read_text())["stdlib"]
    pub = c.call("import_package", dict(path=str(path)))
    assert pub["version_hash"] == expected["version"] and pub["imports"] == expected["imports"]
    t = package_tables(c, "stdlib")
    assert catalog.fingerprint(t["verification_obligations"]) == expected["obligations"]
    built = io.build(c, pub, False)
    assert built["verification_status"] == "unchecked"
    bindings = built["build_inputs"]["bindings"]
    assert bindings == expected["bindings"] and not any(b["package_name"] == "libc" for b in bindings)
    reached = {b["impl_hash"] for b in bindings if b["package_name"] == "syscalls"}
    assert reached == {receipt["syscalls"]["selected"]["syscalls." + n]["implementation"]
                       for n in ("stat", "fstat", "read", "write", "close", "lseek", "openat", "fcntl")}
    portable = [b for b in t["bindings"].values() if not b["arch"] and not b["os"]]
    from check_linux_result import PORTABLE
    absent = {b["implHash"] for b in portable} - {r["impl_hash"] for r in bindings}
    assert absent == {pin for _, pin in PORTABLE.values()}
    print(len(portable), "portable stdlib rows,", len(absent), "unselected alternatives", flush=True)
    portable_ids = {b["implHash"] for b in portable}
    external = {row["implementation"] for pkg in ("syscalls", "libc")
                for row in receipt[pkg]["selected"].values()}
    public = {(b["implHash"], t["interfaces"][b["interfaceHash"]]["publicContractHash"])
              for b in t["bindings"].values()}
    calls = [e for e in t["verification_obligations"].values()
             if e["kind"] == "call_compatibility" and e["callerImplHash"] in portable_ids]
    assert not any(e["calleeImplHash"] in external for e in calls)
    print(len(calls), "portable calls,", sum((e["calleeImplHash"], e["callerRequiredContractHash"]) in public
                                           for e in calls), "matching local public contracts", flush=True)


def native(work, built, level):
    uses = "".join(
        f"use restored::{sym} as {role.split('.')[-1]};\n" for role, sym in built["exports"].items()
    )
    src = Path(__file__).with_name("linux_descriptors_witness.rs").read_text()
    exe = io.compile_witness(work, built, level, "descriptors", uses + src)
    cwd = work / level
    cwd.mkdir()
    subprocess.run([exe], cwd=cwd, check=True, timeout=15)
    source = Path(__file__).with_name("linux_approved_scalars_witness.rs").read_text()
    injected = io.compile_witness(work, built, level, "scalar_boundaries", uses + source)
    subprocess.run([injected], cwd=cwd, check=True, timeout=15)
    scalar.injections(work, level, injected)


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
    replay_checked(server, work, store, paths, json.loads(RECEIPT.read_text()))


def replay_checked(server, work, store, paths, receipt, *, fresh=None):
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
            if name == "libc" and fresh is not None:
                fresh(proof, tables)
            if name == "syscalls":
                transfers = proof["ordinary_transfers"]
            if name != "builtin":
                reconcile(name, tables, proof, built["build_inputs"], receipt, transfers)
            print(store, name, len(row["selected"]), "selected", flush=True)
        for previous in [errno.BASE["syscalls"], scalar.PUBLICATIONS["syscalls"]["version"]]:
            imports = pub["imports"] | {"syscalls:native_package": previous}
            catalog.refuse(c, pub, expected_imports=imports)
        refuse_mappings(c, ws, pub, built, receipt)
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
        stdlib_boundary(c, io.clean_git_package(work / "consumer", dict(package_name="stdlib",
                                                                       package_path=GROUP / "stdlib")), receipt)
        print(store, "42 mapping and seven binding refusals, O0 and O3 passed", flush=True)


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
