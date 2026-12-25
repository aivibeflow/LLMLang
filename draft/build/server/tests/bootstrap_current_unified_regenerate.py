"""Regenerate the selected Linux unified compiler publication through ordinary MCP.

Run base from the Git source checkout, generate the guarded renderer source
against its catalog with the existing Rust test, then run compiler.
"""

import argparse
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


def regenerate_base(server, work, store="file", *, linux_open=False):
    with session(server, work / "author", store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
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
        compiler = first.author_compiler(client, stdlib, vectors, first.selected_links(builtin, stdlib),
                                         current_renderer=linux_open)
        assert compiler["version_hash"] == (OPEN_BASE if linux_open else leaves.BASE_OWNER), compiler["version_hash"]
        export_catalog(work, (builtin, syscalls, stdlib, compiler))
        publication, _, _, _, _ = leaves.author(client, first.package_tables(client, COMPILER),
                                                stdlib=stdlib["version_hash"],
                                                component=OPEN_COMPONENT if linux_open else leaves.COMPONENT)
        archive = clean_git_package(work / "leaves" / "archive", publication)
        save(work / "leaves" / "receipt.json", {"publication": publication, "archive": str(archive)})
        print("Published the first compiler and validator providers", flush=True)


def regenerate_compiler(server, base, guarded, work, store="file"):
    catalog = base / "catalog"
    evidence = json.loads((catalog / "replay.json").read_text())
    stdlib = evidence["publications"]["stdlib"]["version_hash"]
    assert stdlib in (leaves.STDLIB, OPEN_STDLIB)
    linux_open = stdlib == OPEN_STDLIB
    if linux_open:
        assert evidence["publications"][COMPILER]["version_hash"] == OPEN_BASE
        assert evidence["publications"]["syscalls"]["version_hash"] == OPEN_SYSCALLS
        assert evidence["publications"]["stdlib"]["imports"]["syscalls:native_package"] == OPEN_SYSCALLS
    provider = json.loads((base / "leaves" / "receipt.json").read_text())
    assert provider["publication"]["version_hash"] == (OPEN_COMPONENT if linux_open else leaves.COMPONENT)
    with session(server, work / "author-validator", store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        publication, row, proof = validator.author(
            client, catalog, evidence, (Path(provider["archive"]), provider["publication"]), stdlib=stdlib,
        )
        validator_archive = clean_git_package(work / "validator", publication)
        save(work / "validator-receipt.json", {"publication": publication, "row": row, "evidence": proof})
        print("Published validator", publication["version_hash"], flush=True)
    assert publication["version_hash"] == (OPEN_VALIDATOR if linux_open else renderer.COMPILER_VERSION)
    with session(server, work / "author-compiler", store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        publication, _, _, proof = renderer.author(
            client, catalog, evidence, renderer.candidate(guarded.read_text()), validator_archive, stdlib=stdlib,
            validator_version=publication["version_hash"],
        )
        if linux_open:
            assert publication["version_hash"] == OPEN_RENDERER
            assert proof["subject"]["source_capacity"]["append"]["binding"]["provider_inputs_hash"] == OPEN_INPUTS
        save(work / "renderer-receipt.json", {"publication": publication, "evidence": proof})
        staged, frame, frame_proof = renderer.stage_frame(
            client, first.open_workspace(client, COMPILER), first.package_tables(client, "stdlib"),
            first.package_tables(client, COMPILER), proof,
        )
        publication = publish(client, staged)
        if linux_open:
            assert publication["version_hash"] == OPEN_FRAME
        save(work / "frame-receipt.json", {"publication": publication, "frame": frame, "evidence": frame_proof})
        print("Published run_frame", publication["version_hash"], flush=True)
        links = (evidence["publications"]["builtin"]["version_hash"] + stdlib).encode() if linux_open else None
        publication, _ = projectors.author(client, renderer_links=links)
        if linux_open:
            assert publication["version_hash"] == OPEN_PROJECTORS
        save(work / "projectors-receipt.json", {"publication": publication})
        print("Published exact command projectors", publication["version_hash"], flush=True)
        publication, helper = author_helper(client)
        if linux_open:
            assert publication["version_hash"] == OPEN_HELPER
        helper_archive = clean_git_package(work / "helper", publication)
        save(work / "helper-receipt.json", {"publication": publication, "row": helper,
                                          "archive": str(helper_archive)})
        print("Published caller-owned helper", publication["version_hash"], flush=True)
        publication, main, proof = author_main(client)
        version = OPEN_VERSION if linux_open else VERSION
        assert publication["version_hash"] == version, publication["version_hash"]
        archive = clean_git_package(work / "compiler", publication)
        save(work / "receipt.json", {"publication": publication, "main": main, "helper": helper,
                                      "archive": str(archive), "evidence": proof})
        print("Published the current unified compiler", version, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="phase", required=True)
    base = commands.add_parser("base")
    base.add_argument("--linux-open", action="store_true")
    base.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    compiler = commands.add_parser("compiler")
    for command in (base, compiler):
        command.add_argument("server", type=Path)
        command.add_argument("output", type=Path)
    compiler.add_argument("base", type=Path)
    compiler.add_argument("guarded_renderer", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("regeneration requires Python assertions")
    args.output.mkdir()
    server, output = args.server.resolve(strict=True), args.output.resolve(strict=True)
    if args.phase == "base":
        regenerate_base(server, output, args.state_store, linux_open=args.linux_open)
    else:
        regenerate_compiler(server, args.base.resolve(strict=True),
                            args.guarded_renderer.resolve(strict=True), output)
