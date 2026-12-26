"""Compose compatible U149 Linux publications using ordinary unified MCP."""
import argparse
from pathlib import Path

import expand_size_catalog as catalog
import unified_guarded_float_e2e as floating
import unified_libm_f80 as f80
import unified_libm_families_e2e as families
import unified_framing_dispatch_e2e as frames
from unified_libm_lanes import check_lanes
from unified_cycle_e2e import publish, scope

size = catalog.size
io = size.io
linux = catalog.linux
recipe = catalog.recipe


def numerical_plan():
    """Keep portable and lane implementations under libm, without raw instruction authority."""
    source = {row["implHash"] for row in floating.rows("functions")}
    prepared = floating.prepared_plan(False, source, True, True)
    ops, ids, roots, closure, hardware, functions, providers, simd = prepared
    excluded = {key for key, op in functions.items()
                if "asm_" in op["canonical_body"] or "cpu_supports(" in op["canonical_body"]}
    assert len(excluded) == 13 and len(source) == 134 and hardware <= excluded
    assert all((functions[k]["arch"], functions[k]["os"]) == ("x86_64", "linux") for k in excluded)
    keep = closure - excluded
    assert all(edge["calleeImplHash"] in keep for edge in floating.rows("verification_obligations")
               if edge["kind"] == "call_compatibility" and edge["callerImplHash"] in keep)
    functions = {k: v for k, v in functions.items() if k in keep}
    limbs = [op for op in functions.values() if "u128" in op["canonical_body"]]
    assert len(limbs) == 2
    for op in limbs:
        op["canonical_body"] = f80.normalized_root("let odd = true;" in op["canonical_body"])
    bindings = [o for o in ops if o["op"] == "bind" and ids[o["implementation"]["local"]] in keep]
    interfaces = {b["interface"]["local"] for b in bindings}
    exports = [o for o in ops if o["op"] == "put_interface" and o["id"] in interfaces]
    contracts = {o["provided_contract"]["local"] for o in functions.values()}
    contracts.update(o["public_contract"]["local"] for o in exports)
    selected = [o for o in ops if o["op"] == "put_contract" and o["id"] in contracts]
    return selected + exports + bindings, ids, roots - excluded, keep, set(), functions, providers, simd - excluded


def numbers(client, work):
    edited, pins = floating.stage(client, floating.create(client, "libm"), numerical_plan())
    prior = size.read(size.DRAFT / "reports/implementation-073-075-libm-lane-b1ae6e0d.json")["implementations"]
    assert len(pins) == 121 and len(pins.keys() - prior.keys()) == 3
    assert all(prior[k] == pins[k] for k in pins.keys() & prior.keys())
    size.save(work / "staged.json", dict(workspace=scope(edited), pins=pins))
    return verify_numbers(client, work)


def verify_numbers(client, work):
    staged = size.read(work / "staged.json")
    previous = -1
    while True:
        response = client.call("verify_workspace", staged["workspace"])
        result = response["report"]
        report = result["report"]
        checks = report["floating_checks"]
        pending = [c for c in checks if c["status"] != "VERIFIED"]
        count = len(checks) - len(pending)
        print("libm", report["status"], count, len(checks), response["cache_stats"], flush=True)
        if not pending:
            break
        print(str(pending[0])[:340])
        assert report["status"] == "UNKNOWN" and count > previous and all(
            c["status"] == "UNKNOWN" and any(t in c.get("diagnostic", "") for t in ("deadline", "time limit"))
            for c in pending)
        previous = count
    assert result["ok"] and not report["primitive_boundaries"] and not report["no_behavioral_obligations"]
    assert report["status"] == "VERIFIED" and count == 362 and len(report["sequence_checks"]) == 22
    check_lanes(report)
    assert {c["implementation_hash"] for c in checks + report["sequence_checks"]
            if c["kind"] == "body_conformance"} == set(staged["pins"].values())
    pub = client.call("commit_workspace", staged["workspace"])
    assert set(floating.records(client, "libm")) == set(staged["pins"].values())
    size.save(work / "libm.json", dict(publication=pub, floating=count, lanes=len(report["sequence_checks"]),
                                       status=report["status"], pins=staged["pins"]))
    print("libm publication", pub["version_hash"])
    return pub


def framing(client, work, base):
    from framing_contract_pins import PINS
    report = frames.inventory()
    packages, _, inputs = frames.author(client, base / "file/catalog", report, PINS, refusals=True)
    assert report["active_pins"] == PINS and len(PINS) == 55
    assert len(report["verified_contracts"]) == 53 and len(report["verified_calls"]) == 135
    size.save(work / "framing.json", dict(publication=packages[-1], inputs=inputs, report=report))


def launcher(client, work, base):
    catalog_path = base / "file/catalog"
    helper = size.read(base / "launcherfile/helper-receipt.json")
    assert helper["publication"]["version_hash"] == recipe.OPEN_HELPER
    path = base / "launcherfile/helper/checkout" / catalog.compiler
    recipe.leaves.restore(client, catalog_path, size.read(catalog_path / "replay.json"), (path, helper["publication"]))
    publication, main, proof = recipe.author_main(client)
    assert publication["version_hash"] == recipe.OPEN_VERSION
    size.save(work / "launcher.json", dict(publication=publication, main=main, evidence=proof))
    print("launcher", publication["version_hash"], proof["digest"])


def consumers(client, work, base, *, private=False):
    import check_linux_arithmetic as arithmetic
    import check_linux_errno as errno
    import check_linux_loans as loans
    import check_linux_raw_write as raw
    raw.providers(client, base / "file/catalog")
    libc = errno.author(client)
    if private:
        import check_libc_decisions as decisions
        ws = client.call("open_workspace", dict(package_name="libc"))
        staged = decisions.stage(client, ws)
        proof = errno.verify(client, staged)["report"]["report"]
        assert proof["scalar_status"] == "VERIFIED" and len(proof["checks"]) == 3
        libc = io.publish(client, staged)
        assert libc["version_hash"] == errno.VERSION
    plans = loans.refusal(client)
    hello = raw.author(client)
    assert hello["version_hash"] == "22cfe17d1111b2041888d78d5cf8d48344d0ed85889a2b00ebe37c43b52496cc"
    pubs = [libc, hello, *(arithmetic.author(client, name) for name in ("balance_ops", "calculator_ops"))]
    size.save(work / "consumers.json", dict(publications=pubs, refused=plans))


def extended(client, work, base, *, echo=False):
    import check_linux_arithmetic as arithmetic
    import check_linux_result as portable
    import check_linux_checked_integer as checked
    import check_linux_byte_output as byte
    import check_linux_iterators as iterators
    import check_linux_numeric_entries as numeric
    frames.linux_providers(client, base / "file/catalog")
    stages = []
    for author in (lambda: arithmetic.author(client, "stdlib"),
                   lambda: portable.author(client),
                   lambda: portable.portable_operations(client, combined=True),
                   lambda: checked.author(client, True), lambda: byte.author(client, "stdlib", True),
                   lambda: iterators.author(client, True)):
        pub = author()
        stages.append((pub["version_hash"], len(frames.package_tables(client, "stdlib")["functions"])))
        print("stdlib", stages[-1], flush=True)
        if echo and pub["version_hash"] == numeric.BASE:
            import check_linux_echo
            main = check_linux_echo.echo(client, pub)
            assert main["imports"] == {"stdlib:native_package": numeric.BASE}
            size.save(work / "echo.json", dict(stages=stages, publications=[pub, main]))
            return
    assert stages[-2][0] == numeric.BASE and stages[-1][0] == numeric.STD
    helpers = [arithmetic.author(client, name) for name in numeric.ENTRIES]
    entries = [numeric.author(client, name) for name in numeric.ENTRIES]
    size.save(work / "extended.json", dict(stages=stages, publications=[pub, *helpers, *entries]))


def refresh_stdio(server, previous, work):
    """Reissue the two hosted consumer obligations bound to native source evidence."""
    original = catalog.checked_baseline(previous)
    selected = {}
    for name in (*catalog.providers, linux.roster.HELLO, linux.roster.STDIO):
        row = original[name]["current"]
        assert row["version_hash"] == linux.SELECTION[name][0]
        selected[name] = dict(package_name=name, package_path=previous / "linux" / name,
                              version_hash=row["version_hash"], imports=row["imports"])
    with frames.graph_session(server, work / "author", "file") as client:
        linux.roster.restore(client, {name: selected[name] for name in catalog.providers})
        for name in (linux.roster.HELLO, linux.roster.STDIO):
            error = client.call("import_package", {"path": str(selected[name]["package_path"])}, succeeds=False)
            assert error == {"code": "ValidationFailed",
                             "message": "call obligations disagree with the resolved source"}, error
        stdlib = selected["stdlib"]
        hello, _, rules = linux.roster.author_hello(client, stdlib)
        assert len(rules) == 5
        inputs = io.build(client, stdlib, False)["build_inputs"]
        forwards, proofs = linux.stdio.author_forwards(
            client, dict(stdlib, build_inputs={"O0": inputs}),
            linux.roster.package_tables(client, "stdlib"), linux.stdio.archive_sources())
        assert len(proofs) == 4
        for pub in (hello, forwards):
            name = pub["package_name"]
            prior = selected[name]
            assert all(pub[key] == prior[key] for key in ("version_hash", "imports"))
            old = io.archive_files(prior["package_path"])
            new = io.archive_files(Path(pub["package_path"]))
            assert old.keys() == new.keys()
            changed = {k for k in old if old[k] != new[k]}
            assert changed == io.HISTORY_FILES | {"verification_obligations.dump", "verification_obligations.index.pb"}
            print("Reissued", name, pub["version_hash"], catalog.semantics(Path(pub["package_path"])), flush=True)
        recipe.export_catalog(work, [hello, forwards])


def recover(client, work, previous, root, stage0, *, numeric=False, echo=False, refreshed=None):
    import check_linux_arithmetic as arithmetic
    import check_linux_numeric_entries as entries
    import check_linux_raw_write as raw
    import check_linux_errno as errno
    import subprocess

    original = catalog.checked_baseline(previous)
    chosen = catalog.providers[:2] if numeric or echo else (
        *catalog.providers, linux.roster.HELLO, linux.roster.STDIO, linux.roster.NET)
    graph = {}
    for name in chosen:
        path = previous / "linux" / name
        row = original[name]["current"]
        if refreshed and name in (linux.roster.HELLO, linux.roster.STDIO):
            path = refreshed / "packages" / name / "@unified"
            fresh = size.read(refreshed / "replay.json")["publications"][name]
            assert fresh["archive_files"] == io.archive_files(path)
            assert all(fresh[k] == row[k] for k in ("version_hash", "imports"))
        if name in catalog.providers:
            assert catalog.semantics(path) == catalog.BASE_FILES[name]
        pin, count, _ = linux.SELECTION[name]
        assert row["version_hash"] == pin and len(row["rows"]) == count
        graph[name] = dict(package_name=name, package_path=path, version_hash=pin, imports=row["imports"])
    if echo:
        pubs = size.read(root / "echo/echo.json")["publications"]
    elif numeric:
        pubs = size.read(root / "extended/extended.json")["publications"]
    else:
        launch = size.read(root / "launcher/launcher.json")
        frame = size.read(root / "framing/framing.json")
        maths = size.read(root / "numbers/libm.json")
        pubs = [maths["publication"], launch["publication"], frame["publication"],
                *size.read(root / "consumers/consumers.json")["publications"]]
    for pub in pubs:
        name = pub["package_name"]
        assert name not in graph
        path = io.clean_git_package(work / name, pub)
        assert io.archive_files(path) == io.archive_files(Path(pub["package_path"]))
        graph[name] = dict(pub, package_path=path)
    for item in graph.values():
        for slot, version in item["imports"].items():
            owner, kind = slot.split(":")
            assert kind == "native_package" and graph[owner]["version_hash"] == version
    linux.roster.restore(client, graph)
    print("Recovered", list(graph), flush=True)
    result = {}
    for name, item in graph.items():
        print("Checking", name, flush=True)
        expected = frame["inputs"] if name == frames.FRAMING else None
        if name in ("libm", frames.FRAMING, catalog.compiler) or (numeric or echo) and name == "stdlib":
            stale = original[name]["current"]["version_hash"]
            assert stale != item["version_hash"]
            catalog.refuse(client, item, expected_version_hash=stale)
        if name in (frames.FRAMING, catalog.compiler):
            catalog.refuse(client, item, expected_imports={"stdlib:native_package": entries.STD})
        built = (catalog.build_floats(client, item, None) if name == "libm"
                 else io.build(client, item, False, expected))
        assert built["verification_status"] == "unchecked"
        row = catalog.check_rows(client, item, built)
        inputs = row["build_inputs"]
        assert expected is None or inputs == expected
        for edge in inputs["resolved_dependencies"]:
            provider = graph[edge["library"]]
            assert graph[edge["importer"]]["imports"][edge["library"] + ":native_package"] == edge["version_hash"]
            assert (edge["version_hash"], edge["imports"]) == (provider["version_hash"], provider["imports"])
        folder = work / ("native-" + name)
        folder.mkdir()
        if name == "libm":
            assert set(row["implementations"]) == set(maths["pins"].values())
            f80.oracle(built, folder)
            families.small_oracle(built, folder, owner="libm")
        elif name == frames.FRAMING:
            frames.archive(stage0, folder)
            row["cases"] = frames.execute(folder, built["artifact"])
            assert row["cases"] == 41
        elif name == catalog.compiler:
            assert len(row["selected"]) == 35
            for kind, key in (("frame", "ordinary_run_frame"), ("helper", "ordinary_project_helper")):
                (pin, proof), = built[key].items()
                assert pin in row["selected"] and proof["status"] == "CHECKED_LINKED_RUST"
                assert launch["evidence"]["subject"][kind + "_receipt"] == proof["digest"]
            linux.observe_compiler(client, graph, launch, built, folder)
        elif name == raw.NAME:
            raw.execute(built["artifact"])
        elif name in entries.ENTRIES:
            arithmetic.witness(folder, name, built, "O0")
        elif name == "libc":
            assert item["version_hash"] == errno.VERSION
            symbols = built["exports"]
            assert set(symbols) == {"libc." + role for role in [*errno.OPS, "errno_message"]}
            uses = "".join(f"use restored::{sym} as {role.split('.')[-1]};\n" for role, sym in symbols.items())
            source = Path(errno.__file__).with_name("linux_byte_output_witness.rs").read_text()
            source = source.split("#[cfg(not(diagnostic))]")[0].replace("#[cfg(diagnostic)]", "")
            witness = Path(errno.__file__).with_name("linux_errno_witness.rs").read_text()
            code = uses + source.replace("fn main()", "fn bounded_bytes()") + witness
            subprocess.run([io.compile_witness(folder, built, "O0", "errno", code)], check=True, timeout=15)
        elif echo and name == "0002-echo":
            import check_linux_echo
            check_linux_echo.observe(folder, built["artifact"])
        elif numeric and name == "stdlib":
            import check_linux_checked_integer as checked
            import check_linux_result as portable
            checked.witness(folder, built)
            portable.observe(folder, built, "O0")
            arithmetic.witness(folder, name, built, "O0")
            assert set(catalog.GENERIC_PINS.values()) <= set(row["implementations"])
            assert not set(row["selected"]) & {pin for _, pin in portable.PORTABLE.values()}
        elif name in {data[0] for data in entries.ENTRIES.values()}:
            pkg, = [p for p, data in entries.ENTRIES.items() if data[0] == name]
            entries.observe(folder, pkg, built["artifact"])
        print(name, len(row["implementations"]), len(row["selected"]), row["version_hash"], flush=True)
        result[name] = row
        size.save(work / "recovery.json", result)
    return result


def raw_guard(client, work, base):
    """An unchanged syscall ImplHash alone cannot authorize a changed provider."""
    from check_linux_raw_write import BASE, providers
    from unified_libm_lanes import lane_ops
    providers(client, base / "file/catalog")
    workspace = client.call("open_workspace", {"package_name": "builtin"})
    contracts, ops = lane_ops()
    for op in ops:
        if op["op"] == "put_interface":
            op["name"] = op["name"].replace("libm.", "builtin.")
    before = frames.package_tables(client, "builtin")
    trial = io.apply(client, workspace, "additional-lanes", contracts + ops)
    proof = frames.verify(client, trial)
    check_lanes(proof["report"]["report"])
    revised = publish(client, trial)
    current = frames.package_tables(client, "builtin")
    assert BASE["builtin"] != revised["version_hash"]
    assert len(before["functions"]) == 4 and len(current["functions"]) == 15
    for table in ("functions", "interfaces"):
        assert all(current[table][k] == v for k, v in before[table].items())
    old = client.call("open_workspace", {"package_name": "syscalls"})
    refusal = io.apply(client, old, "unreviewed", [
        dict(op="put_import", library="builtin", type="native_package", version=revised["version_hash"])
    ], succeeds=False)
    assert refusal["code"] == "ValidationFailed" and "reviewed primitive publication" in refusal["message"]
    assert client.call("inspect_workspace", {"workspace_id": old["workspace_id"]})["revision"] == old["revision"]
    print("Refused", revised["version_hash"], refusal["message"])
    size.save(work / "refusal.json", dict(original=BASE, changed=revised["version_hash"], failure=refusal))


def summarize(root, server, lane_archive):
    """Count package-scoped implementations separately from selected target bindings."""
    reports = size.DRAFT / "reports"
    seventh = size.read(reports / "seventh-integration.json")
    first = size.read(reports / "implementation-080-active-catalog.json")
    assert (first["linux_compatible"], first["linux_across_profiles"]) == (272, 276)
    assert (sum(seventh["compatible"].values()), sum(seventh["across_profiles"].values())) == (144, 290)
    assert first["linux_counts"]["libm"]["compatible"] == 131 and seventh["compatible"]["libm"] == 3
    assert seventh["profiles"]["floats"]["builtin"]["implementations"] == 131
    evidence = dict(schema="llmlang-u149-composed/v1", server=size.digest(server),
                    target="linux-x86_64", optimization="O0", verification_status="unchecked")
    union = set()
    for profile, expected, stores in (("combined", 13, ["file", "sqlite"]), ("numeric", 7, ["sqlite"]),
                                      ("reserved", 4, ["file"])):
        replay = size.read(root / profile / "recovery.json")
        assert len(replay) == expected
        if profile == "combined":
            assert replay == size.read(root / "file/recovery.json")
        pins = {(n, pin) for n, row in replay.items() for pin in row["implementations"]}
        union.update(pins)
        packages = {}
        for name, row in replay.items():
            inputs = row["build_inputs"]
            assert (inputs["package_name"], inputs["version_hash"], inputs["imports"]) == (
                name, row["version_hash"], row["imports"])
            assert inputs["target"] == evidence["target"] and inputs["optimize"] is False
            assert row["verification_status"] == "unchecked"
            assert row["selected"] == sorted({b["impl_hash"] for b in inputs["bindings"]
                                              if b["package_name"] == name})
            packages[name] = dict(version=row["version_hash"], imports=row["imports"],
                                  implementations=len(row["implementations"]), selected=len(row["selected"]),
                                  implementation_set=catalog.fingerprint(row["implementations"]),
                                  semantic_files=row["semantic_files_sha256"], build_inputs=catalog.fingerprint(inputs))
        evidence[profile] = dict(stores=stores, implementations=len(pins), selected=sum(len(row["selected"]) for row in replay.values()),
                                 packages=packages)
    assert [(evidence[k]["implementations"], evidence[k]["selected"]) for k in (
        "combined", "numeric", "reserved")] == [(271, 262), (66, 63), (49, 47)]
    assert len(union) == 292
    evidence["union"] = len(union)
    combined = size.read(root / "combined/recovery.json")
    lane = size.read(reports / "implementation-073-075-libm-lane-b1ae6e0d.json")
    assert catalog.semantics(lane_archive) == seventh["profiles"]["floats"]["builtin"]["archive"]
    runtime = catalog.runtime_premises(lane, combined["builtin"]["build_inputs"],
                                       linux.roster.archived_function_rows(lane_archive))
    assert runtime == seventh["runtime"]
    route = size.read(root / "route.json")
    prior = size.read(reports / "implementation-073-075-libm-builtin-routing-b0460a2c.json")
    for key in ("approval", "routes", "registry_sha256", "boundaries", "builtin", "libm"):
        assert route[key] == prior[key]
    assert route["approval"] == "PENDING" and not route["linked_receipt"]
    evidence["isolated_hardware"] = dict(runtime=runtime, approval=route["approval"],
        providers=len(route["routes"]), boundaries=sum(map(len, route["boundaries"].values())),
        registry=route["registry_sha256"], routing=catalog.fingerprint(route))
    frame = size.read(root / "framing/framing.json")["report"]
    evidence["framing"] = dict(contracts=len(frame["verified_contracts"]), calls=len(frame["verified_calls"]),
                                status=frame["workspace_status"], cases=combined[frames.FRAMING]["cases"])
    launcher = size.read(root / "launcher/launcher.json")["evidence"]
    evidence["launcher"] = dict(digest=launcher["digest"], **{k: launcher["subject"][k] for k in (
        "rust_sha256", "helper_receipt", "frame_receipt")})
    proof = size.read(root / "numbers/libm.json")
    assert (proof["status"], proof["floating"], proof["lanes"]) == ("VERIFIED", 362, 22)
    assert set(proof["pins"].values()) == set(combined["libm"]["implementations"])
    evidence["numerical"] = {k: proof[k] for k in ("pins", "floating", "lanes", "status")}
    evidence["stdlib_stages"] = size.read(root / "extended/extended.json")["stages"]
    evidence["raw_guard"] = size.read(root / "raw_guard/refusal.json")
    evidence["foreign_loans"] = {k: r["query_hash"] for k, r in
                                 size.read(root / "consumers/consumers.json")["refused"].items()}
    reuse = size.read(root / "reuse.json")
    evidence["repin"] = {k: reuse[k]["cache_stats"] for k in ("after", "warm", "cold")}
    size.save(root / "summary.json", evidence)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("action")
    parser.add_argument("--store", default="file", choices=("file", "sqlite"))
    parser.add_argument("--base", type=Path)
    parser.add_argument("--previous", type=Path)
    parser.add_argument("--stage0", type=Path)
    parser.add_argument("--lane-archive", type=Path)
    parser.add_argument("--refreshed", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("receipt checks require assertions")
    work = args.work.absolute()
    if args.action == "summary":
        return summarize(work, args.server, args.lane_archive)
    work.mkdir(exist_ok=True)
    if args.action == "refresh_stdio":
        return refresh_stdio(args.server.resolve(), args.previous.resolve(), work)
    with frames.graph_session(args.server.resolve(), work / "state", args.store) as client:
        if args.action in ("numbers", "resume"):
            return (numbers if args.action == "numbers" else verify_numbers)(client, work)
        if args.action == "echo":
            return extended(client, work, args.base.resolve(), echo=True)
        if args.action in ("recover", "numeric", "reserved"):
            return recover(client, work, args.previous.resolve(), work.parent, args.stage0,
                           numeric=args.action == "numeric", echo=args.action == "reserved", refreshed=args.refreshed)
        if args.action == "private_consumers":
            return consumers(client, work, args.base.resolve(), private=True)
        actions = (framing, launcher, consumers, extended, raw_guard)
        return {fn.__name__: fn for fn in actions}[args.action](client, work, args.base.resolve())


if __name__ == "__main__":
    main()
