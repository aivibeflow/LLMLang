"""Publish and build the exact managed balance-transfer driver on Linux x86-64."""

import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "build" / "server"))
from managed import PACKAGE, publish
from mcp_client import connect_state_dir


TARGET = "linux-x86_64"
PROGRAM = "managed-transfer"


def call_tool(client, name, arguments):
    response = client.call_tool(name, arguments)
    payload = json.loads(response["content"][0]["text"])
    if response.get("isError"):
        raise RuntimeError(f"{name}: {payload['code']}: {payload['message']}")
    return payload


def build(author_state, build_state, output, *, optimize=False):
    author_state, build_state = author_state.resolve(), build_state.resolve()
    if author_state == build_state:
        raise ValueError("Use separate MCP state directories for authoring and import")
    output = output.absolute()
    if output.exists() or output.is_symlink():
        raise FileExistsError(f"Output directory already exists: {output}")

    with TemporaryDirectory(prefix=".managed-transfer-", dir=output.parent) as directory:
        scratch = Path(directory)
        with connect_state_dir(author_state, None) as author:
            committed, result_type = publish(lambda name, args: call_tool(author, name, args), exact=True)
        if re.fullmatch(r"[0-9a-f]{64}", result_type) is None:
            raise ValueError("Managed transfer result is missing its exact type hash")

        dump = scratch / "package"
        dump.mkdir()
        for source in Path(committed["package_path"]).iterdir():
            if source.name in {"manifest.json", "package.json"} or source.name.endswith((".dump", ".index.json")):
                shutil.copyfile(source, dump / source.name)
        snapshot = committed["snapshot_id"]
        with connect_state_dir(build_state, None) as builder:
            imported = call_tool(builder, "import_package", {"path": str(dump)})
            if imported["snapshot_id"] != snapshot:
                raise RuntimeError("The binary import did not preserve the published snapshot")
            built = call_tool(builder, "build_package", {
                "snapshot_id": snapshot, "target": TARGET, "artifact_kind": "c_shared", "optimize": optimize,
            })
        if (built["snapshot_id"] != snapshot or built["target"] != TARGET
                or built["exports"].get(f"{PACKAGE}.transfer") != "llmlang_c_managed_transfer"):
            raise RuntimeError("The build did not provide the selected managed transfer export")

        bundle = scratch / "bundle"
        bundle.mkdir()
        library = Path(built["artifact"])
        shutil.copyfile(library, bundle / library.name)
        if "runtime_provider" in built:
            provider = Path(built["runtime_provider"]["artifact"])
            shutil.copyfile(provider, bundle / provider.name)
        driver = Path(__file__).with_name("managed_cli.c")
        subprocess.run([
            "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", "-O3" if optimize else "-O0",
            "-include", built["header"], f"-DTRANSFER_RESULT=llmlang_record_{result_type}",
            driver, "-L", bundle, f"-l:{library.name}", "-Wl,-rpath,$ORIGIN", "-o", bundle / PROGRAM,
        ], check=True)
        # Reserve the destination so a concurrent build or prior bundle is never replaced.
        output.mkdir()
        try:
            bundle.rename(output)
        except OSError:
            output.rmdir()
            raise
    return {"snapshot_id": snapshot, "result_type": result_type, "target": TARGET, "optimize": optimize,
            "executable": str(output / PROGRAM), "library": str(output / library.name)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--author-state", type=Path, required=True, help="state directory of the local author daemon")
    parser.add_argument("--build-state", type=Path, required=True, help="state directory of a separate local daemon")
    parser.add_argument("--output", type=Path, required=True, help="new directory for the executable and library")
    parser.add_argument("--optimize", action="store_true", help="build both the library and driver at O3")
    args = parser.parse_args()
    try:
        result = build(args.author_state, args.build_state, args.output, optimize=args.optimize)
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"build_managed: {error}\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
