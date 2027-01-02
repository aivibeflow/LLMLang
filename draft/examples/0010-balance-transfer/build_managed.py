"""Publish or replay the exact managed balance-transfer driver on Linux x86-64."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "build" / "server"))
from managed import PACKAGE, check_build, publish, verify
from mcp_client import connect_state_dir


TARGET = "linux-x86_64"
PROGRAM = PACKAGE


def call_tool(client, name, arguments):
    response = client.call_tool(name, arguments)
    payload = json.loads(response["content"][0]["text"])
    if response.get("isError"):
        raise RuntimeError(f"{name}: {payload['code']}: {payload['message']}")
    return payload


def read_row(client, uri):
    response = client.request("resources/read", uri=uri)
    return json.loads(response["contents"][0]["text"])["row"]


def build(build_state, output, *, author_state=None, package=None, version=None, optimize=False):
    build_state = build_state.resolve()
    if author_state is not None and author_state.resolve() == build_state:
        raise ValueError("Use separate MCP state directories for authoring and import")
    output = output.absolute()
    if output.exists() or output.is_symlink():
        raise FileExistsError(f"Output directory already exists: {output}")

    with TemporaryDirectory(prefix=".managed-transfer-", dir=output.parent) as directory:
        bundle = Path(directory) / "bundle"
        dump = bundle / "package"
        authored = None
        if author_state is not None:
            with connect_state_dir(author_state, None) as author:
                committed, authored = publish(lambda name, args: call_tool(author, name, args),
                                              lambda uri: read_row(author, uri))
            package, version = Path(committed["package_path"]), committed["version_hash"]
        dump.mkdir(parents=True)
        for source in package.iterdir():
            if source.suffix in (".pb", ".dump"):
                shutil.copyfile(source, dump / source.name)
        with connect_state_dir(build_state, None) as builder:
            imported = call_tool(builder, "import_package", {"path": str(dump)})
            if imported["package_name"] != PACKAGE or imported["version_hash"] != version:
                raise RuntimeError("Unexpected managed selection")
            ws = call_tool(builder, "open_workspace", dict(package_name=PACKAGE))
            scope = dict(workspace_id=ws["workspace_id"], expected_revision=ws["revision"])
            checked = verify(lambda name, args: call_tool(builder, name, args), scope,
                             lambda uri: read_row(builder, uri))
            if authored is not None and checked != authored:
                raise RuntimeError("Imported evidence differs from the authored projection")
            result_type = checked["result"]
            built = call_tool(builder, "build_package", dict(package_name=PACKAGE, target=TARGET,
                              expected_version_hash=version, expected_imports={},
                              artifact_kind="c_shared", optimize=optimize))
        check_build(built, version, checked)
        if built["exports"].get(f"{PACKAGE}.transfer") != "llmlang_c_managed_transfer":
            raise RuntimeError("Missing current managed C export")

        library = Path(built["artifact"])
        shutil.copyfile(library, bundle / library.name)
        if "runtime_provider" in built:
            provider = Path(built["runtime_provider"]["artifact"])
            shutil.copyfile(provider, bundle / provider.name)
        # Compile against the exact header bytes committed by this build.
        header = Path(directory) / "transfer.h"
        data = Path(built["header"]).read_bytes()
        if sha256(data).hexdigest() != built["build_inputs"]["generated_header_sha256"]:
            raise ValueError("The transfer header differs from the selected build")
        header.write_bytes(data)
        driver = Path(__file__).with_name("managed_cli.c")
        subprocess.run([
            "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-O3" if optimize else "-O0",
            "-include", header, f"-DTRANSFER_RESULT=llmlang_record_{result_type}",
            driver, "-L", bundle, f"-l:{library.name}", "-Wl,-rpath,$ORIGIN", "-o", bundle / PROGRAM,
        ], check=True)
        # Reserve the destination so a concurrent build or prior bundle is never replaced.
        output.mkdir()
        try:
            bundle.rename(output)
        except OSError:
            output.rmdir()
            raise
    return {"version_hash": version, "result_struct_impl_hash": result_type, "evidence": checked, "target": TARGET, "optimize": optimize,
            "executable": str(output / PROGRAM), "library": str(output / library.name),
            "package": str(output / "package")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--author-state", type=Path, help="state directory of the local author daemon")
    source.add_argument("--package", type=Path, help="published binary package to replay")
    parser.add_argument("--version-hash", help="expected binding version from the original build")
    parser.add_argument("--build-state", type=Path, required=True, help="state directory of a separate local daemon")
    parser.add_argument("--output", type=Path, required=True, help="new directory for the executable, library and binary package")
    parser.add_argument("--optimize", action="store_true", help="build both the library and driver at O3")
    args = parser.parse_args()
    if args.package is not None and not re.fullmatch(r"[0-9a-f]{64}", args.version_hash or ""):
        parser.error("--package requires the original 64-character --version-hash")
    if args.author_state is not None and args.version_hash is not None:
        parser.error("--version-hash is only used with --package")
    try:
        result = build(args.build_state, args.output, author_state=args.author_state, package=args.package,
                       version=args.version_hash, optimize=args.optimize)
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"build_managed: {error}\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
