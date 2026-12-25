"""Record exact cold Linux build coverage against the maintained package roster."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from bootstrap_current_dependency_e2e import (
    COMPILER, HELLO, STORES, author_hello, check_process_rules, publication_graph, restore,
)
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from bootstrap_current_unified_regenerate import io
from mcp_e2e import DRAFT, scope
from unified_duplicates_e2e import session
from unified_first_block_e2e import (
    author_framing_decimal, author_framing_utf8, check_search, execute_framing, execute_framing_decimal,
    execute_framing_utf8, framing_utf8_oracle, package_tables,
)
from unified_framing_vector_e2e import FRAMING, author_callers, header_cases, vector_sources
from unified_stdlib_byte_sequence_e2e import clean_git_package

STDIO = "bootstrap_scalar_stdio"
NET = "linux_net"


def read_json(path):
    return json.loads(path.read_bytes())


def by_identity(rows, key):
    indexed = {row[key]: row for row in rows}
    assert len(rows) == len(indexed), key
    return indexed


def source_roster():
    """Inventory every checked-in package and exact function, including deferred scopes."""
    result = {}
    coverage = read_json(Path(__file__).with_name("fixtures") / "package_equivalence_snapshot.json")
    history = {(row["package"], row["impl_hash"]): row["status"] for row in coverage["rows"]}
    for category in ("packages", "examples"):
        for root in sorted((DRAFT / category).iterdir()):
            if not (root / "manifest.json").is_file():
                continue
            declaration = read_json(root / "package.json")
            name = declaration["name"]
            version, = (row for row in read_json(root / "versions.json")
                        if row["version"] == declaration["selection"]["version"])
            manifest = read_json(root / "manifest.json")
            functions = by_identity(read_json(root / "functions.json"), "implHash")
            interfaces = by_identity(read_json(root / "interfaces.json"), "interfaceHash")
            bindings = read_json(root / "bindings.json")
            assert all(row["implHash"] in functions and row["interfaceHash"] in interfaces for row in bindings)
            rows = {}
            for pin, function in sorted(functions.items()):
                selected = [binding for binding in bindings
                            if binding["versionHash"] == version["versionHash"] and binding["implHash"] == pin]
                rows[pin] = {
                    "scope": [function["arch"], function["os"]],
                    "signature": function["functionSignatureHash"],
                    "contract": function["providedContractHash"],
                    "interfaces": [{
                        "name": interfaces[edge["interfaceHash"]]["name"],
                        "contract": interfaces[edge["interfaceHash"]]["publicContractHash"],
                        "scope": [edge["arch"], edge["os"]],
                    } for edge in selected],
                    "historical_comparison": history.pop((f"{category}/{root.name}", pin)),
                }
            assert name not in result
            result[name] = {"declared_dependencies": manifest["dependencies"], "historical_rows": rows}
    assert not history, history
    return result


def active_graph(args, catalog, compiler_receipt):
    published = publication_graph(catalog)
    compiler = read_json(compiler_receipt)
    published[COMPILER] = {**compiler["publication"], "package_path": Path(compiler["archive"])}
    assert published[COMPILER]["imports"] == {"stdlib:native_package": published["stdlib"]["version_hash"]}
    forward = read_json(args.stdio / "replay.json")
    forward_path = args.stdio / "packages" / STDIO
    assert io.archive_files(forward_path) == forward["archive_files"]["file"]
    assert forward["publication"]["imports"] == published[COMPILER]["imports"]
    published[STDIO] = {"package_name": STDIO, **forward["publication"], "package_path": forward_path}
    assert forward["schema"] == "llmlang-bootstrap-stdio-forward-regeneration/v1"
    network = read_json(args.linux_net / "replay.json")
    net_path = args.linux_net / "packages" / NET
    assert network["schema"] == "llmlang-linux-net-regeneration/v1" and network["ports_checked_per_build"] == 65536
    assert io.archive_files(net_path) == network["archive_files"]
    published[NET] = {"package_name": NET, "version_hash": network["version_hash"],
                      "imports": {}, "package_path": net_path, "build_inputs": network["build_inputs"]}
    return published


def observe_framing(work, artifact, level, store):
    cases, _ = header_cases()
    catalog = "".join(sorted(
        row["functionSignatureHash"] for row in read_json(DRAFT / "packages" / COMPILER / "function_signatures.json")
    ))
    execute_framing(work, artifact, level, cases)
    execute_framing_decimal(work, artifact, level)
    execute_framing_utf8(work, artifact, level, framing_utf8_oracle(work))
    check_search(work, artifact, level, store, catalog)


def read_active_package(client, name, publication, expected=None, witness=None, *, levels=("O0", "O3")):
    tables = package_tables(client, name)
    ast_only = set()
    archived = archived_function_rows(publication["package_path"], ast_only=ast_only)
    assert not ast_only.intersection(archived)
    assert tables["functions"].keys() == archived.keys() | ast_only
    rows = {}
    builds = {}
    for level in levels:
        recorded = publication.get("build_inputs")
        stored = None
        if expected is not None:
            stored = expected[level]
        elif recorded is not None:
            stored = recorded[level[1:]]
        artifact = io.build(client, publication, level == "O3", stored)
        if witness is not None:
            witness(artifact, int(level[1:]))
        build = artifact["build_inputs"]
        assert stored is None or build == stored
        builds[level] = build
        selected = {row["impl_hash"] for row in build["bindings"] if row["package_name"] == name}
        named = {pin: tables["functions"][pin] for pin in archived}
        check_source_identities({**tables, "functions": named}, build, archived)
        for pin, row in tables["functions"].items():
            evidence = rows.setdefault(pin, {
                "scope": [row["arch"], row["os"]],
                "signature": row["functionSignatureHash"],
                "body_hash": row["bodyHash"],
                "contract": row["providedContractHash"],
                "versioned_named_text": pin in archived,
                "interfaces": [
                    {"name": tables["interfaces"][binding["interfaceHash"]]["name"],
                     "contract": tables["interfaces"][binding["interfaceHash"]]["publicContractHash"],
                     "scope": [binding["arch"], binding["os"]]}
                    for binding in tables["bindings"].values() if binding["implHash"] == pin
                ],
                "caller_obligations": sorted(
                    obligation["obligationHash"] for obligation in tables["verification_obligations"].values()
                    if obligation.get("callerImplHash") == pin
                ),
                "selected_as_binding": [],
            })
            if pin in selected:
                evidence["selected_as_binding"].append(level)
    return {"version_hash": publication["version_hash"], "imports": publication["imports"], "rows": rows}, builds


def author_framing(client, provider):
    stdlib = package_tables(client, "stdlib")
    specs = vector_sources()
    pins = {}
    for name, original, _, _, _ in specs:
        interface, = (row["interfaceHash"] for row in stdlib["interfaces"].values()
                      if row["name"] == f"stdlib.{name}")
        candidates = [row for row in stdlib["bindings"].values()
                      if row["interfaceHash"] == interface and row["arch"] in ("", "x86_64")
                      and row["os"] in ("", "linux")]
        specificity = max(bool(row["arch"]) + bool(row["os"]) for row in candidates)
        pins[name], = (row["implHash"] for row in candidates
                       if bool(row["arch"]) + bool(row["os"]) == specificity)
        row = stdlib["functions"][pins[name]]
        assert all(row[key] == original[key] for key in ("functionSignatureHash", "providedContractHash"))
    author_callers(client, provider, specs, pins, check_digest_boundary=False)
    author_framing_decimal(client)
    return author_framing_utf8(client)


def replay(args, workspace, catalog, compiler_receipt, store):
    graph = active_graph(args, catalog, compiler_receipt)
    with TemporaryDirectory(dir=workspace, prefix="author-") as directory, \
            session(args.server, Path(directory) / "state", store, shutdown_timeout=60) as client:
        restore(client, graph)
        hello, _, process_cases = author_hello(client, graph["stdlib"])
        graph[HELLO] = {**hello, "package_path": clean_git_package(workspace / "hello", hello)}
        framing = author_framing(client, graph["stdlib"])
        graph[FRAMING] = {**framing, "package_path": clean_git_package(workspace / "framing", framing)}
        authored = {name: read_active_package(client, name, publication) for name, publication in graph.items()}
    with TemporaryDirectory(dir=workspace, prefix="cold-") as directory, \
            session(args.server, Path(directory) / "state", store, shutdown_timeout=60) as client:
        restore(client, graph)
        for name, publication in graph.items():
            witness = None
            if name == FRAMING:
                def witness(artifact, level):
                    observe_framing(workspace, artifact, level, store)
            assert read_active_package(client, name, publication, authored[name][1], witness) == authored[name], name
        hello_workspace = client.call("open_workspace", {"package_name": HELLO})
        observed = client.call("verify_workspace", {**scope(hello_workspace), "run_process_cases": True})
        check_process_rules(observed["report"], process_cases)
    print(f"{store}: cold O0/O3 {len(graph)}-publication inventory reproduced", flush=True)
    return {name: evidence for name, (evidence, _) in authored.items()}


def attach_candidates(source, active):
    """Keep qualified-name correspondence separate from established semantic equivalence."""
    for package, entry in source.items():
        current = active.get(package)
        entry["current"] = current
        by_name = {}
        if current:
            for pin, row in current["rows"].items():
                for interface in row["interfaces"]:
                    by_name.setdefault(interface["name"], set()).add(pin)
        for row in entry["historical_rows"].values():
            row["current_interface_candidates"] = sorted({
                pin for interface in row["interfaces"] for pin in by_name.get(interface["name"], ())
                if current["rows"][pin]["scope"][0] in ("", "x86_64")
                and current["rows"][pin]["scope"][1] in ("", "linux")
                and row["scope"][1] in ("", "linux")
            })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "file_catalog", "sqlite_catalog", "file_compiler", "sqlite_compiler",
                 "stdio", "linux_net", "output"):
        parser.add_argument(name, type=Path)
    if not __debug__:
        parser.error("replay requires Python assertions")
    args = parser.parse_args()
    roster = source_roster()
    results = []
    inputs = ((args.file_catalog, args.file_compiler), (args.sqlite_catalog, args.sqlite_compiler))
    for store, (catalog, compiler_receipt) in zip(STORES, inputs, strict=True):
        with TemporaryDirectory(dir=args.output.parent, prefix=f"current-roster-{store}-") as work:
            results.append(replay(args, Path(work), catalog, compiler_receipt, store))
    first, second = results
    assert first == second
    assert first.keys() <= roster.keys()
    attach_candidates(roster, first)
    args.output.write_text(json.dumps({
        "schema": "llmlang-current-linux-publication-roster/v1",
        "target": io.TARGET, "packages": roster,
    }, sort_keys=True, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
