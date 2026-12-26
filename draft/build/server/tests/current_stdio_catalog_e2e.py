"""Re-author the Linux stdio forwards and replay their Git publication over ordinary MCP."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

import bootstrap_current_stdio_preflight_e2e as stdio
import bootstrap_projected_host_stdio_e2e as host
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from current_framing_catalog_e2e import PROVIDERS, VERSIONS, clean_git_package, graph_session
from unified_first_block_e2e import package_tables

CURRENT = PROVIDERS.parents[1] / stdio.OWNER
VERSION = "f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7"
RECEIPT = Path(__file__).with_name("fixtures") / "stdio_proofs.json"


def check_host(directory, built, tables, receipt, level):
    # The archived projector contains literal v14 symbols. Its typed adapter
    # must use the four current exports, including the outer error channel.
    types = {row["canonicalDeclaration"]["name"]: pin for pin, row in tables["structures"].items()}
    symbols = host.typed_symbol_selection(receipt, built)
    adapter = host.typed_adapter(symbols, types["stdlib.File"], types["stdlib.TransferError"])
    _, _, active, comparison = host.frame_sources((host.COMPILER / "functions.json").read_bytes())
    source = "\n".join([adapter, active, comparison, host.FIXTURE.read_text()])
    rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
    assert rustc
    return host.observe(host.compile_driver(rustc, directory, built, source, level))


def replay(server, work, stage=None):
    paths = {name: clean_git_package(work / name, dict(package_name=name, package_path=path))
             for name, path in [(n, PROVIDERS / n) for n in ("builtin", "syscalls", "stdlib")]
             + [(stdio.OWNER, CURRENT)]}
    receipt = json.loads(RECEIPT.read_bytes())
    path = paths[stdio.OWNER]
    assert sha256((path / "verification_runs.dump").read_bytes()).hexdigest() == (
        "f8261cb6362599fd9ed78cbe1677d01c2fce420977ed193d4baee75e4eff2b61")
    wire = archived_function_rows(path)
    assert len(wire) == 4 and set(wire) == {item["implementation"] for item in receipt.values()}

    def dependencies(client):
        assert client.call("inspect_spg", {})["packages"] == []
        for name, deps in (("builtin", ()), ("syscalls", ("builtin",)), ("stdlib", ("builtin", "syscalls"))):
            pub = client.call("import_package", {"path": str(paths[name])})
            assert pub["version_hash"] == VERSIONS[name]
            assert pub["imports"] == {dep + ":native_package": VERSIONS[dep] for dep in deps}
        return pub

    def author():
        with graph_session(server, work / "author", "file") as client:
            pub = dependencies(client)
            native = client.call("build_package", dict(package_name="stdlib", target="linux-x86_64",
                                 optimize=False, expected_version_hash=pub["version_hash"]))
            pub["build_inputs"] = {"O0": native["build_inputs"]}
            package, proofs = stdio.author_forwards(client, pub, package_tables(client, "stdlib"),
                                                     stdio.archive_sources())
            assert package["version_hash"] == VERSION
            generated = Path(package["package_path"])
            if stage is not None:
                # Only the two acquisitions and write_all consume the changed
                # provider queries. Preserve read and its two historical runs.
                assert proofs.keys() == receipt.keys()
                for name, item in proofs.items():
                    assert item.keys() == receipt[name].keys()
                    query = "write_query_hash" if name == "write_all" else "ownership_query_hash"
                    for key in item:
                        if name != "read" and key in (query, "assembly_query_hash"):
                            continue
                        assert item[key] == receipt[name][key], (name, key)
                for suffix in ("dump", "index.pb"):
                    filename = "verification_obligations." + suffix
                    shutil.copyfile(generated / filename, path / filename)
                receipt.update(proofs)
            assert proofs == receipt
            # Run IDs and check times belong to each verification. Never transplant them.
            for file in generated.iterdir():
                if file.name not in ("verification_runs.dump", "verification_runs.index.pb"):
                    assert file.read_bytes() == (path / file.name).read_bytes(), file
            print("Re-authored all four forwards and checked proof inputs", flush=True)

    def restore(store):
        directory = work / store
        directory.mkdir()
        with graph_session(server, directory / "state", store) as client:
            dependencies(client)
            package = client.call("import_package", {"path": str(path)})
            assert package["version_hash"] == VERSION
            assert package["imports"] == {"stdlib:native_package": VERSIONS["stdlib"]}
            tables = package_tables(client, stdio.OWNER)
            pins = {name: item["implementation"] for name, item in receipt.items()}
            assert set(tables["functions"]) == set(wire)
            for table in ("verification_obligations", "verification_runs"):
                stdio.stored_frames(path, table, tables[table])
            host.reject_stale_import(client)
            builds = []
            for level in (0, 3):
                built = stdio.build_input(client, package, level)
                inputs = built["build_inputs"]
                check_source_identities(tables, inputs, wire)
                assert {item["impl_hash"] for item in inputs["bindings"]
                        if item["package_name"] == stdio.OWNER} == set(wire)
                for name in ("stdin", "stdout"):
                    stdio.observe(directory, level, built, name, pins[name])
                stdio.observe_read(directory, level, built, pins["read"], pins["stdin"])
                stdio.observe_write_all(directory, level, built, pins["write_all"], pins["stdin"], pins["stdout"])
                assert built["verification_status"] == "unchecked"
                assert inputs["generated_source_sha256"] == "b5839f792eb98b0abc75d07e1966813205ead778bc509613f404ab1ccd367914"
                builds.append((inputs, check_host(directory, built, tables, receipt, level)))
                print(store, level, built["verification_status"], inputs["generated_source_sha256"], flush=True)
            return tables, builds

    with ThreadPoolExecutor(max_workers=3) as pool:
        if stage is None:
            regenerated = pool.submit(author)
        else:
            # Both restores must see the same complete private publication.
            author()
        file, sqlite = pool.map(restore, ("file", "sqlite"))
        if stage is None:
            regenerated.result()
    assert file == sqlite
    with graph_session(server, work / "negative", "file") as client:
        dependencies(client)
        for name, proof in receipt.items():
            controls = work / name
            controls.mkdir()
            stdio.reject_changed_forward_obligation(client, controls, path, file[0], proof["implementation"])
        print("Refused missing and stale obligations for all four exports", flush=True)

    if stage is not None:
        stage.mkdir()
        for suffix in ("dump", "index.pb"):
            filename = "verification_obligations." + suffix
            shutil.copyfile(path / filename, stage / filename)
        (stage / RECEIPT.name).write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--stage-receipts", type=Path, help="write verified stdio receipts to a new directory")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    with TemporaryDirectory() as directory:
        replay(args.server.resolve(strict=True), Path(directory), args.stage_receipts)
