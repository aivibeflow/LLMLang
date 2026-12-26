"""U149 scoped migration and active Linux publication replay on clean inputs."""
import argparse
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
from tempfile import TemporaryDirectory

import regenerate_linux_io as io

ROOT = io.ROOT
DRAFT = ROOT / "draft"
HISTORICAL = ROOT / "review/2026-12-15-u149-manifest.json"
EVIDENCE = Path(__file__).with_name("darwin_io_0_3_0_evidence.json")
SYSTEM = "4871ea7f8c1947fcce8a5c9845f3cbaf84aeb7a9dbab0d2ce74eff310201f5ad"
DARWIN = "ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7"
SHARED = {"System:shared_library_only": None}
DECLARATIONS = "a50c47e0ec439cd4316583d61b0d3d7ac473b45a19b1b24be834fc3d32ee722c"


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def save(path, obj):
    path.write_text(json.dumps(obj, sort_keys=True, separators=(",", ":")) + "\n", encoding="utf-8")


def check_evidence(provider, evidence):
    # The reviewed record is explicit input. Never extrapolate to another
    # snapshot, ABI, import key or policy, even if the library name matches.
    assert digest(evidence) == "9e887c53dc9141e08c11dc2e1df92ceca538fe566f383ea1932d4105f40a1542"
    document = read(evidence)
    abi, = document["abi_proofs"]
    system, = document["system_linkages"]
    assert abi["source_digest"] == digest(DRAFT / "src/library/c_abi.rs")
    assert system["source_digest"] == digest(DRAFT / "adr/implementation-073-075-migration-inventory.md")
    assert system["import_hash"] == SYSTEM and system["linkage"] == "shared"
    assert read(provider / "package.json") == {
        "name": "darwin_io", "selection": {"version": "0.3.0", "entry_point": None}, "snapshot_id": DARWIN,
    }
    assert read(provider / "imports.json") == [{
        "importHash": SYSTEM,
        "provider": {"abi": abi["abi"], "library": "System", "linkage": "system_library"},
    }]


def inventory():
    assert digest(HISTORICAL) == "9098d3d35212aa9bb66fcf055d684a446b547f92663c22d0fb722d1c673d1084"
    before = read(HISTORICAL)["publications"]
    paths = {n: DRAFT / row["path"] for n, row in before.items()}
    for owner in ("bootstrap_spg_framing", "bootstrap_scalar_stdio", "bootstrap_rust_compiller"):
        if owner in before:
            paths[owner] = DRAFT / "build/server/tests/fixtures" / owner
    paths.update({n: DRAFT / "packages" / n for n in ("darwin_io", "linux_net")})
    pins = {n: read(p / "package.json") for n, p in paths.items()}
    for name, row in before.items():
        assert pins[name]["snapshot_id"] == row["historical_snapshot"]
        assert read(paths[name] / "manifest.json")["dependencies"] == {
            n: v["label"] for n, v in row["historical_dependencies"].items()}
        for n, v in row["historical_dependencies"].items():
            assert (pins[n]["snapshot_id"], pins[n]["selection"]["version"]) == (v["snapshot"], v["label"])
    for n in ("darwin_io", "linux_net"):
        assert not read(paths[n] / "manifest.json")["dependencies"]
    return paths, pins, before


def closure(name, before):
    order = {}
    def visit(n):
        if n not in order:
            for provider in sorted(before.get(n, {}).get("historical_dependencies", {})):
                visit(provider)
            order[n] = None
    visit(name)
    return list(order)


def migrate(binary, state, scope, evidence=None):
    command = [binary, "--state-store", "file", "--state-dir", state, "--migrate-unified-copy",
               "--migration-scope", scope]
    if evidence is not None:
        command.extend(["--migration-evidence", evidence])
    result = subprocess.run(command, capture_output=True, text=True, timeout=300)
    if result.returncode:
        assert result.returncode > 0 and not result.stdout, result
        return {"refusal": result.stderr.strip()}
    return json.loads(result.stdout)


def audit(binary, work, output):
    paths, pins, before = inventory()
    work.mkdir(parents=True, exist_ok=True)
    witness = work / EVIDENCE.name
    shutil.copyfile(EVIDENCE, witness)
    check_evidence(paths["darwin_io"], witness)
    assert len(before) == 18
    baseline = work / "baseline"
    with io.session(binary, baseline, "file", shutdown_timeout=90) as client:
        for name in ("darwin_io", "linux_net", *read(HISTORICAL)["order"]):
            source = paths[name]
            result = client.call("import_package", {"path": str(source)})
            assert result["snapshot_id"] == pins[name]["snapshot_id"] and result["verification_status"] == "unchecked"
            destination = baseline / "packages" / name / result["version"]
            if not destination.exists():
                shutil.copytree(source, destination)
            assert io.archive_files(source) == io.archive_files(destination)

    rows = {}
    for name in ("darwin_io", *before):
        scope = name + "@" + pins[name]["selection"]["version"]
        order = closure(name, before)
        with TemporaryDirectory(dir=work) as temp:
            state = Path(temp) / "offline"
            shutil.copytree(baseline, state)
            evidence = witness if "darwin_io" in order else None
            if name == "darwin_io":
                assert SYSTEM in migrate(binary, state, scope)["refusal"]
                bad = read(witness)
                bad["system_linkages"][0]["import_hash"] = "0" * 64
                save(work / "bad.json", bad)
                assert "absent from the scope" in migrate(binary, state, scope, work / "bad.json")["refusal"]
            result = migrate(binary, state, scope, evidence)
            print(name, result.get("refusal", result.get("converted")), flush=True)
            if "refusal" in result:
                assert io.archive_files(state) == io.archive_files(baseline)
            else:
                assert name in ("builtin", "darwin_io") and result["converted"] == [name]
                archive = state / "packages" / name / "@unified"
                shutil.copytree(archive, output / "migrated" / name)
                mapping = output / "mappings" / (name + ".pb")
                mapping.parent.mkdir(exist_ok=True)
                shutil.copyfile(state / "migration-mapping.pb", mapping)
                result["mapping_sha256"] = digest(mapping)
                for provider in order:
                    label = pins[provider]["selection"]["version"]
                    saved = state / "packages" / provider / label
                    assert io.archive_files(saved) == io.archive_files(paths[provider])
                if name == "darwin_io":
                    assert result["publications"] == {DARWIN: {
                        "package": name, "version_hash": DECLARATIONS, "imports": SHARED}}
            if name in before:
                result["before"] = before[name]["unified_admission"]["status"]
                result["first_refusal"] = before[name]["unified_admission"].get("message")
            result.update(snapshot=pins[name]["snapshot_id"], closure=order,
                          evidence_sha256=digest(evidence) if evidence else None)
            rows[name] = result
    shutil.copyfile(witness, output / EVIDENCE.name)
    return rows


def author(binary, work, store):
    """Re-author the supported Linux graph without importing a historical contract table."""
    import regenerate_linux_catalog as linux
    from unified_stdlib_byte_sequence_e2e import clean_git_package

    recipe, roster = linux.recipe, linux.roster
    first = recipe.first
    review, seek, metadata = map(read, [io.REVIEW, io.LSEEK_REVIEW, io.METADATA_REVIEW])
    graph = {}
    with io.session(binary, work / "author", store, shutdown_timeout=90) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        seed = io.author_builtin(client, review["descriptor_catalog"])
        syscalls, wrappers = io.author_syscalls(client, seed, review, seek, metadata=metadata)
        assert len(io.check_named_syscalls(client, wrappers)) == 9
        io.author_stdio(client, syscalls, review)
        builtin, _, _, _ = first.author_providers(
            client, builtin=seed, stdlib_workspace=first.open_workspace(client, first.STDLIB))
        first.author_stdlib(client)
        _, seek_pin, _ = io.author_file_seek(client, seek)
        stdlib = linux.metadata.author_open(client, builtin, review, metadata, providers_ready=True)
        assert stdlib["version_hash"] == recipe.OPEN_STDLIB
        native = io.build(client, stdlib, False)
        io.check_file_seek_binding(native, stdlib, seek_pin, wrappers["lseek"])
        print(store, "reviewed Linux providers", flush=True)
        hello, _, rules = roster.author_hello(client, stdlib)
        assert len(rules) == 5
        forwards, proofs = linux.stdio.author_forwards(
            client, {**stdlib, "build_inputs": {"O0": native["build_inputs"]}},
            roster.package_tables(client, "stdlib"), linux.stdio.archive_sources())
        framing = roster.author_framing(client, stdlib)
        shipped = linux.simd.original()
        stores, pins = linux.simd.author(client, shipped)
        linux.simd.inspect(client, pins, shipped)
        print(store, "Linux consumers and SIMD stores", flush=True)
        for pub in (builtin, syscalls, stdlib, hello, forwards, framing, stores):
            name = pub["package_name"]
            graph[name] = {k: pub[k] for k in ("package_name", "version_hash", "imports")}
            path = clean_git_package(work / "git" / name, pub)
            assert io.archive_files(path) == io.archive_files(Path(pub["package_path"]))
            graph[name]["package_path"] = path
            graph[name]["inputs"] = io.build(client, pub, False)["build_inputs"]
            print(store, name, pub["version_hash"], flush=True)
    net = linux.network.check_backend(binary, work / "network", store, True, False, "equality", levels=(0,))
    n = linux.network.PACKAGE
    graph[n] = dict(package_name=n, version_hash=net["version_hash"], imports={},
                    package_path=clean_git_package(work / "git" / n,
                                                   dict(package_name=n, package_path=net["archive"])),
                    inputs=net["build_inputs"][0])
    linux.check_selection({n: graph[n] for n in linux.SELECTION})
    return graph, wrappers, {name: row["implementation"] for name, row in proofs.items()}


def compiler_base(binary, work, store, graph):
    """Build only the stock first compiler block against these exact three providers."""
    import regenerate_linux_catalog as linux
    recipe, roster = linux.recipe, linux.roster
    providers = {name: graph[name] for name in ("builtin", "syscalls", "stdlib")}
    with io.session(binary, work / "compiler", store, shutdown_timeout=90) as client:
        roster.restore(client, providers)
        stdlib = providers["stdlib"]
        links = recipe.first.selected_links(providers["builtin"], stdlib)
        pub = recipe.first.author_compiler(client, stdlib, roster.vector_sources(), links, current_renderer=True)
        assert pub["version_hash"] == recipe.OPEN_BASE
        path = io.clean_git_package(work / "git" / roster.COMPILER, pub)
        assert io.archive_files(path) == io.archive_files(Path(pub["package_path"]))
        graph[roster.COMPILER] = {k: pub[k] for k in ("package_name", "version_hash", "imports")}
        graph[roster.COMPILER].update(package_path=path, inputs=io.build(client, pub, False)["build_inputs"])


def catalog(wrappers):
    """Join the reviewed old implementation, comparison and ordinary pins by exact binding."""
    review, seek, metadata = map(read, [io.REVIEW, io.LSEEK_REVIEW, io.METADATA_REVIEW])
    path = DRAFT / "packages/syscalls"
    assert read(path / "package.json")["snapshot_id"] == review["historical_package_snapshot"]
    assert seek["historical"]["snapshot_id"] == review["historical_package_snapshot"]
    version, = read(path / "versions.json")
    signatures = {x["functionSignatureHash"]: x["functionSignatureContent"]
                  for x in read(path / "function_signatures.json")}
    interfaces = {x["interfaceHash"]: x["name"] for x in read(path / "interfaces.json")}
    bindings = {x["implHash"]: x for x in read(path / "bindings.json")}
    rules = {x["predicate"]["syscallBoundary"]["implementationHash"]: x["ruleHash"]
             for x in read(path / "contract_rules.json")}
    selected = {}
    for name, entry in review["descriptors"].items():
        selected[name] = (entry["historical_implementation"], entry["implementation_hash"],
                          review["descriptor_catalog"]["digest"])
    for name, entry in review["transfers"].items():
        selected[name] = (entry["historical"]["implementation_hash"],
                          entry["unified_candidate"]["implementation_hash"], review["proposed_catalog"]["digest"])
    selected["lseek"] = (seek["historical"]["source_implementation"], seek["wrapper"]["comparison"]["impl_hash"],
                         seek["candidate_catalog"]["digest"])
    for name, entry in metadata["wrappers"].items():
        selected[name] = (entry["source_implementation"], entry["comparison"]["impl_hash"], metadata["catalog"]["digest"])
    assert set(wrappers) == set(selected) and len(selected) == 9
    inventory = {}
    for f in read(path / "functions.json"):
        old = f["implHash"]
        binding = bindings.get(old)
        entry = {"signature": f["functionSignatureHash"], "rule": rules[old]}
        if binding is None:
            entry["status"] = "unbound_continuation"
        else:
            assert (binding["versionHash"], binding["arch"], binding["os"]) == (version["versionHash"], "x86_64", "linux")
            name = interfaces[binding["interfaceHash"]].removeprefix("syscalls.")
            entry.update(name=name, interface=binding["interfaceHash"], status="outside_reviewed_set")
            if name in selected:
                pin, comparison, authority = selected[name]
                assert old == pin and wrappers[name]["status"] == "CONDITIONAL"
                assert signatures[entry["signature"]].endswith(" -> AbiResult")
                number, args = (io.OPERANDS | io.METADATA | {"lseek": (8, "fd, offset, whence")})[name]
                assert " ".join(f["canonicalBody"].split()) == f"{{ builtin::syscall({number}, {args}) }}"
                entry.update(status="republished_conditional", comparison=comparison, catalog=authority,
                             ordinary=wrappers[name])
        inventory[old] = entry
    assert len(inventory) == len(rules) == 358 and len(bindings) == len(interfaces) == 355
    assert {v["name"] for v in inventory.values() if "ordinary" in v} == set(wrappers)
    return inventory


def declarations(client, package):
    """Require exact ABI, symbol, prototype, effect contract and selected foreign declaration."""
    from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
    raw = client.call("inspect_spg", {"package_name": "darwin_io", "mode": "raw"})
    tables = raw["tables"]
    check_source_identities(tables, raw["manifest"], archived_function_rows(package))
    old = DRAFT / "packages/darwin_io"
    bodies = {x["functionSignatureHash"]: x for x in read(old / "functions.json")}
    by_impl = {x["implHash"]: x["interfaceHash"] for x in read(old / "bindings.json")}
    apis = {x["interfaceHash"]: x for x in read(old / "interfaces.json")}
    result = {}
    for binding in tables["bindings"].values():
        pin = binding["implHash"]
        row = tables["functions"][pin]
        signature = row["functionSignatureHash"]
        previous = bodies[signature]
        api = tables["interfaces"][binding["interfaceHash"]]
        historical = apis[by_impl[previous["implHash"]]]
        assert api["name"] == historical["name"] and api["publicContractHash"] == historical["publicContractHash"]
        assert api["functionSignatureHash"] == signature and binding["versionHash"] == DECLARATIONS
        assert (row["arch"], row["os"]) == (binding["arch"], binding["os"]) == ("aarch64", "macos")
        assert row["providedContractHash"] == previous["providedContractHash"]
        foreign = previous["canonicalBody"]["foreign"]
        assert foreign["importHash"] == SYSTEM
        assert row["semanticBody"] == {"encoding_version": 1, "foreign": {
            "callingConvention": "C", "library": "System", "type": "shared_library_only", "symbol": foreign["symbol"]}}
        result[previous["implHash"]] = {"signature": signature, "implementation": pin,
                                        "interface": binding["interfaceHash"], "symbol": foreign["symbol"]}
    assert len(result) == len(bodies) == len(tables["functions"]) == len(tables["bindings"]) == 10
    return result


def refuse_stale(client, graph, wrappers):
    from copy import deepcopy
    old, = read(DRAFT / "packages/syscalls/versions.json")
    syscall = graph["syscalls"]
    stdlib = graph["stdlib"]
    inputs = deepcopy(syscall["inputs"])
    entry, = (v for v in catalog(wrappers).items() if v[1].get("name") == "write")
    selected, = (b for b in inputs["bindings"] if b["impl_hash"] == wrappers["write"]["implementation_hash"])
    selected["impl_hash"] = entry[0]
    for name, changed in [
        ("syscalls", {"expected_version_hash": old["versionHash"]}),
        ("syscalls", {"expected_build_inputs": inputs}),
        ("stdlib", {"expected_imports": {**stdlib["imports"], "syscalls:native_package": old["versionHash"]}}),
    ]:
        failed = client.call("build_package", {"package_name": name, "target": "linux-x86_64",
                                               "optimize": False, **changed}, succeeds=False)
        assert failed["code"] == "MissingDependency", failed


def observe(client, work, name, built, forwards, store):
    import regenerate_linux_catalog as linux
    roster = linux.roster
    assert built["verification_status"] == "unchecked"
    work.mkdir()
    if name == "syscalls":
        linux.metadata.observe(work, built)
        io.observe_lseek(work, built, "O0")
    elif name == "stdlib":
        linux.metadata.observe_open(work, built)
        io.observe_file_seek(work / "seek", 0, built)
        io.observe_stderr(work, built, "O0")
        linux.recipe.first.execute_stdlib(work, built, 0)
    elif name == roster.HELLO:
        linux.check_hello(client, {"version_hash": built["version_hash"]}, linux.recipe.leaves.STDLIB, "O0", built)
    elif name == roster.STDIO:
        stdin, stdout = forwards["stdin"], forwards["stdout"]
        for n in ("stdin", "stdout"):
            linux.stdio.observe(work, 0, built, n, forwards[n])
        linux.stdio.observe_read(work, 0, built, forwards["read"], stdin)
        linux.stdio.observe_write_all(work, 0, built, forwards["write_all"], stdin, stdout)
    elif name == roster.FRAMING:
        roster.observe_framing(work, built, 0, store)
    elif name == roster.COMPILER:
        linux.vectors.execute_prefix(work, built, 0)
        linux.recipe.first.execute_authenticated(work, built, 0)


def replay(binary, work, store, authored, darwin, *, native):
    import regenerate_linux_catalog as linux
    from bootstrap_current_dependency_e2e import check_dependencies
    graph, wrappers, proofs = authored
    rows = {}
    with io.session(binary, work / "state", store, shutdown_timeout=90) as client:
        linux.roster.restore(client, graph)
        migrated = client.call("import_package", {"path": str(darwin)})
        assert migrated["verification_status"] == "unchecked"
        assert migrated["version_hash"] == DECLARATIONS and migrated["imports"] == SHARED
        foreign = declarations(client, darwin)
        io.check_named_syscalls(client, wrappers)
        refuse_stale(client, graph, wrappers)
        for name, publication in graph.items():
            def check(artifact, level):
                assert artifact["verification_status"] == "unchecked" and level == 0
                if native:
                    observe(client, work / name, name, artifact, proofs, store)
            row, builds = linux.roster.read_active_package(
                client, name, publication, {"O0": publication["inputs"]}, check, levels=("O0",))
            rows[name] = {**row, "build_inputs": builds}
            print(store, "cold O0", name, len(row["rows"]), flush=True)
        linux.check_native_inputs(rows)
        compiler = linux.roster.COMPILER
        assert rows[compiler]["imports"] == {"stdlib:native_package": linux.recipe.OPEN_STDLIB}
        check_dependencies(rows[compiler]["build_inputs"]["O0"], compiler, graph)
        assert all(row["versioned_named_text"] and row["selected_as_binding"] == ["O0"]
                   for row in rows[compiler]["rows"].values())
        for entry in catalog(wrappers).values():
            if "ordinary" in entry:
                info = entry["ordinary"]
                row = rows["syscalls"]["rows"][info["implementation_hash"]]
                assert info["obligation_hash"] in row["caller_obligations"]
                assert {x["name"] for x in row["interfaces"]} == {"syscalls." + entry["name"]}
    return rows, foreign


def validate_audit(rows):
    # Reject unrelated CLI failures and new successes requiring review. Keep
    # the historical refusal and the new first refusal as separate facts.
    _, _, before = inventory()
    assert set(rows) == set(before) | {"darwin_io"}
    linked = {n for n in before if "darwin_io" in rows[n]["closure"]}
    assert len(linked) == 11
    for name in before:
        record = rows[name]
        if name == "builtin":
            assert record["publications"] == {record["snapshot"]: before[name]["unified_admission"]["publication_inputs"]}
            continue
        expected = record["first_refusal"]
        if name in linked:
            assert expected == f"missing proven system linkage for {SYSTEM}"
            expected = before["syscalls"]["unified_admission"]["message"]
        assert record["refusal"] == "llmlang-server: ValidationFailed: " + expected, record


def compare(first, second):
    assert first[1:] == second[1:]
    assert first[0].keys() == second[0].keys()
    for name, package in first[0].items():
        other = second[0][name]
        for field in ("inputs", "imports", "version_hash"):
            assert package[field] == other[field], (name, field)
        def stable(pub):
            files = io.archive_files(pub["package_path"])
            return {k: v for k, v in files.items() if k not in io.HISTORY_FILES}
        assert stable(package) == stable(other), name


def finish(binary, work, output, first, second):
    import regenerate_linux_catalog as linux
    compare(first, second)
    darwin = io.clean_git_package(work / "darwin", {
        "package_name": "darwin_io", "package_path": output / "migrated/darwin_io"})
    # Each process has its own HTTP daemon, state, native output and
    # witnesses. Exercise both archives in both empty stores at O0.
    with ProcessPoolExecutor(max_workers=4) as pool:
        jobs = [pool.submit(replay, binary, work / f"cold-{origin}-{store}", store,
                            authored, darwin, native=store == origin)
                for origin, authored in (("file", first), ("sqlite", second))
                for store in ("file", "sqlite")]
        exact = jobs[0].result()
        for job in jobs[1:]:
            assert job.result() == exact
    graph, wrappers, _ = first
    linux.check_stores(binary, work, graph["libm"])
    active, foreign = exact
    source = linux.roster.source_roster()
    linux.roster.attach_candidates(source, active)
    assert set(graph) == set(linux.SELECTION) | {linux.roster.COMPILER}
    for n, pub in graph.items():
        shutil.copytree(pub["package_path"], output / "linux" / n)
    save(output / "declarations.json", foreign)
    save(output / "syscalls.json", catalog(wrappers))
    save(output / "linux.json", {"kind": "llmlang-size-closure/v1", "target": "linux-x86_64",
                                "optimization": "O0", "native_artifacts": "unchecked",
                                "server_sha256": digest(binary), "packages": source})
    save_summary(output)


def save_summary(output):
    """Index the full receipts without copying source or native artifacts."""
    linux = read(output / "linux.json")
    packages = linux.pop("packages")
    active = {}
    for name, package in packages.items():
        current = package["current"]
        if current:
            for binding in current["build_inputs"]["O0"]["bindings"]:
                provider = packages[binding["package_name"]]["current"]
                assert binding["impl_hash"] in provider["rows"], binding
            active[name] = {"version_hash": current["version_hash"], "imports": current["imports"],
                            "implementations": len(current["rows"])}
    migration = read(output / "migration.json")
    refusals = {}
    for name, row in migration.items():
        if "refusal" in row:
            refusals.setdefault(row["refusal"], []).append(name)
    summary = {**linux, "kind": "llmlang-size-closure-summary/v1", "active": active,
               "historical_manifest_sha256": digest(HISTORICAL),
               "historical_refusals": refusals,
               "offline_publications": {n: row["publications"] for n, row in migration.items()
                                        if "publications" in row},
               "receipt_sha256": {n: digest(output / n) for n in
                                  ("migration.json", "declarations.json", "syscalls.json", "linux.json")}}
    (output / "summary.json").write_text(json.dumps(summary, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def author_graph(binary, work, store):
    result = author(binary, work, store)
    compiler_base(binary, work, store, result[0])
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--migration-only", action="store_true", help="run only the File offline CLI scopes")
    args = parser.parse_args()
    if not __debug__:
        parser.error("the receipt checks require Python assertions")
    binary = args.server.resolve(strict=True)
    destination = args.output.absolute()
    if destination.exists():
        parser.error("choose a new output directory")
    with TemporaryDirectory(dir=destination.parent, prefix=".size-roster-") as tmp:
        work = Path(tmp)
        output = work / "result"
        rows = audit(binary, work / "migration", output)
        validate_audit(rows)
        save(output / "migration.json", rows)
        if not args.migration_only:
            with ProcessPoolExecutor(max_workers=2) as pool:
                tasks = [pool.submit(author_graph, binary, work / store, store) for store in ("file", "sqlite")]
                first, second = (task.result() for task in tasks)
            finish(binary, work, output, first, second)
        output.rename(destination)


if __name__ == "__main__":
    main()
