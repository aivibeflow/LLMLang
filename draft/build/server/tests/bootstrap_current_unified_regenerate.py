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


def regenerate_base(server, work, store="file"):
    with session(server, work / "author", store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        transfer = json.loads(io.REVIEW.read_text())
        seek = json.loads(io.LSEEK_REVIEW.read_text())
        seed = io.author_builtin(client, transfer["descriptor_catalog"])
        syscalls, implementations = io.author_syscalls(client, seed, transfer, seek)
        io.check_named_syscalls(client, implementations)
        io.author_stdio(client, syscalls, transfer)
        print("Published the reviewed Linux I/O closure", flush=True)
        builtin, _, vectors, _ = first.author_providers(
            client, builtin=seed, stdlib_workspace=first.open_workspace(client, first.STDLIB),
        )
        stdlib = first.author_stdlib(client)
        assert stdlib["version_hash"] == leaves.STDLIB, stdlib["version_hash"]
        compiler = first.author_compiler(client, stdlib, vectors, first.selected_links(builtin, stdlib))
        assert compiler["version_hash"] == leaves.BASE_OWNER, compiler["version_hash"]
        export_catalog(work, (builtin, syscalls, stdlib, compiler))
        publication, _, _, _, _ = leaves.author(client, first.package_tables(client, COMPILER))
        archive = clean_git_package(work / "leaves" / "archive", publication)
        save(work / "leaves" / "receipt.json", {"publication": publication, "archive": str(archive)})
        print("Published the first compiler and validator providers", flush=True)


def regenerate_compiler(server, base, guarded, work):
    catalog = base / "catalog"
    evidence = json.loads((catalog / "replay.json").read_text())
    provider = json.loads((base / "leaves" / "receipt.json").read_text())
    with session(server, work / "author-validator") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        publication, row, proof = validator.author(
            client, catalog, evidence, (Path(provider["archive"]), provider["publication"]),
        )
        validator_archive = clean_git_package(work / "validator", publication)
        save(work / "validator-receipt.json", {"publication": publication, "row": row, "evidence": proof})
        print("Published validator", publication["version_hash"], flush=True)
    with session(server, work / "author-compiler") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        publication, _, _, proof = renderer.author(
            client, catalog, evidence, renderer.candidate(guarded.read_text()), validator_archive,
        )
        save(work / "renderer-receipt.json", {"publication": publication, "evidence": proof})
        staged, frame, frame_proof = renderer.stage_frame(
            client, first.open_workspace(client, COMPILER), first.package_tables(client, "stdlib"),
            first.package_tables(client, COMPILER), proof,
        )
        publication = publish(client, staged)
        save(work / "frame-receipt.json", {"publication": publication, "frame": frame, "evidence": frame_proof})
        print("Published run_frame", publication["version_hash"], flush=True)
        publication, _ = projectors.author(client)
        save(work / "projectors-receipt.json", {"publication": publication})
        print("Published exact command projectors", publication["version_hash"], flush=True)
        publication, helper = author_helper(client)
        helper_archive = clean_git_package(work / "helper", publication)
        save(work / "helper-receipt.json", {"publication": publication, "row": helper,
                                          "archive": str(helper_archive)})
        print("Published caller-owned helper", publication["version_hash"], flush=True)
        publication, main, proof = author_main(client)
        assert publication["version_hash"] == VERSION, publication["version_hash"]
        archive = clean_git_package(work / "compiler", publication)
        save(work / "receipt.json", {"publication": publication, "main": main, "helper": helper,
                                      "archive": str(archive), "evidence": proof})
        print("Published the current unified compiler", VERSION, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="phase", required=True)
    base = commands.add_parser("base")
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
        regenerate_base(server, output, args.state_store)
    else:
        regenerate_compiler(server, args.base.resolve(strict=True),
                            args.guarded_renderer.resolve(strict=True), output)
