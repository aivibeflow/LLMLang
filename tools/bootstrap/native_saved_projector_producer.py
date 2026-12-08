"""Preserve the upstream recursive emitter executable and actual producer calls."""

import argparse
import importlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from unittest.mock import patch

from bootstrap.native_launch_producer import READER_REVISION, archive
from bootstrap.native_package_to_rust import sha256
from bootstrap.seed_suite import DEPENDENCIES, PACKAGES
from bootstrap_conformance import digest, executable, input_files, native_artifact, require


RECURSIVE_REVISION = "1e639543a042a9148a89f78aa54d45bf351e6d8d"
RECURSIVE_TREE = "5ac31aaa909050e5fc26b7741e9544e1ca4bdb01"


def produce(checkout, output, server, rustc, z3):
    source_tree = subprocess.check_output(
        ["/usr/bin/git", "-C", checkout, "rev-parse", f"{RECURSIVE_REVISION}^{{tree}}"],
        text=True, timeout=30,
    ).strip()
    require(source_tree == RECURSIVE_TREE, "published recursive-emitter tree differs")
    output.mkdir(mode=0o700)
    source, reader = output / "source", output / "reader"
    source.mkdir()
    reader.mkdir()
    package_names = (*DEPENDENCIES, "bootstrap_scalar", "bootstrap_scalar_stdio")
    archive(checkout, RECURSIVE_REVISION,
            [Path("draft/build/server"), *(PACKAGES / name for name in package_names)], source)
    archive(checkout, READER_REVISION,
            [Path("draft/build/server/tests/bootstrap_spg_framing_e2e.py"), PACKAGES / "bootstrap_spg_framing"],
            reader)
    source_inputs = {str(p): input_files(p) for p in (
        *(source / PACKAGES / name for name in package_names), reader / PACKAGES / "bootstrap_spg_framing",
    )}
    host_tools = {str(tool): digest(tool) for tool in (server, rustc, z3)}
    sys.path.insert(0, str(source / "draft/build/server/tests"))
    os.environ.update(RUSTC=str(rustc), Z3=str(z3))
    suite = importlib.import_module("bootstrap_scalar_recursive_emitter_e2e")
    original_run = subprocess.run
    original_link = suite.compile_rust
    calls = []
    copied = {}

    def record_run(*args, **kwargs):
        result = original_run(*args, **kwargs)
        command = args[0] if args else kwargs["args"]
        if not isinstance(command, (list, tuple)):
            return result
        argv = [str(item) for item in command]
        data = kwargs.get("input")
        projects = len(argv) > 1 and argv[1].startswith("project-") and isinstance(data, bytes)
        if projects or argv[0] == str(rustc):
            path = Path(argv[0])
            calls.append({
                "argv": argv,
                "executable": native_artifact(path),
                "status": result.returncode,
                "stdin_sha256": sha256(data) if isinstance(data, bytes) else None,
                "stdout_sha256": sha256(result.stdout) if isinstance(result.stdout, bytes) else None,
                "stderr_sha256": sha256(result.stderr) if isinstance(result.stderr, bytes) else None,
            })
        return result

    def copy_projector(source_path, target, level, **kwargs):
        original_link(source_path, target, level, **kwargs)
        if target.name == f"projector-O{level}":
            saved = output / target.name
            saved_source = saved.with_suffix(".rs")
            shutil.copy2(target, saved)
            shutil.copy2(source_path, saved_source)
            copied[level] = {"artifact": native_artifact(saved), "source_sha256": digest(saved_source)}

    original = output / "upstream.json"
    with patch.object(suite, "compile_rust", copy_projector), patch.object(subprocess, "run", record_run), \
            patch.object(sys, "argv", [str(suite.__file__), str(server), str(reader), "--receipt", str(original)]):
        suite.main()
    upstream = json.loads(original.read_bytes())
    seed_hashes = set()
    for level in (0, 3):
        result = upstream["levels"][f"O{level}"]
        seed_hashes.add(result["native_seed_sha256"])
        require(result["seed_executables_removed_before_projection"], "upstream still had a native seed at replay")
        require(copied[level]["artifact"]["sha256"] == result["executed_projector_sha256"],
                "saved projector differs from the upstream executable")
    require(any(call["argv"][1] == "project-projector" and call["executable"]["sha256"] in seed_hashes
                and call["status"] == 0 for call in calls), "no native projector production call recorded")
    require(all(files == input_files(Path(path)) for path, files in source_inputs.items()), "producer input changed")
    require(host_tools == {str(tool): digest(tool) for tool in (server, rustc, z3)}, "producer tool changed")
    receipt = {
        "scope": "recursive-emitter-projector-production",
        "revision": RECURSIVE_REVISION, "source_tree": source_tree, "reader_revision": READER_REVISION,
        "source_inputs": source_inputs, "host_tools": host_tools, "calls": calls,
        "artifacts": copied, "upstream": {"path": str(original), "sha256": digest(original)},
    }
    (output / "producer.json").write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "server", "rustc", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    args = parser.parse_args()
    produce(args.checkout.resolve(strict=True), args.output.resolve(), executable(args.server),
            executable(args.rustc), executable(args.z3))


if __name__ == "__main__":
    main()
