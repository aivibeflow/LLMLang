"""Run the pinned launch test and preserve the exact compiler link evidence."""

import argparse
from contextlib import contextmanager
import importlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
from unittest.mock import patch

from bootstrap.seed_suite import DEPENDENCIES, PACKAGES, SNAPSHOTS
from bootstrap_conformance import digest, executable, input_files, native_artifact, require


LAUNCH_REVISION = "f682269b5a4f64608e5ab5c26a2290826429e98e"
READER_REVISION = "c3fc018b12e684ac3b6bed885664cb635ed3224c"
KERNEL_SNAPSHOT = "fce4c37a84e6e462686aa786e99f33c7ed8bdeb622ea5da561ae46ce282d6e2d"
STDIO_SNAPSHOT = "8467d0fcc441b3e7a60b61736a57c534afb80b3106d6abaeaa74947af2cd668f"
READER_SNAPSHOT = "f2683c564fd1ef2fd3d307186256cbd0e8ce0613ba720b3a4fb793c268054b44"
PACKAGE_PINS = {dep: SNAPSHOTS[dep] for dep in DEPENDENCIES} | {
    "bootstrap_scalar": KERNEL_SNAPSHOT,
    "bootstrap_scalar_stdio": STDIO_SNAPSHOT,
    "bootstrap_spg_framing": READER_SNAPSHOT,
}


def archive(root, revision, paths, output):
    result = subprocess.run(
        ["/usr/bin/git", "-C", root, "archive", revision, *paths], check=True, capture_output=True, timeout=30,
    )
    with tarfile.open(fileobj=io.BytesIO(result.stdout)) as stream:
        stream.extractall(output, filter="data")


class Recorder:
    def __init__(self, output):
        self.output = output
        self.builds = []
        self.imports = {}
        self.links = []

    @contextmanager
    def server(self, original, *args, **kwargs):
        with original(*args, **kwargs) as client:
            yield self.wrap(client)

    def wrap(self, client):
        recorder = self

        class Session:
            def call(self, name, arguments, **kwargs):
                result = client.call(name, arguments, **kwargs)
                if name == "import_package":
                    package = Path(arguments["path"]).name
                    require(result["snapshot_id"] == PACKAGE_PINS[package], f"{package}: unexpected pinned snapshot")
                    recorder.imports[package] = result["snapshot_id"]
                elif name == "build_package":
                    recorder.record_build(arguments, result)
                return result

        return Session()

    def record_build(self, arguments, result):
        path = Path(result["artifact"])
        record = {"request": arguments, "path": str(path), "sha256": digest(path)}
        self.builds.append(record)
        if arguments["snapshot_id"] == KERNEL_SNAPSHOT and not arguments.get("optimize"):
            saved = self.output / "projection-kernel"
            if not saved.exists():
                shutil.copy2(path, saved)
                require(digest(saved) == record["sha256"], "copied projection kernel differs")

    def run_link(self, *args, **kwargs):
        result = subprocess.run(*args, **kwargs)
        argv = [str(arg) for arg in args[0]]
        if "-o" not in argv:
            return result
        target = Path(argv[argv.index("-o") + 1])
        if target.name not in ("compiler-O0", "compiler-O3"):
            return result
        source = next(Path(arg) for arg in argv if arg.endswith("/compiler.rs"))
        archive_path = next(Path(arg.split("=", 1)[1]) for arg in argv if arg.startswith("llmlang_native="))
        entry = {
            "argv": argv, "rust_sha256": digest(source), "linked_archive": str(archive_path),
            "linked_archive_sha256": digest(archive_path), "artifact": native_artifact(target),
        }
        self.links.append(entry)
        if target.name == "compiler-O3":
            shutil.copy2(archive_path, self.output / "stdio.rlib")
            shutil.copy2(source, self.output / "projected.rs")
        return result


def produce(checkout, output, server, rustc, z3):
    output.mkdir(mode=0o700)
    source = output / "launch-source"
    reader = output / "reader-source"
    source.mkdir()
    reader.mkdir()
    archive(checkout, LAUNCH_REVISION, [
        Path("draft/build/server"), *(PACKAGES / name for name in (*DEPENDENCIES, "bootstrap_scalar", "bootstrap_scalar_stdio")),
    ], source)
    archive(checkout, READER_REVISION, [Path("draft/build/server/tests/bootstrap_spg_framing_e2e.py"),
                                      PACKAGES / "bootstrap_spg_framing"], reader)
    source_inputs = {
        str(root / PACKAGES / role): input_files(root / PACKAGES / role)
        for role, root in ((role, reader if role == "bootstrap_spg_framing" else source) for role in PACKAGE_PINS)
    }
    identities = {str(path): digest(path) for path in (server, rustc, z3)}
    os.environ.update(RUSTC=str(rustc), Z3=str(z3))
    sys.path.insert(0, str(source / "draft/build/server/tests"))
    suite = importlib.import_module("bootstrap_scalar_own_launch_e2e")
    recorder = Recorder(output)
    original_server = suite.server
    # Observe the existing test's producer calls. The test still performs the build and parity checks.
    class Subprocess:
        def __getattr__(self, name):
            return getattr(subprocess, name)

        run = staticmethod(recorder.run_link)

    saved = output / "projected-launch"
    with patch.object(suite, "server", lambda *a, **kw: recorder.server(original_server, *a, **kw)), \
            patch.object(suite, "subprocess", Subprocess()), \
            patch.object(sys, "argv", [str(suite.__file__), str(server), str(reader), "--output", str(saved)]):
        suite.main()
    require(recorder.imports == PACKAGE_PINS, "launch test did not import the exact pinned packages")
    require(len(recorder.links) == 2, "expected both projected compiler links")
    o3 = recorder.links[-1]
    linked = [entry for entry in recorder.builds if entry["path"] == o3["linked_archive"]
              and entry["request"]["snapshot_id"] == STDIO_SNAPSHOT and entry["request"].get("optimize")]
    require(len(linked) == 1 and o3["linked_archive_sha256"] == linked[0]["sha256"] == digest(output / "stdio.rlib"),
            "O3 compiler did not link the recorded pinned stdio artifact")
    launch = native_artifact(saved)
    require(launch["sha256"] == o3["artifact"]["sha256"], "saved executable differs from tested O3 artifact")
    require(o3["rust_sha256"] == digest(output / "projected.rs"), "saved projected Rust differs from linked source")
    require(identities == {str(path): digest(path) for path in (server, rustc, z3)}, "producer tool changed")
    require(all(files == input_files(Path(path)) for path, files in source_inputs.items()), "package input changed")
    receipt = {
        "scope": "native-projected-launch-production", "launch_revision": LAUNCH_REVISION,
        "reader_revision": READER_REVISION, "package_snapshots": recorder.imports,
        "package_files": source_inputs, "host_tools": identities, "native_builds": recorder.builds,
        "links": recorder.links, "launch": launch, "projection_kernel": native_artifact(output / "projection-kernel"),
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
