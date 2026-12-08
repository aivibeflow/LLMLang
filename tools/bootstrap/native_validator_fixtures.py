"""Publish existing kernel rows as five reader-admissible fixture packages."""

import argparse
import io
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile

from bootstrap.seed_suite import DEPENDENCIES, PACKAGES, SNAPSHOTS
from bootstrap.native_provider_proof import RECORD_KERNEL, RECORD_KERNEL_SNAPSHOT
from bootstrap.native_validator import EMITTER_KERNEL, EMITTER_KERNEL_SNAPSHOT, interface_name, selected_roles


class ReaderProfile:
    def __init__(self, client, role):
        self.client = client
        self.role = role

    def call(self, name, arguments):
        if name == "create_package":
            arguments = arguments | {"name": interface_name(self.role).split(".")[0]}
        elif name == "apply_change_set":
            operations = [op for op in arguments["operations"] if op["op"] not in ("put_interface", "bind")]
            if (any(op["op"] == "set_version" for op in operations)
                    and not any(op["op"] == "pin_dependency" for op in operations)):
                operations = [
                    {"op": "pin_dependency", "name": dep, "version": version, "expected_version": None}
                    for dep, version in (("builtin", "0.4.32"), ("stdlib", "0.9.41"))
                ] + operations
            if any(op["op"] == "put_function" and op["id"] == self.role for op in operations):
                operations.extend([
                    {"op": "put_interface", "id": "api", "name": interface_name(self.role),
                     "public_contract": {"local": "plain"}},
                    {"op": "bind", "interface": {"local": "api"}, "implementation": {"local": self.role},
                     "expected_implementation": None, "arch": "x86_64", "os": "linux"},
                ])
            arguments = arguments | {"operations": operations}
        return self.client.call(name, arguments)


def prepare(checkout, server_binary, output, with_emitter=False):
    output.mkdir(mode=0o700)
    sources = output / "publisher"
    sources.mkdir()
    revision, snapshot = ((EMITTER_KERNEL, EMITTER_KERNEL_SNAPSHOT) if with_emitter
                          else (RECORD_KERNEL, RECORD_KERNEL_SNAPSHOT))
    process = subprocess.run(
        ["git", "-C", str(checkout), "archive", revision, "draft/build/server",
         *(str(PACKAGES / name) for name in (*DEPENDENCIES, "bootstrap_scalar"))],
        check=True, capture_output=True, timeout=30,
    )
    with tarfile.open(fileobj=io.BytesIO(process.stdout)) as stream:
        stream.extractall(sources, filter="data")
    sys.path.insert(0, str(sources / "draft/build/server/tests"))
    from bootstrap_scalar_own_validator_e2e import publish_exact_validator
    from mcp_e2e import server, shutdown_suite_daemons

    canonical = Path(__file__).with_name("provider-guard") / "package"
    kernel_path = sources / PACKAGES / "bootstrap_scalar"
    emitter_dependencies = json.loads((kernel_path / "manifest.json").read_bytes())["dependencies"]
    try:
        with server(server_binary, output / "publisher-state") as client:
            for name in DEPENDENCIES:
                imported = client.call("import_package", {"path": str(sources / PACKAGES / name)})
                if imported["snapshot_id"] != SNAPSHOTS[name]:
                    raise ValueError(f"unexpected snapshot for {name}")
            kernel = client.call("import_package", {"path": str(kernel_path)})
            if kernel["snapshot_id"] != snapshot:
                raise ValueError("unexpected kernel snapshot")
            for role in selected_roles(with_emitter):
                options = {"emitter_dependencies": emitter_dependencies} if role == "emit" else {}
                package, _ = publish_exact_validator(ReaderProfile(client, role), kernel["snapshot_id"], **options)
                destination = output / role
                destination.mkdir()
                for path in canonical.iterdir():
                    shutil.copyfile(Path(package["package_path"]) / path.name, destination / path.name)
                print(f"{role} {package['snapshot_id']}", flush=True)
    finally:
        shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--with-emitter", action="store_true")
    args = parser.parse_args()
    prepare(args.checkout.resolve(strict=True), args.server.resolve(strict=True), args.output.resolve(),
            args.with_emitter)


if __name__ == "__main__":
    main()
