"""Regenerate Linux consumers against the combined compiler and File providers via HTTP MCP."""

import argparse
from pathlib import Path
import os
import subprocess
import sys
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))


import active_linux_net_boundary_e2e as network
import active_linux_metadata_e2e as metadata
import bootstrap_current_stdio_preflight_e2e as stdio
import bootstrap_current_unified_regenerate as recipe
import bootstrap_stock_launcher_process_e2e as launcher
import current_linux_publication_roster as roster
import unified_simd_store_e2e as simd
import unified_stdlib_vector_e2e as vectors
from bootstrap_current_dependency_e2e import REACHED, check_hello
from bootstrap_current_unified_boundary_e2e import check_link_selection

# Publication hashes alone do not commit to the imported provider versions.
# Require the exact slots and the distinct (possibly smaller) native closure.
SELECTION = {
    "builtin": ("6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc", 4, ()),
    "syscalls": (recipe.OPEN_SYSCALLS, 9, ("builtin",)),
    "stdlib": (recipe.OPEN_STDLIB, 25, ("builtin", "syscalls")),
    roster.HELLO: ("6b9f2b950f94fc38a9b570094b34597e6576ea654fcddd47f37d586e86a685dc", 1, ("stdlib",)),
    roster.STDIO: ("f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7", 4, ("stdlib",)),
    roster.FRAMING: ("aab26d5b48021f5b6f527a2bcbd2e817d20b7a2ce3bb57255fe133a97d65999c", 8, ("stdlib",)),
    network.PACKAGE: ("e7342b19f2109daf475b70cfa1df718122e7aa7298e2c9f51875179e3d49e091", 2, ()),
    simd.PACKAGE: ("4a4b8fb1f6bb62726da766c8abd4ba73b14d651591dccf3d29a2e4f8ed4d3279", 3, ()),
}


def selection(stdlib):
    if stdlib == recipe.NUMERIC_STDLIB:
        return {**SELECTION, "stdlib": (stdlib, 27, ("builtin", "syscalls"))}
    assert stdlib == recipe.OPEN_STDLIB
    return SELECTION


def check_selection(graph):
    expected = selection(graph["stdlib"]["version_hash"])
    assert graph.keys() == expected.keys()
    for name, (pin, _, providers) in expected.items():
        assert graph[name]["version_hash"] == pin, name
        assert graph[name]["imports"] == {
            provider + ":native_package": expected[provider][0] for provider in providers
        }, name


def check_native_inputs(active):
    reached = {
        **REACHED,
        roster.STDIO: {(roster.STDIO, "stdlib"), ("stdlib", "syscalls"), ("syscalls", "builtin")},
        roster.FRAMING: {(roster.FRAMING, "stdlib"), ("stdlib", "builtin")},
        network.PACKAGE: set(),
        simd.PACKAGE: set(),
    }
    for name, (_, count, _) in selection(active["stdlib"]["version_hash"]).items():
        rows = active[name]["rows"]
        assert len(rows) == count and all(
            row["versioned_named_text"] and row["selected_as_binding"] == ["O0"] for row in rows.values()
        ), name
        build = active[name]["build_inputs"]["O0"]
        actual = build["resolved_dependencies"]
        assert len(actual) == len(reached[name])
        assert {(e["importer"], e["library"]): (e["version_hash"], e["imports"]) for e in actual} == {
            (caller, provider): (active[provider]["version_hash"], active[provider]["imports"])
            for caller, provider in reached[name]
        }, name
        for edge in build["bindings"]:
            assert edge["impl_hash"] in active[edge["package_name"]]["rows"], edge


def consumers(server, catalog, work):
    graph = roster.publication_graph(catalog)
    del graph[roster.COMPILER]
    stdlib = graph["stdlib"]["version_hash"]
    assert stdlib in recipe.SELECTED
    assert graph["syscalls"]["version_hash"] == recipe.OPEN_SYSCALLS
    net = network.check_backend(server, work / "network", "file", True, False, "equality", levels=(0,))
    graph[network.PACKAGE] = dict(
        package_name=network.PACKAGE, version_hash=net["version_hash"], imports={}, package_path=net["archive"]
    )
    with roster.session(server, work / "author", "file", shutdown_timeout=60) as client:
        roster.restore(client, graph)
        provider = graph["stdlib"]
        native = roster.io.build(client, provider, False)
        metadata.observe_open(work, native)
        roster.io.observe_file_seek(work / "seek", 0, native)
        print("Selected public File.open and File.seek", provider["version_hash"], flush=True)
        hello, _, rules = roster.author_hello(client, provider)
        assert len(rules) == 5
        check_hello(client, hello, recipe.leaves.STDLIB, "O0", roster.io.build(client, hello, False))
        print("Ran greeting", hello["version_hash"], flush=True)
        forwards, proofs = stdio.author_forwards(
            client,
            {**provider, "build_inputs": {"O0": native["build_inputs"]}},
            roster.package_tables(client, "stdlib"),
            stdio.archive_sources(),
        )
        artifact = roster.io.build(client, forwards, False)
        stdin, stdout = (proofs[n]["implementation"] for n in ("stdin", "stdout"))
        stdio.observe(work, 0, artifact, "stdin", stdin)
        stdio.observe(work, 0, artifact, "stdout", stdout)
        stdio.observe_read(work, 0, artifact, proofs["read"]["implementation"], stdin)
        stdio.observe_write_all(work, 0, artifact, proofs["write_all"]["implementation"], stdin, stdout)
        print("Ran four stdio forwards", forwards["version_hash"], flush=True)
        framing = roster.author_framing(client, provider)
        roster.observe_framing(work, roster.io.build(client, framing, False), 0, "file")
        print("Ran framing", framing["version_hash"], flush=True)
        for item in (hello, forwards, framing):
            assert item["imports"] == {"stdlib:native_package": stdlib}
            graph[item["package_name"]] = item
        shipped = simd.original()
        stores, pins = simd.author(client, shipped)
        simd.inspect(client, pins, shipped)
        assert not stores["imports"]
        roster.io.build(client, stores, False)
        graph[simd.PACKAGE] = stores
        check_selection(graph)
        recipe.export_catalog(work, graph.values())


def check_stores(server, work, package):
    wrapper, captured, rustc = simd.capture_compiler(work)
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}), roster.session(
        server, work / "stores", "file", shutdown_timeout=60
    ) as client:
        roster.restore(client, {simd.PACKAGE: package})
        built = roster.io.build(client, package, False)
        simd.check_native(work, captured, built, rustc, 0)
        print("Checked 768 SIMD stores", flush=True)


def check(server, catalog, compiler, work):
    # Each Git export carries a content digest. Keep the launcher receipt
    # separate until its exact dependency selection has also been checked.
    replay = roster.read_json(catalog / "replay.json")
    assert replay["schema"] == "llmlang-first-block-regeneration/v1" and replay["target"] == roster.io.TARGET
    graph = {}
    for name, row in replay["publications"].items():
        path = catalog / "packages" / name / "@unified"
        assert roster.io.archive_files(path) == row["archive_files"]
        graph[name] = dict(**row, package_name=name, package_path=path)
    check_selection(graph)
    if compiler is not None:
        receipt = roster.read_json(compiler)
        graph[roster.COMPILER] = {**receipt["publication"], "package_path": Path(receipt["archive"])}
        stdlib = graph["stdlib"]["version_hash"]
        if stdlib == recipe.NUMERIC_STDLIB:
            recipe.check_compiler_receipts(compiler.parent, stdlib)
        assert graph[roster.COMPILER]["version_hash"] == recipe.SELECTED[stdlib].version
        assert graph[roster.COMPILER]["imports"] == {"stdlib:native_package": stdlib}
    check_stores(server, work, graph[simd.PACKAGE])
    source = roster.source_roster()
    active = {}
    with launcher.session(server, work / "cold", "file") as client:
        # JSON keys are sorted, while MCP requires providers before dependents.
        ordered = {n: graph[n] for n in ("builtin", "syscalls", "stdlib")}
        roster.restore(client, {**ordered, **graph})
        for name, package in graph.items():

            def witness(artifact, level):
                if name == roster.COMPILER:
                    observe_compiler(client, graph, receipt, artifact, work)

            active[name], builds = roster.read_active_package(
                client, name, package, witness=witness, levels=("O0",)
            )
            active[name]["build_inputs"] = builds
            print(name, package["version_hash"], len(active[name]["rows"]), flush=True)
    assert active.keys() <= source.keys()
    check_native_inputs(active)
    if compiler is not None:
        rows = active[roster.COMPILER]["rows"]
        assert len(rows) == 35 and all(
            row["versioned_named_text"] and row["selected_as_binding"] == ["O0"] for row in rows.values()
        )
        recipe.export_catalog(work, graph.values())
        for name, item in graph.items():
            assert roster.io.archive_files(
                work / "catalog" / "packages" / name / "@unified"
            ) == roster.io.archive_files(item["package_path"])
    roster.attach_candidates(source, active)
    recipe.save(
        work / "roster.json",
        {"schema": "llmlang-linux-consumers-file-o0/v1", "target": roster.io.TARGET, "packages": source},
    )


def check_renderer_command(executable, graph):
    pin = "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
    args, data = launcher.projection_input("project-emitter", pin)
    _, original, prefix, operands, replacements = vectors.rewrite_fixture(
        vectors.SOURCE_REWRITES["rewrite_renderer"]
    )
    expected = prefix + vectors.rewrite_reference(original, operands, replacements, True)
    assert original in data and len(expected) == 10698
    builtin, stdlib = (graph[name]["version_hash"] for name in ("builtin", "stdlib"))
    for pair, status, output in (
        ((builtin, stdlib), 0, expected),
        ((builtin, recipe.leaves.STDLIB), 1, b""),
        *[((builtin, other), 1, b"") for other in recipe.SELECTED if other != stdlib],
        ((stdlib, builtin), 1, b""),
        ((builtin, stdlib[:-1]), 1, b""),
    ):
        run = subprocess.run([executable, *args, *pair], input=data, capture_output=True, timeout=15)
        assert (run.returncode, run.stdout, run.stderr) == (status, output, b""), (
            pair,
            run.returncode,
            len(run.stdout),
        )


def observe_compiler(client, graph, receipt, artifact, work):
    compiler = graph[roster.COMPILER]
    deps = [graph[name] for name in ("builtin", "syscalls", "stdlib")]
    stdlib = graph["stdlib"]["version_hash"]
    assert compiler["version_hash"] == recipe.SELECTED[stdlib].version
    assert compiler["imports"] == {"stdlib:native_package": stdlib}
    inputs = artifact["build_inputs"]
    check_link_selection(
        inputs,
        {"package": compiler, "dependencies": deps},
        {item["package_name"]: roster.package_tables(client, item["package_name"]) for item in (compiler, *deps)},
    )
    proof = artifact["ordinary_compiler_launcher"][receipt["main"]["implHash"]]
    assert proof == receipt["evidence"] and proof["subject"]["rust_sha256"] == inputs["generated_source_sha256"]
    observer = work / "deny.so"
    subprocess.run(
        [
            os.environ.get("RUSTC", "rustc"),
            "--edition=2021",
            "--crate-type=cdylib",
            Path(launcher.__file__).with_name("fixtures") / "bootstrap_launcher_reservation_fault.rs",
            "-o",
            observer,
        ],
        check=True,
        timeout=60,
    )
    launcher.execute(artifact["artifact"], observer, work)
    check_renderer_command(artifact["artifact"], graph)
    for frame in (True, False):
        traces = work / ("frame-traces" if frame else "launcher-traces")
        traces.mkdir()
        launcher.trace_cleanup(artifact["artifact"], observer, traces, frame=frame)


def check_reserved_launcher(server, catalog, compiler, work):
    """Cold File/O0 replay of the selected compiler and its three providers."""
    replay = roster.read_json(catalog / "replay.json")
    assert replay["schema"] == "llmlang-first-block-regeneration/v1" and replay["target"] == roster.io.TARGET
    rows = replay["publications"]
    stdlib = recipe.RESERVED_STDLIB
    assert rows["stdlib"]["version_hash"] == stdlib
    assert rows[roster.COMPILER]["version_hash"] == recipe.SELECTED[stdlib].base
    recipe.check_compiler_receipts(compiler.parent, stdlib)
    receipt = roster.read_json(compiler)
    graph = {}
    for name in ("builtin", "syscalls", "stdlib"):
        path = catalog / "packages" / name / "@unified"
        assert roster.io.archive_files(path) == rows[name]["archive_files"]
        graph[name] = dict(**rows[name], package_name=name, package_path=path)
    package = graph[roster.COMPILER] = {**receipt["publication"], "package_path": Path(receipt["archive"])}
    with launcher.session(server, work / "cold", "file") as client:
        roster.restore(client, graph)
        def witness(artifact, level):
            observe_compiler(client, graph, receipt, artifact, work)

        active, _ = roster.read_active_package(client, roster.COMPILER, package, witness=witness, levels=("O0",))
        assert len(active["rows"]) == 35 and all(
            row["versioned_named_text"] and row["selected_as_binding"] == ["O0"] for row in active["rows"].values()
        )
        print("Checked 35 compiler rows, launcher, cleanup and renderer", package["version_hash"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("catalog", type=Path)
    parser.add_argument("work", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--reserved-launcher", type=Path, help="check a reserved-base launcher receipt")
    mode.add_argument("--check-consumers", action="store_true")
    mode.add_argument("--check-compiler", type=Path, help="restore the consumer catalog with the launcher receipt")
    args = parser.parse_args()
    if not __debug__:
        parser.error("regeneration requires Python assertions")
    args.work.mkdir()
    paths = args.server.resolve(strict=True), args.catalog.resolve(strict=True)
    if args.reserved_launcher:
        check_reserved_launcher(*paths, args.reserved_launcher.resolve(strict=True), args.work.resolve())
    elif args.check_compiler or args.check_consumers:
        check(*paths, args.check_compiler, args.work.resolve())
    else:
        consumers(*paths, args.work.resolve())
