"""Publish stdlib.io and run native Mach-O I/O tests on Apple Silicon."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import resource
import signal
import subprocess
import tempfile

from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons
from stdlib_io_fixtures import check_stdio_fixture
from stdlib_io_packages import DARWIN_TARGET, DRAFT, EDITION, build_darwin_archive, publish

TARGET = "macos-aarch64"
OPERATIONS = ("open", "stdin", "stdout", "stderr", "read", "write", "seek", "close", "read_exact", "write_all")
BODY = """{
    if unsafe { macos_io_test::abs(-4i32) } != 4i32 { return 6; }
    let Ok(mut input) = stdlib::io::stdin() else { return 1; };
    let Ok(mut output) = stdlib::io::stdout() else { return 2; };
    let mut buf = [0u8; 4];
    match stdlib::io::read_exact(&mut input, &mut buf) {
        Ok(()) => (),
        Err(_) => return 3,
    }
    match stdlib::io::write_all(&mut output, &buf) {
        Ok(()) => (),
        Err(_) => return 4,
    }
    match stdlib::io::close(output) { Ok(()) => 0, Err(_) => 5 }
}"""


def publish_consumer(client, version, *, provider=None, symbol="abs", name="macos_io_test", executable=True):
    if provider is None:
        provider = {"abi": "macos-aarch64-c", "linkage": "system_library", "library": "System"}
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "stdlib", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "abs", "signature": "unsafe (value: I32) -> I32",
         "canonical_body": {"foreign": {"import": local("provider"), "symbol": symbol}},
         "provided_contract": local("plain"), **DARWIN_TARGET},
        {"op": "put_import", "id": "provider", "provider": provider},
        {"op": "put_interface", "id": "abs_api", "name": f"{name}.abs", "public_contract": local("plain")},
        {"op": "bind", "interface": local("abs_api"), "implementation": local("abs"),
         "expected_implementation": None, **DARWIN_TARGET},
    ]
    if executable:
        operations.extend([
            {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
             "canonical_body": BODY.replace("macos_io_test::abs", f"{name}::abs"),
             "provided_contract": local("plain")},
            {"op": "put_interface", "id": "entry", "name": "main", "public_contract": local("plain")},
            {"op": "bind", "interface": local("entry"), "implementation": local("main"),
             "expected_implementation": None},
            {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
        ])
    updated = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "io", operations))
    return client.call("commit_workspace", scope(updated))


def make_colliding_archive(work):
    source = work / "colliding.c"
    obj = work / "colliding.o"
    archive = work / "colliding.a"
    source.write_text("""
        #include <unistd.h>
        int fixture_abs(int value) { return value < 0 ? -value : value; }
        int close(int fd) { return fd; }
    """)
    subprocess.run(["clang", "-arch", "arm64", "-c", source, "-o", obj], check=True, timeout=30)
    subprocess.run(["ar", "crs", archive, obj], check=True, timeout=30)
    return archive


def check_import_storage(package, symbols):
    manifest = json.loads((package / "manifest.json").read_text())
    assert manifest["profile"] == "llmlang.spg.tables.v17", manifest
    assert (package / "imports.dump").is_file()
    assert (package / "imports.index.json").is_file()
    imports, = json.loads((package / "imports.json").read_text())
    assert set(imports) == {"importHash", "provider"}, imports
    functions = json.loads((package / "functions.json").read_text())
    referenced = set()
    for function in functions:
        assert "cImport" not in function and "importHash" not in function, function
        body = function["canonicalBody"]
        if "foreign" in body:
            assert set(body) == {"foreign"} and set(body["foreign"]) == {"importHash", "symbol"}, body
            assert body["foreign"]["importHash"] == imports["importHash"], body
            referenced.add(body["foreign"]["symbol"])
        else:
            assert set(body) == {"source"}, body
    assert referenced == set(symbols), functions


def limit_resources():
    signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
    resource.setrlimit(resource.RLIMIT_FSIZE, (4096, 4096))
    resource.setrlimit(resource.RLIMIT_NOFILE, (128, 128))


def check_library(built, package, work):
    work.mkdir()
    os.mkfifo(work / "fifo")
    exports = built["exports"]
    imports = [f"use llmlang_native::{exports['stdlib.io.' + name]} as {name};" for name in OPERATIONS]
    for table, identity, prefix in (
        ("structures", "structImplHash", "Record"),
        ("constants", "constantHash", "Constant"),
    ):
        for row in json.loads((package / f"{table}.json").read_text()):
            name = row.get("name") or row["canonicalDeclaration"]["name"]
            if name != "stdlib.DecimalDigits":
                imports.append(f"use llmlang_native::{prefix}_{row[identity]} as {name.split('.')[-1]};")
    fixture = Path(__file__).with_name("fixtures") / "stdlib_io.rs"
    harness = work / fixture.name
    harness.write_text("\n".join(imports) + "\n" + fixture.read_text())
    executable = work / "stdlib_io"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--cfg", "llmlang_raw_syscalls",
        "--cfg", "llmlang_package_enums", "--cfg", "llmlang_uninstrumented_syscalls",
        "--extern", f"llmlang_native={built['artifact']}", harness, "-o", executable,
    ], check=True, timeout=40)
    subprocess.run([executable], cwd=work, umask=0o027, preexec_fn=limit_resources, check=True, timeout=10)
    check_stdio_fixture(executable)
    read_end, write_end = os.pipe()
    os.close(read_end)
    try:
        subprocess.run([executable, "--broken-stdout"], stdout=write_end, check=True, timeout=10)
    finally:
        os.close(write_end)


def check_system_import_library(built, work):
    wrapper = built["exports"]["macos_io_lib.abs"]
    harness = work / "system_import.rs"
    harness.write_text(f"fn main() {{ assert_eq!(unsafe {{ llmlang_native::{wrapper}(-7) }}, 7); }}")
    executable = work / "system_import"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
        f"llmlang_native={built['artifact']}", harness, "-o", executable,
    ], check=True, timeout=40)
    subprocess.run([executable], check=True, timeout=10)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        parser.error("this test requires Apple Silicon macOS")

    with tempfile.TemporaryDirectory(prefix="llmlang-macos-io-") as directory:
        try:
            work = Path(directory)
            with server(args.server.resolve(), work / "server", timeout=300) as client:
                archive = work / "darwin_io.a"
                build_darwin_archive(archive)
                stdlib = publish(client.call, TARGET, archive=archive)
                consumer = publish_consumer(client, stdlib["version"])
                library = publish_consumer(client, stdlib["version"], name="macos_io_lib", executable=False)
                wrong_system = publish_consumer(client, stdlib["version"], name="wrong_system",
                                                provider={"abi": "macos-aarch64-c", "linkage": "system_library",
                                                          "library": "z"})
                colliding_archive = make_colliding_archive(work)
                archive_hash = sha256(colliding_archive.read_bytes()).hexdigest()
                colliding = publish_consumer(client, stdlib["version"], name="colliding_archive",
                                             provider={"abi": "macos-aarch64-c", "linkage": "static_archive",
                                                       "archive_sha256": archive_hash}, symbol="fixture_abs")

            package = Path(stdlib["package_path"])
            boundary = Path(stdlib["boundary_path"])
            check_import_storage(boundary, ("llmlang_darwin_" + name for name in
                                            ("open", "stream", "read", "write", "seek", "close")))
            check_import_storage(Path(consumer["package_path"]), ("abs",))
            with server(args.server.resolve(), work / "reload", timeout=300) as client:
                for dependency in (DRAFT / "packages" / "builtin", boundary):
                    client.call("import_package", {"path": str(dependency)})
                for snapshot in (stdlib, consumer, library, wrong_system, colliding):
                    loaded = client.call("import_package", {"path": snapshot["package_path"]})
                    assert loaded["snapshot_id"] == snapshot["snapshot_id"], loaded

                graph = client.call("inspect_spg", {
                    "snapshot_id": consumer["snapshot_id"], "mode": "raw", "include_record_graph": True,
                })
                functions = graph["tables"]["functions"]
                assert any("source" in row["canonicalBody"] for row in functions.values()), functions
                imported, = (row["canonicalBody"]["foreign"] for row in functions.values()
                             if "foreign" in row["canonicalBody"])
                assert imported["symbol"] == "abs"
                assert imported["importHash"] in graph["tables"]["imports"]
                assert any(edge["relation"] == "Import" and edge["target"]["table"] == "imports"
                           for edge in graph["record_graph"]["edges"]), graph["record_graph"]

                missing_archive = client.call("build_package", {
                    "snapshot_id": consumer["snapshot_id"], "target": TARGET,
                }, succeeds=False)
                assert "missing C import archive" in missing_archive["message"], missing_archive
                wrong_archive = work / "wrong.a"
                wrong_archive.write_bytes(b"not the pinned archive")
                wrong_digest = client.call("build_package", {
                    "snapshot_id": consumer["snapshot_id"], "target": TARGET,
                    "native_archives": {digest: str(wrong_archive) for digest in stdlib["native_archives"]},
                }, succeeds=False)
                assert "SHA-256 mismatch" in wrong_digest["message"], wrong_digest

                wrong_library = client.call("build_package", {
                    "snapshot_id": wrong_system["snapshot_id"], "target": TARGET,
                    "native_archives": stdlib["native_archives"],
                }, succeeds=False)
                assert "cannot resolve C imports from macOS system library z" in wrong_library["message"], wrong_library
                collision = client.call("build_package", {
                    "snapshot_id": colliding["snapshot_id"], "target": TARGET,
                    "native_archives": {**stdlib["native_archives"], archive_hash: str(colliding_archive)},
                }, succeeds=False)
                assert "references _close" in collision["message"], collision
                assert "which is also defined by archive" in collision["message"], collision

                for optimize in (False, True):
                    def build(package):
                        return client.call("build_package", {
                            "snapshot_id": package["snapshot_id"], "target": TARGET, "optimize": optimize,
                            "native_archives": stdlib["native_archives"],
                        })

                    artifacts = work / str(optimize)
                    check_library(build(stdlib), package, artifacts)
                    check_system_import_library(build(library), artifacts)
                    built = build(consumer)
                    assert any(entry.get("library") == "System" and entry["symbol"] == "abs"
                               for entry in built["native_imports"].values()), built
                    artifact = built["artifact"]
                    sample = b"\x00\xffA\n"
                    output = subprocess.run([artifact], input=sample, capture_output=True, check=True, timeout=10)
                    assert (output.stdout, output.stderr) == (sample, b""), output
                    early_eof = subprocess.run([artifact], input=sample[:2], capture_output=True, timeout=10)
                    assert (early_eof.returncode, early_eof.stdout, early_eof.stderr) == (3, b"", b""), early_eof
        finally:
            shutdown_suite_daemons()
    print("Passed macOS stdlib.io checks for both build modes.")


if __name__ == "__main__":
    main()
