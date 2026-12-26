"""Regenerate the selected Linux unified compiler publication through ordinary MCP.

Run base from the Git source checkout, generate the guarded renderer source
against its catalog with the existing Rust test, then run compiler.
"""

import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import shutil
import sys

import bootstrap_first_block_validator_leaves_e2e as leaves
import bootstrap_ordinary_validator_boundary_e2e as validator
import bootstrap_reserved_renderer_e2e as renderer
import bootstrap_stock_launcher_closure_e2e as projectors
from bootstrap_stock_launcher_process_e2e import COMPILER, author_helper, author_main, session
import unified_first_block_e2e as first
from unified_cycle_e2e import publish
from unified_stdlib_byte_sequence_e2e import clean_git_package

sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "tools"))
from bootstrap import regenerate_linux_io as io

OPEN_FRAME = "db34376851fbc1671ca6a4ed3d3e364b7cf96b914c695f858c10d5420d8da7cf"
OPEN_PROJECTORS = "e13c3823ab7ed786c16d822c573162dfa4f087417a97c63daba81628e91ecbcf"
OPEN_HELPER = "a1d7a5dbc480b708e457d1e2fda79fc4eea73f8376469fd7c149321294902aef"
OPEN_RENDERER = "634743b93279d008634c38d30508e939bc562474934e075f144ebcff41c671c2"
OPEN_INPUTS = "fd789f91b7e8f37ce589cd3778f971edbdef96ae3c48d2f1ab46bb10ab125889"
OPEN_BASE = "541f84604c3b8b59224e12db9caf9afd6948a46c0d0fcc87f44a651bcb188eb7"
OPEN_COMPONENT = "083256beb7654935640eb386a41c9315ac05cfe9d6b87db5a147ea87fa7d0631"
OPEN_VALIDATOR = "be0c6c5b00fa5fada7ee03823c97af5180e33830ecf27b3ee6de15e456d4c633"
OPEN_VERSION = "2ef59756066084b94e0c534c9cb961df8762e9b61eb4b03215f57f47e8c3ed49"
OPEN_STDLIB = "8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918"
OPEN_SYSCALLS = "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d"
VERSION = "7ba1fd1f0be18106aa61b89c90880e818ee616fc4cd15082137dde7f9f5364c5"


@dataclass(frozen=True)
class Selection:
    base: str
    component: str
    validator: str
    renderer: str
    inputs: str
    frame: str
    projectors: str
    helper: str
    version: str


RESERVED_STDLIB = "dabed8955d13840a7f6db0cbdd4929b6554ca43ad03da80134588afb1f946944"
NUMERIC_STDLIB = "5d7ae928a4221368b15f96b8042eef5c481bbb2bc42ae2d4cc6bf6b7fac8a9aa"
SELECTED = {
    RESERVED_STDLIB: Selection(
        "30eac11474f98a6e6bf3268db7fc0f175bd5b98cfd4a92344e7c1eb9fe785c71",
        "9096570dbc82b1059f6d2005325e3b1e5d25773dfd251978bc8298460eca8039",
        "d911096b77406049ce73068243f627431d47f0bc5cbad2afb5ef5be2271bab29",
        "7cc90bd1aaada808f9521ed743678d4ec0057f49fed0488fbb763cde81153ec6",
        "4e6d231b2840d0f03ead27ecb4a2dba02ce3d09f206d4c42caccedf221601772",
        "f76732e99972bcf31d5d45b9b887972e78dee54f74ad9f7778ba0c7bd98a7c25",
        "97de0d525c0ba6c6b9e8cd367f40326703758413a6cc332feabce050452f4707",
        "0feb2241b5cd48dfc1eb22507574e9fe46a7a00ea350903f1d1a7f55fc6116cc",
        "373738701508a36848448fb6740bb16433b0c0ca1aa3f6d6115309bff796c517",
    ),
    OPEN_STDLIB: Selection(OPEN_BASE, OPEN_COMPONENT, OPEN_VALIDATOR, OPEN_RENDERER, OPEN_INPUTS,
                           OPEN_FRAME, OPEN_PROJECTORS, OPEN_HELPER, OPEN_VERSION),
    NUMERIC_STDLIB: Selection(
        "8c41180138d21186d667f1e30ace8f0a09df9ffa51cfa1389c1bfcc12beb742a",
        "ba4ec880a1b168e213d31aa354d489eba6665be008bcd793cec7a21daf288b64",
        "2df4ca6d030a0b293cf925fce1511ecbbb3a670fd9f16ac089a2f022c50c1cfc",
        "27c5a7baf1f354af17718cf7646b4e1485ced7a6f04b69dd8c80c6dfa06d798d",
        "0dcd17f8c4f784753c1cd41fd2d8b5e97f344eaa06b48e47af4ee01b34fd0f4d",
        "cfd998bc3bbe2539898b56c2ad78f12cc5cf8729f1180dfc769d0d00fbeb0457",
        "a28213d82b1a06ba33a759f4da69b40855f91fc94ce83bd0ca4dc732b1cdf6eb",
        "e9daa37cb7bf4174250af2273e88d51616fad7018aa454498cb24ef4de53e1b5",
        "2f6eb5424d525c91e264a6bd3a6a562bcef086f04d1fd019167ac82bd6f3e59d",
    ),
}


def save(path, data):
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")


def export_catalog(work, packages):
    publications = {}
    for package in packages:
        name = package["package_name"]
        archive = clean_git_package(work / f"git-{name}", package)
        destination = work / "catalog" / "packages" / name / "@unified"
        shutil.copytree(archive, destination)
        publications[name] = {
            "version_hash": package["version_hash"], "imports": package["imports"],
            "archive_files": leaves.archive_files(destination),
        }
    save(work / "catalog" / "replay.json", {
        "publications": publications, "schema": "llmlang-first-block-regeneration/v1",
        "target": leaves.TARGET,
    })


def author_linux_providers(client, linux_open):
    transfer = json.loads(io.REVIEW.read_text())
    seek = json.loads(io.LSEEK_REVIEW.read_text())
    seed = io.author_builtin(client, transfer["descriptor_catalog"])
    metadata = json.loads(io.METADATA_REVIEW.read_text()) if linux_open else None
    syscalls, implementations = io.author_syscalls(client, seed, transfer, seek, metadata=metadata)
    io.check_named_syscalls(client, implementations)
    io.author_stdio(client, syscalls, transfer)
    print("Published the reviewed Linux I/O closure", flush=True)
    builtin, _, vectors, _ = first.author_providers(
        client, builtin=seed, stdlib_workspace=first.open_workspace(client, first.STDLIB),
    )
    stdlib = first.author_stdlib(client)
    if linux_open:
        from active_linux_metadata_e2e import author_open
        stdlib, seek_pin, _ = io.author_file_seek(client, seek)
        stdlib = author_open(client, builtin, transfer, metadata, providers_ready=True)
        assert stdlib["version_hash"] == OPEN_STDLIB and syscalls["version_hash"] == OPEN_SYSCALLS
        io.check_file_seek_binding(io.build(client, stdlib, False), stdlib, seek_pin, implementations["lseek"])
    else:
        assert stdlib["version_hash"] == leaves.STDLIB, stdlib["version_hash"]
    return builtin, syscalls, stdlib, vectors


def regenerate_base(server, work, store="file", *, linux_open=False):
    with session(server, work / "author", store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        builtin, syscalls, stdlib, vectors = author_linux_providers(client, linux_open)
        publish_base(client, work, builtin, syscalls, stdlib, vectors)


def regenerate_numeric_base(server, catalog, work, reserved=None):
    """Consume the exact arithmetic or reserved-join graph from its clean checkout."""
    from unified_framing_vector_e2e import vector_sources
    evidence = json.loads((catalog / "replay.json").read_bytes())
    assert evidence["schema"] == "llmlang-first-block-regeneration/v1" and evidence["target"] == leaves.TARGET
    graph = {}
    with session(server, work / "author") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        for name, version, providers in (
            ("builtin", "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc", ()),
            ("syscalls", OPEN_SYSCALLS, ("builtin",)),
            ("stdlib", RESERVED_STDLIB if reserved else NUMERIC_STDLIB, ("builtin", "syscalls")),
        ):
            path = catalog / "packages" / name / "@unified"
            expected_imports = {p + ":native_package": graph[p]["version_hash"] for p in providers}
            if reserved and name == "stdlib":
                path = reserved
                expected = {"version_hash": RESERVED_STDLIB, "imports": expected_imports}
            else:
                expected = evidence["publications"][name]
                assert leaves.archive_files(path) == expected["archive_files"]
            restored = client.call("import_package", {"path": str(path)})
            assert restored["version_hash"] == expected["version_hash"] == version
            assert restored["imports"] == expected["imports"] == expected_imports
            graph[name] = dict(restored, package_name=name, package_path=path)
        publish_base(client, work, graph["builtin"], graph["syscalls"], graph["stdlib"], vector_sources())


def publish_base(client, work, builtin, syscalls, stdlib, vectors):
    selection = SELECTED.get(stdlib["version_hash"])
    compiler = first.author_compiler(client, stdlib, vectors, first.selected_links(builtin, stdlib),
                                     current_renderer=selection is not None)
    assert compiler["version_hash"] == (selection.base if selection else leaves.BASE_OWNER), compiler["version_hash"]
    export_catalog(work, (builtin, syscalls, stdlib, compiler))
    publication, _, _, _, _ = leaves.author(client, first.package_tables(client, COMPILER),
                                            stdlib=stdlib["version_hash"],
                                            component=selection.component if selection else leaves.COMPONENT)
    archive = clean_git_package(work / "leaves" / "archive", publication)
    save(work / "leaves" / "receipt.json", {"publication": publication, "archive": str(archive)})
    print("Published the first compiler and validator providers", flush=True)


def check_compiler_receipts(work, stdlib):
    """Each intermediate publication retains the exact selected graph."""
    selection = SELECTED[stdlib]
    for name in ("validator", "renderer", "frame", "projectors", "helper", "version"):
        path = "receipt.json" if name == "version" else f"{name}-receipt.json"
        receipt = json.loads((work / path).read_bytes())
        publication = receipt["publication"]
        assert publication["package_name"] == COMPILER
        assert publication["version_hash"] == getattr(selection, name), name
        assert publication["imports"] == {"stdlib:native_package": stdlib}, name
        if name == "renderer":
            append = receipt["evidence"]["subject"]["source_capacity"]["append"]
            assert append["binding"]["provider_inputs_hash"] == selection.inputs
            assert append["binding"]["interface"]["version_hash"] == stdlib


def regenerate_compiler(server, base, guarded, work, store="file"):
    catalog = base / "catalog"
    evidence = json.loads((catalog / "replay.json").read_text())
    stdlib = evidence["publications"]["stdlib"]["version_hash"]
    assert stdlib == leaves.STDLIB or stdlib in SELECTED
    selection = SELECTED.get(stdlib)
    if selection:
        assert evidence["publications"][COMPILER]["version_hash"] == selection.base
        assert evidence["publications"]["syscalls"]["version_hash"] == OPEN_SYSCALLS
        assert evidence["publications"]["stdlib"]["imports"]["syscalls:native_package"] == OPEN_SYSCALLS
    provider = json.loads((base / "leaves" / "receipt.json").read_text())
    assert provider["publication"]["version_hash"] == (selection.component if selection else leaves.COMPONENT)
    with session(server, work / "author-validator", store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        publication, row, proof = validator.author(
            client, catalog, evidence, (Path(provider["archive"]), provider["publication"]), stdlib=stdlib,
        )
        validator_archive = clean_git_package(work / "validator", publication)
        save(work / "validator-receipt.json", {"publication": publication, "row": row, "evidence": proof})
        print("Published validator", publication["version_hash"], flush=True)
    assert publication["version_hash"] == (selection.validator if selection else renderer.COMPILER_VERSION)
    with session(server, work / "author-compiler", store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        publication, _, _, proof = renderer.author(
            client, catalog, evidence, renderer.candidate(guarded.read_text()), validator_archive, stdlib=stdlib,
            validator_version=publication["version_hash"],
        )
        if selection:
            assert publication["version_hash"] == selection.renderer
            assert proof["subject"]["source_capacity"]["append"]["binding"]["provider_inputs_hash"] == selection.inputs
        save(work / "renderer-receipt.json", {"publication": publication, "evidence": proof})
        staged, frame, frame_proof = renderer.stage_frame(
            client, first.open_workspace(client, COMPILER), first.package_tables(client, "stdlib"),
            first.package_tables(client, COMPILER), proof,
        )
        publication = publish(client, staged)
        if selection:
            assert publication["version_hash"] == selection.frame
        save(work / "frame-receipt.json", {"publication": publication, "frame": frame, "evidence": frame_proof})
        print("Published run_frame", publication["version_hash"], flush=True)
        links = (evidence["publications"]["builtin"]["version_hash"] + stdlib).encode() if selection else None
        publication, _ = projectors.author(client, renderer_links=links)
        if selection:
            assert publication["version_hash"] == selection.projectors
        save(work / "projectors-receipt.json", {"publication": publication})
        print("Published exact command projectors", publication["version_hash"], flush=True)
        publication, helper = author_helper(client)
        if selection:
            assert publication["version_hash"] == selection.helper
        helper_archive = clean_git_package(work / "helper", publication)
        save(work / "helper-receipt.json", {"publication": publication, "row": helper,
                                          "archive": str(helper_archive)})
        print("Published caller-owned helper", publication["version_hash"], flush=True)
        publication, main, proof = author_main(client)
        version = selection.version if selection else VERSION
        assert publication["version_hash"] == version, publication["version_hash"]
        archive = clean_git_package(work / "compiler", publication)
        save(work / "receipt.json", {"publication": publication, "main": main, "helper": helper,
                                      "archive": str(archive), "evidence": proof})
        if selection:
            check_compiler_receipts(work, stdlib)
        print("Published the current unified compiler", version, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="phase", required=True)
    base = commands.add_parser("base")
    base.add_argument("--linux-open", action="store_true")
    base.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    compiler = commands.add_parser("compiler")
    numeric = commands.add_parser("numeric-base")
    reserved = commands.add_parser("reserved-base")
    for command in (base, numeric, compiler, reserved):
        command.add_argument("server", type=Path)
        command.add_argument("output", type=Path)
    numeric.add_argument("catalog", type=Path)
    reserved.add_argument("catalog", type=Path)
    reserved.add_argument("stdlib", type=Path)
    compiler.add_argument("base", type=Path)
    compiler.add_argument("guarded_renderer", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("regeneration requires Python assertions")
    args.output.mkdir()
    server, output = args.server.resolve(strict=True), args.output.resolve(strict=True)
    if args.phase == "base":
        regenerate_base(server, output, args.state_store, linux_open=args.linux_open)
    elif args.phase == "reserved-base":
        regenerate_numeric_base(server, args.catalog.resolve(strict=True), output, args.stdlib.resolve(strict=True))
    elif args.phase == "numeric-base":
        regenerate_numeric_base(server, args.catalog.resolve(strict=True), output)
    else:
        regenerate_compiler(server, args.base.resolve(strict=True),
                            args.guarded_renderer.resolve(strict=True), output)
