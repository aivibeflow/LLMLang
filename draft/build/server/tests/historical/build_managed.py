"""Publish or replay the exact managed balance-transfer driver on Linux x86-64."""

import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from managed import EXACT_EDITION, PACKAGE, publish
from mcp_client import connect_state_dir


TARGET = "linux-x86_64"
PROGRAM = "managed-transfer"


def call_tool(client, name, arguments):
    response = client.call_tool(name, arguments)
    payload = json.loads(response["content"][0]["text"])
    if response.get("isError"):
        raise RuntimeError(f"{name}: {payload['code']}: {payload['message']}")
    return payload


def read_row(client, snapshot, table, identity):
    uri = f"llmlang://snapshot/{snapshot}/object/{table}/{identity}"
    response = client.request("resources/read", uri=uri)
    return json.loads(response["contents"][0]["text"])["row"]


def verify_imported_result_type(client, snapshot):
    workspace = call_tool(client, "open_workspace", {"snapshot_id": snapshot})
    workspace_id = workspace["workspace_id"]
    view = call_tool(client, "inspect_workspace", {"workspace_id": workspace_id})
    if view["package"] != PACKAGE or view["manifest"]["language_version"] != EXACT_EDITION:
        raise ValueError("The import must be the exact managed balance-transfer package")
    implementations = {row["name"]: row["impl_hash"] for row in view["exports"]
                       if (row["arch"], row["os"]) == ("x86_64", "linux")}
    expected = {"transfer", "transfer_guarded", "transfer_symbolic"}
    if not expected <= implementations.keys():
        raise ValueError("The snapshot does not select the managed transfer bindings for Linux x86-64")

    transfer = read_row(client, snapshot, "functions", implementations["transfer"])
    signature = read_row(client, snapshot, "function_signatures", transfer["function_signature_hash"])
    parameters, _, result = signature["function_signature_content"].partition(" -> ")
    if parameters != "(source: U64, destination: U64, amount: U64, inject_failure: Bool)":
        raise ValueError("The selected transfer signature differs from the existing C driver")
    result_type = json.loads(result).get("type_hash") if result.startswith("{") else None
    if not isinstance(result_type, str) or re.fullmatch(r"[0-9a-f]{64}", result_type) is None:
        raise ValueError("The selected transfer has no exact result type hash")

    checked = call_tool(client, "verify_workspace", {
        "workspace_id": workspace_id, "expected_revision": workspace["revision"],
    })
    if not checked["report"]["ok"]:
        raise RuntimeError(f"Managed snapshot verification failed: {checked['failures']}")
    report = checked["report"]["report"]
    for name in ("transfer_guarded", "transfer_symbolic"):
        rows = [row for row in report.get("managed_region_checks", [])
                if row["implementation_hash"] == implementations[name]]
        if ({row["phase"] for row in rows} != {"admission", "arithmetic", "publication"}
                or any(row["status"] != "VERIFIED" or not row.get("type_hash") or not row.get("layout_hash")
                       for row in rows)):
            raise RuntimeError(f"{name} lacks replayed exact managed proofs")
    guard = next((row for row in report.get("checks", [])
                  if report["identities"][row["function"]]["implementation_hash"] == implementations["transfer_guarded"]), {})
    if (guard.get("body") != "verified" or guard.get("refinement") != "verified"
            or guard.get("managed_publication", {}).get("verified") is not True):
        raise RuntimeError("Guarded transfer lacks its replayed function and publication proofs")
    return result_type


def build(build_state, output, *, author_state=None, package=None, snapshot=None, optimize=False):
    build_state = build_state.resolve()
    if author_state is not None and author_state.resolve() == build_state:
        raise ValueError("Use separate MCP state directories for authoring and import")
    output = output.absolute()
    if output.exists() or output.is_symlink():
        raise FileExistsError(f"Output directory already exists: {output}")

    with TemporaryDirectory(prefix=".managed-transfer-", dir=output.parent) as directory:
        bundle = Path(directory) / "bundle"
        dump = bundle / "package"
        dump.mkdir(parents=True)
        authored_result_type = None
        if author_state is not None:
            with connect_state_dir(author_state, None) as author:
                committed, authored_result_type = publish(
                    lambda name, args: call_tool(author, name, args), exact=True,
                )
            if re.fullmatch(r"[0-9a-f]{64}", authored_result_type) is None:
                raise ValueError("Managed transfer result is missing its exact type hash")
            package, snapshot = Path(committed["package_path"]), committed["snapshot_id"]
        for source in package.iterdir():
            if source.name in {"manifest.json", "package.json"} or source.name.endswith((".dump", ".index.json")):
                shutil.copyfile(source, dump / source.name)
        with connect_state_dir(build_state, None) as builder:
            imported = call_tool(builder, "import_package", {"path": str(dump)})
            if imported["snapshot_id"] != snapshot:
                raise RuntimeError("The binary import did not preserve the requested snapshot")
            result_type = verify_imported_result_type(builder, snapshot)
            if authored_result_type is not None and result_type != authored_result_type:
                raise RuntimeError("The imported transfer result type differs from the authored type")
            built = call_tool(builder, "build_package", {
                "snapshot_id": snapshot, "target": TARGET, "artifact_kind": "c_shared", "optimize": optimize,
            })
        if (built["snapshot_id"] != snapshot or built["target"] != TARGET
                or built["exports"].get(f"{PACKAGE}.transfer") != "llmlang_c_managed_transfer"):
            raise RuntimeError("The build did not provide the selected managed transfer export")

        library = Path(built["artifact"])
        shutil.copyfile(library, bundle / library.name)
        if "runtime_provider" in built:
            provider = Path(built["runtime_provider"]["artifact"])
            shutil.copyfile(provider, bundle / provider.name)
        driver = Path(__file__).resolve().parents[4]/"examples/0010-balance-transfer/managed_cli.c"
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
            "executable": str(output / PROGRAM), "library": str(output / library.name),
            "package": str(output / "package")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--author-state", type=Path, help="state directory of the local author daemon")
    source.add_argument("--package", type=Path, help="published binary package to replay")
    parser.add_argument("--snapshot-id", help="expected snapshot ID from the original build")
    parser.add_argument("--build-state", type=Path, required=True, help="state directory of a separate local daemon")
    parser.add_argument("--output", type=Path, required=True, help="new directory for the executable, library and binary package")
    parser.add_argument("--optimize", action="store_true", help="build both the library and driver at O3")
    args = parser.parse_args()
    if args.package is not None and not re.fullmatch(r"[0-9a-f]{64}", args.snapshot_id or ""):
        parser.error("--package requires the original 64-character --snapshot-id")
    if args.author_state is not None and args.snapshot_id is not None:
        parser.error("--snapshot-id is only used with --package")
    try:
        result = build(args.build_state, args.output, author_state=args.author_state, package=args.package,
                       snapshot=args.snapshot_id, optimize=args.optimize)
    except (OSError, ValueError, RuntimeError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"build_managed: {error}\n")
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
