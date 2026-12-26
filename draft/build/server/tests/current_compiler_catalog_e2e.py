"""Author and replay the current Linux compiler with the shipped unified providers."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess

import bootstrap_current_unified_regenerate as recipe
import bootstrap_owned_linux_row_e2e as owned
from bootstrap_checked_unified_seed_e2e import PROFILE, project_capacity, select_bindings, verify_capacity_output
from bootstrap_current_unified_boundary_e2e import (
    archived_function_rows, check_link_selection, check_source_identities, stored_value, wire_spans,
)
from bootstrap_first_block_validator_leaves_e2e import DEPENDENCIES
from bootstrap_package_entry_e2e import check_members
from bootstrap_stock_launcher_process_e2e import COMPILER, execute, session
from bootstrap_spg_framing_e2e import MAGIC, frames, independent_decoder
from current_framing_catalog_e2e import PROVIDERS, VERSIONS
from current_compiler_guard import check_guard, check_parser, publish_helper
from stage0_kernel_e2e import link_kernel
from unified_first_block_e2e import package_tables
from unified_framing_vector_e2e import vector_sources
from unified_stdlib_byte_sequence_e2e import clean_git_package

CURRENT = PROVIDERS.parents[1] / COMPILER
FIXTURE = Path(__file__).with_name("fixtures") / "compiler_publication.json"


def providers(client, paths):
    assert client.call("inspect_spg", {})["packages"] == []
    graph = {}
    for name in DEPENDENCIES:
        pub = client.call("import_package", {"path": str(paths[name])})
        assert pub["version_hash"] == VERSIONS[name]
        assert pub["imports"] == {p + ":native_package": VERSIONS[p] for p in graph}
        graph[name] = dict(package_name=name, package_path=paths[name],
                           version_hash=pub["version_hash"], imports=pub["imports"])
    return graph


def prepare(server, work):
    with session(server, work / "author") as client:
        graph = providers(client, {n: PROVIDERS / n for n in DEPENDENCIES})
        recipe.publish_base(client, work, graph["builtin"], graph["syscalls"], graph["stdlib"], vector_sources())


def publish(server, tool, intermediates, work):
    """Start from the checked helper. The stock and hosted mains are separate roots."""
    selection = recipe.SELECTED[VERSIONS["stdlib"]]
    for stage in ("validator", "renderer", "frame", "projectors", "helper"):
        saved = json.loads((intermediates / f"{stage}-receipt.json").read_bytes())
        pub = saved["publication"]
        assert pub["package_name"] == COMPILER and pub["version_hash"] == getattr(selection, stage)
        assert pub["imports"] == {"stdlib:native_package": VERSIONS["stdlib"]}
        if stage == "renderer":
            binding = saved["evidence"]["subject"]["source_capacity"]["append"]["binding"]
            assert binding["interface"]["version_hash"] == VERSIONS["stdlib"]
            assert binding["provider_inputs_hash"] == selection.inputs
    helper = json.loads((intermediates / "helper-receipt.json").read_bytes())
    with session(server, work / "parser-state") as client:
        check_parser(client, work)
    with session(server, work / "stock", request_timeout=1800) as client:
        providers(client, {n: PROVIDERS / n for n in DEPENDENCIES})
        restored = client.call("import_package", {"path": helper["archive"]})
        assert restored["version_hash"] == recipe.OPEN_HELPER
        assert restored["imports"] == {"stdlib:native_package": VERSIONS["stdlib"]}
        stock = package_tables(client, COMPILER)
    with session(server, work / "author", request_timeout=1800) as client:
        providers(client, {n: PROVIDERS / n for n in DEPENDENCIES})
        publish_helper(client, stock, VERSIONS["stdlib"])
        links = tuple(VERSIONS[name] for name in ("builtin", "stdlib"))
        publication, main, proof, _ = owned.author_launcher(client, tool, links, True)
        assert proof["subject"]["bootstrap_callable"]["version"] == "bootstrap-callable/v6"
        archive = clean_git_package(work / "git", publication)
        recipe.save(work / "receipt.json", dict(publication=publication, archive=str(archive),
                                                main=main, evidence=proof))
        print("Published", publication["version_hash"], main["implHash"], flush=True)


def digest(data):
    return sha256(data).hexdigest()


def projection(table, members):
    from bootstrap_current_frame_preflight_e2e import RENDERER, RUN_FRAME, VALIDATOR, stock_launcher
    from bootstrap_first_block_validator_leaves_e2e import PROVIDERS as leaves
    from bootstrap_spg_framing_e2e import historical_package
    from bootstrap_stock_launcher_closure_e2e import CALLER, PROJECTORS, REFERENCES
    from unified_bootstrap_token_e2e import DECIMAL
    from unified_first_block_e2e import AUTHENTICATED

    old = {**PROJECTORS, **REFERENCES, **{name: pins[0] for name, pins in leaves.items()},
           "call_operands": CALLER, "read_decimal": DECIMAL, "authenticated_source": AUTHENTICATED,
           "validator": VALIDATOR, "run_frame": RUN_FRAME, "render_reserved": RENDERER,
           "main": stock_launcher()[0]}
    retired = {row["implHash"] for row in json.loads((historical_package(COMPILER) / "functions.json").read_bytes())}
    assert len(old) == len(retired) == 33 and set(old.values()) == retired
    obsolete = retired | {row["implHash"] for row in json.loads(
        (historical_package("bootstrap_scalar_stdio") / "functions.json").read_bytes())}
    for subject in members.values():
        assert not obsolete.intersection(call["callee_impl_hash"] for call in subject["calls"])
    names = {}
    for binding in table["bindings"].values():
        interface = table["interfaces"][binding["interfaceHash"]]
        name = interface["name"].removeprefix(COMPILER + ".")
        assert name not in names
        pin = binding["implHash"]
        row = table["functions"][pin]
        literals = sum(row["canonicalBody"].count(pin) for pin in obsolete)
        names[name] = {"historical_literals": literals, "implementation": pin, "body": row["bodyHash"], "prior": old.get(name),
                       "contract": row["providedContractHash"], "named": digest(row["canonicalBody"].encode())}
    assert len(names) == len(table["functions"]) == 35
    assert not retired.intersection(table["functions"])
    assert names.keys() - old.keys() == {"reserve_output", "convert_reserved_output"}
    return names


def archived_selection(path, version, wire):
    """Select standalone Stage 0 bindings without relying on the MCP build."""
    decode = independent_decoder()

    def rows(name, tags):
        for block in frames((path / (name + ".dump")).read_bytes()):
            raw = decode(MAGIC + block)
            yield tuple(raw[a:b].decode() for a, b in wire_spans(raw, tags))

    interfaces = {pin: (name, contract, sig)
                  for pin, name, contract, sig in rows("interfaces", (2, 3, 4, 5))}
    selected = []
    for current, interface, impl, arch, system in rows("bindings", (2, 3, 4, 6, 7)):
        name, contract, sig = interfaces[interface]
        assert current == version and name.startswith(COMPILER + ".")
        assert sig == wire[impl][0] and (arch, system) == wire[impl][3:5]
        selected.append(dict(interface=name, implementation=impl, required_contract=contract))
    assert len(selected) == len(wire) and {s["implementation"] for s in selected} == wire.keys()
    return dict(entry_point=COMPILER + ".main", bindings=selected)


def bundle_inputs(work, paths, version, imports, wire):
    bundle = work / "bundle"
    dependencies = []
    for name, path in paths.items():
        shutil.copytree(path, bundle / name, ignore=shutil.ignore_patterns(".gitattributes", "README.md"))
        if name != COMPILER:
            pins = {item["package_name"] + ":native_package": item["version_hash"] for item in dependencies}
            dependencies.append(dict(path=name, package_name=name, version_hash=VERSIONS[name], imports=pins))
    owner = dict(path=COMPILER, package_name=COMPILER, version_hash=version, imports=imports)
    index = dict(profile=PROFILE, package=owner, dependencies=dependencies)
    (bundle / "stage0-bundle.pb").write_bytes(stored_value(index))
    selection = archived_selection(paths[COMPILER], version, wire)
    bindings = work / "selection.json"
    recipe.save(bindings, selection)
    return index, bundle, selection, bindings


def process_controls(artifact, work):
    observer = work / "deny.so"
    fault = Path(__file__).with_name("fixtures") / "bootstrap_launcher_reservation_fault.rs"
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--crate-type=cdylib",
                    fault, "-o", observer], check=True, timeout=60)
    execute(artifact, observer, work)


def replay(server, stage0, source, work, authored, store, linker=None):
    paths = {name: clean_git_package(work / name, dict(package_name=name, package_path=path))
             for name, path in {**{n: PROVIDERS / n for n in DEPENDENCIES}, COMPILER: source}.items()}
    expected = None if authored else json.loads(FIXTURE.read_bytes())
    wire = archived_function_rows(paths[COMPILER])
    root = authored["publication"] if authored else expected
    version = root["version_hash"] if authored else root["version"]
    index, bundle, selection, bindings = bundle_inputs(work, paths, version, root["imports"], wire)
    # Revalidating all 35 pinned compiler rows can exceed the small
    # launcher fixture's HTTP deadline on a shared builder.
    with ThreadPoolExecutor(1) as pool, session(server, work / "cold", store, request_timeout=1800) as client:
        emitted = pool.submit(subprocess.run, [stage0, bundle, "--binding-selection", bindings],
                              capture_output=True, timeout=900)
        graph = providers(client, paths)
        pub = client.call("import_package", {"path": str(paths[COMPILER])})
        assert pub["version_hash"] == version
        assert pub["imports"] == {"stdlib:native_package": VERSIONS["stdlib"]}
        graph[COMPILER] = dict(package_name=COMPILER, version_hash=version, imports=pub["imports"])
        tables = {n: package_tables(client, n) for n in graph}
        table = tables[COMPILER]
        check_guard(table)
        print("Restored", version, len(wire), flush=True)
        request = dict(package_name=COMPILER, target="linux-x86_64", optimize=False,
                       expected_version_hash=version, expected_imports=pub["imports"])
        stale = client.call("build_package", {**request, "expected_imports": {
            "stdlib:native_package": recipe.NUMERIC_STDLIB}}, succeeds=False)
        assert stale["code"] == "MissingDependency"
        built = client.call("build_package", request)
        # A cold import and an immediate build must bind the same linked proof,
        # even when the stdlib archive supplied its own append certificate.
        for key in ("ordinary_reserved_renderer", "ordinary_compiler_launcher"):
            assert pub[key] == built[key], key
        recipe.save(work / "build.json", built)
        inputs = built["build_inputs"]
        check_source_identities(table, inputs, wire)
        check_link_selection(inputs, index, tables)
        entry = built["bootstrap_package_entry"]
        assert entry["bundle"] == index
        check_members(table, wire, entry["members"])
        print("Cold build", version, built["verification_status"], len(wire), flush=True)
        active = select_bindings(table["interfaces"], inputs["bindings"], len(wire))
        assert sorted(active["bindings"], key=lambda r: r["interface"]) == sorted(
            selection["bindings"], key=lambda r: r["interface"])
        assert entry["files"] == {
            path.relative_to(bundle).as_posix(): {"bytes": len(data), "sha256": digest(data)}
            for path in bundle.rglob("*") if path.is_file() for data in [path.read_bytes()]
        }
        seed = emitted.result()
        assert seed.returncode == 0 and not seed.stderr, seed.stderr
        assert digest(seed.stdout) == inputs["generated_source_sha256"] == entry["rust_sha256"]
        print("Checked Stage 0", len(seed.stdout), digest(seed.stdout), flush=True)
        compiler = link_kernel(work, seed.stdout, level=0, short_diagnostics=True)
        process_controls(compiler, work)
        results = []
        for artifact in (built["artifact"], compiler):
            for requested, code in ((version, 0), ("0" * 64, 1)):
                run = subprocess.run([artifact, "--check-package", bundle, requested], capture_output=True, timeout=30)
                assert (run.returncode, run.stdout, run.stderr) == (code, b"", b""), run
            emission = subprocess.run([artifact, bundle], capture_output=True, timeout=90)
            assert not emission.returncode and not emission.stderr and emission.stdout, emission.stderr
            results.append(emission.stdout)
        assert results[0] == results[1]
        print("Owned Rust", len(results[0]), digest(results[0]), flush=True)
        capacity = entry["members"][COMPILER + ".capacity"]["implementation"]
        _, item, symbol = project_capacity(compiler, table, capacity, work)
        verify_capacity_output(work / "capacity", item, symbol, 0)
        rows = projection(table, entry["members"])
        main = rows["main"]["implementation"]
        proof = built["ordinary_compiler_launcher"][main]
        assert proof["status"] == "CHECKED_LINKED_RUST"
        if authored:
            for key in ("body_hash", "named_record_digest", "rust_sha256", "calls", "bootstrap_callable",
                        "bootstrap_source_token_profile", "owned_linux_projections"):
                assert proof["subject"][key] == authored["evidence"]["subject"][key], key
        report = dict(version=version, imports=pub["imports"], rows=rows, seed=digest(seed.stdout),
                      emitted=digest(results[0]), status=built["verification_status"],
                      launcher=digest(json.dumps(proof, sort_keys=True).encode()),
                      tables={name: {"rows": len(table[name]), "dump": digest((paths[COMPILER] / (name + ".dump")).read_bytes())}
                              for name in ("functions", "bindings", "verification_obligations", "verification_runs")})
        recipe.save(work / "publication.json", report)
        if expected:
            assert report == expected
    if linker:
        from current_compiler_selfbuild import selfbuild
        selfbuild(linker, work, entry, expected, inputs["bindings"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("phase", choices=("prepare", "publish", "check"))
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--intermediates", type=Path)
    parser.add_argument("--launcher-tool", type=Path)
    parser.add_argument("--stage0", type=Path)
    parser.add_argument("--authored", type=Path)
    parser.add_argument("--store", choices=("file", "sqlite"), default="file")
    parser.add_argument("--self-build-linker", type=Path)
    args = parser.parse_args()
    if args.self_build_linker and (args.phase != "check" or args.authored or args.store != "file"):
        parser.error("self-build requires the maintained File check")
    if not __debug__:
        parser.error("assertions required")
    work = args.work.resolve()
    work.mkdir()
    server = args.server.resolve(strict=True)
    if args.phase == "prepare":
        prepare(server, work)
    elif args.phase == "publish":
        publish(server, args.launcher_tool.resolve(strict=True), args.intermediates.resolve(strict=True), work)
    else:
        authored = json.loads(args.authored.read_bytes()) if args.authored else None
        replay(server, args.stage0.resolve(strict=True), Path(authored["archive"]) if authored else CURRENT,
               work, authored, args.store,
               args.self_build_linker.resolve(strict=True) if args.self_build_linker else None)
