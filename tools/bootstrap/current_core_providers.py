"""Re-author and replay the shipped Linux core graph using ordinary MCP."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

import active_size_closure as active
import check_linux_arithmetic as arithmetic
import check_linux_checked_integer as integers
import check_linux_iterators as iterators
import check_linux_libc_closure as libc
import check_linux_result as result
import check_linux_stdlib_closure as stdlib
from active_linux_metadata_e2e import observe_open
from bootstrap_current_unified_regenerate import OPEN_STDLIB, author_linux_providers, export_catalog, session
from check_linux_raw_write import BASE
from unified_cycle_e2e import verify
from unified_first_block_e2e import package_tables

io, catalog = active.io, active.catalog
SHARED = io.ROOT / "draft/packages/profiles/linux-framing"
CORE = SHARED.parent / "linux-core"
REPORT = io.ROOT / "draft/build/server/tests/fixtures/core_publication.json"
VERSIONS = {
    **BASE,
    "libc": libc.errno.VERSION,
    "stdlib": "fda3e677bb767ab27d9b95501ff9e922da9f118988ad8070e31b64b6d27fa1b2",
}
COUNTS = {"builtin": (4, 4), "syscalls": (9, 9), "libc": (9, 6), "stdlib": (44, 42)}
SOURCES = {n: (SHARED if n in BASE else CORE) / n for n in VERSIONS}


def read(path):
    return json.loads(path.read_bytes())


def save(path, value):
    path.write_text(json.dumps(value, indent=2, sort_keys=True) + "\n")


def regenerate(server, work):
    """Keep the 25-row compiler selection intact while extending its portable providers."""
    base = work / "catalog"
    with session(server, work / "base") as client:
        builtin, calls, streams, _ = author_linux_providers(client, True)
        export_catalog(work, [builtin, calls, streams])
    for name in (*BASE, "stdlib"):
        assert catalog.semantics(base / "packages" / name / "@unified") == catalog.semantics(SHARED / name)
    with session(server, work / "libc") as client:
        pub, details, _ = libc.author(client, base, work)
        save(work / "libc.json", details)
        assert catalog.semantics(pub["package_path"]) == catalog.semantics(CORE / "libc")
    extension = work / "extended"
    with session(server, extension / "author") as client:
        details = stdlib.author(client, base, extension)
        save(extension / "author.json", details)
    path = extension / "catalog/packages/stdlib/@unified"
    assert catalog.semantics(path) == catalog.semantics(CORE / "stdlib")


def observe(name, work, built):
    if name == "syscalls":
        io.observe_lseek(work, built, "O0")
    elif name == "libc":
        libc.witness(work, built)
    elif name == "stdlib":
        observe_open(work, built)
        io.observe_file_seek(work / "seek", 0, built)
        arithmetic.witness(work, name, built, "O0")
        integers.witness(work, built)
        result.observe(work, built, "O0")
        iterators.witness(work, built)
        stdlib.witness(work, built)


def replay(server, paths, work, store, expected=None):
    graph, inputs, reports = {}, {}, {}
    with session(server, work / "cold", store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        for name, path in paths.items():
            pub = client.call("import_package", dict(path=str(path)))
            assert pub["version_hash"] == VERSIONS[name]
            assert pub["imports"] == {n + ":native_package": BASE[n] for n in BASE if n in graph}
            graph[name] = dict(package_name=name, package_path=path, imports=pub["imports"],
                               version_hash=pub["version_hash"])
        for name, item in graph.items():
            print(store, name, flush=True)
            ws = client.call("open_workspace", dict(package_name=name))
            proof = verify(client, ws)["report"]["report"]
            assert proof["status"] == ("ASSUMPTIONS_RECORDED" if name in BASE else "PARTIALLY_VERIFIED")
            if name == "stdlib":
                stdlib.refuse_read_exact(client, ws)
                catalog.refuse(client, item, expected_version_hash=OPEN_STDLIB)
            if name == "libc":
                libc.loans.refusal(client)
            if item["imports"]:
                catalog.refuse(client, item, expected_imports={})
            built = io.build(client, item, False, expected[name] if expected else None)
            row = catalog.check_rows(client, item, built)
            inputs[name] = row["build_inputs"]
            assert not expected or inputs[name] == expected[name]
            assert (len(row["implementations"]), len(row["selected"])) == COUNTS[name]
            for edge in inputs[name]["resolved_dependencies"]:
                dep = graph[edge["library"]]
                assert (edge["version_hash"], edge["imports"]) == (dep["version_hash"], dep["imports"])
            tables = package_tables(client, name)
            save(work / (name + ".json"), dict(row=row, proof=proof, tables=tables))
            observe(name, work, built)
            reports[name] = receipt(name, row, tables, proof)
    return inputs, reports


def receipt(name, row, tables, proof):
    original = io.ROOT / "draft/packages" / name
    labels = {r["interfaceHash"]: r["name"] for r in read(original / "interfaces.json")}
    old = {labels[r["interfaceHash"]]: r["implHash"] for r in read(original / "bindings.json")
           if r["os"] in ("", "linux")}
    residuals = read(io.ROOT / "draft/reports/implementation-080-linux-residuals.json")
    selected = set(row["selected"])
    names = {}
    for link in tables["bindings"].values():
        assert link["versionHash"] == VERSIONS[name]
        role = tables["interfaces"][link["interfaceHash"]]["name"]
        pin = link["implHash"]
        assert pin not in names
        names[pin] = (role, old.get(role, old.get(role.removeprefix("libc."))))
    if name == "libc":
        assert selected == names.keys()
        for label, pin in residuals["libc"]["private"].items():
            names[pin] = (label, libc.decisions.PINS[label])
    assert names.keys() == tables["functions"].keys()
    if name == "stdlib":
        assert {names[p][0] for p in names.keys() - selected} == {"stdlib.push_value", "stdlib.append_bytes"}
        assert {role for role, pin in names.values() if not pin} == {"stdlib.result_ok"}
        trap = stdlib.trap_assumption(proof, row["build_inputs"])
        checks = [c for c in proof["sequence_checks"] if names[c["implementation_hash"]][0] == "stdlib.join"]
        assert {c["kind"] for c in checks} == {"body_conformance", "public_refinement"}
        assert all(c["primitive_assumptions"] == [trap] and c["status"] == "VERIFIED" for c in checks)
    else:
        assert all(pin for role, pin in names.values())
    details = {}
    for pin, (role, previous) in names.items():
        fn = tables["functions"][pin]
        details[pin] = dict(role=role, labeled=previous, body=fn["bodyHash"],
                            contract=fn["providedContractHash"], signature=fn["functionSignatureHash"],
                            scope=[fn["arch"], fn["os"]], selected=pin in selected,
                            named=sha256(fn["canonicalBody"].encode()).hexdigest())
    runs = tables["verification_runs"]
    obligations = tables["verification_obligations"]
    assert all(r["obligationHash"] in obligations for r in runs.values())
    # Preserve solver subjects and primitive identities independently of local tool paths.
    evidence = {key: catalog.fingerprint(value) for key, value in proof.items()
                if value and (key.endswith("_checks") or key.startswith("file_") or key in
                              ("primitive_boundaries", "ordinary_transfers", "checks", "boogie_source_sha256"))}
    return dict(version=row["version_hash"], imports=row["imports"], functions=details, proofs=evidence,
                verification=proof["status"], build=row["verification_status"],
                inputs=catalog.fingerprint(row["build_inputs"]), files=io.archive_files(SOURCES[name]),
                obligations=len(obligations), runs=Counter(r["status"] for r in runs.values()))


def export_shipped(work):
    """Make a clean Git catalog consumable by the existing Linux read_exact controls."""
    reports = read(REPORT)
    packages = [dict(package_name=n, package_path=p, version_hash=VERSIONS[n],
                     imports=reports[n]["imports"]) for n, p in SOURCES.items()]
    export_catalog(work, packages)
    return {name: work / "catalog/packages" / name / "@unified" for name in SOURCES}


def check(server, work):
    paths = export_shipped(work)
    for name, path in paths.items():
        assert io.archive_files(path) == io.archive_files(SOURCES[name])
    inputs, reports = replay(server, paths, work / "file", "file")
    save(work / "receipt.json", reports)
    other, cold = replay(server, paths, work / "sqlite", "sqlite", inputs)
    assert inputs == other and reports == cold
    assert reports == read(REPORT)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--regenerate", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server = args.server.resolve(strict=True)
    work = args.work.resolve()
    work.mkdir()
    if args.regenerate:
        regenerate(server, work / "regenerated")
    check(server, work)
