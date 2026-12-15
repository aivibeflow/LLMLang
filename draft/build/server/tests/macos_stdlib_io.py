"""Publish stdlib.io and run native Mach-O I/O tests on Apple Silicon."""

import argparse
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
from stdlib_io_packages import DARWIN_TARGET, DRAFT, EDITION, publish

TARGET = "macos-aarch64"
SYSTEM_PROVIDER = {"abi": "macos-aarch64-c", "linkage": "system_library", "library": "System"}
IO_SYMBOLS = {"__error", "close", "fcntl", "fstat", "lseek", "open", "read", "stat", "write"}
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


def make_archive(work, name, *, colliding=False):
    source = work / f"{name}.c"
    obj = work / f"{name}.o"
    archive = work / f"lib{name}.a"
    source.write_text("""
        #include <unistd.h>
        int fixture_abs(int value) { return value < 0 ? -value : value; }
    """ + ("int close(int fd) { return fd; }\n" if colliding else ""))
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
    assert imports["provider"] == SYSTEM_PROVIDER, imports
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


def check_invalid_foreign_abi(client):
    workspace = client.call("create_package", {"name": "bad_darwin_abi", "language_version": EDITION})
    for case, signature, abi, diagnostic in (
        ("unpromoted", "(fd: I32, command: I32, value: U16) -> I32",
         {"variadic_after": 2}, "explicitly promoted"),
        ("not_a_buffer", "(fd: I32) -> I32", {"pointer_only": [0]}, "borrowed scalar slice"),
    ):
        rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, case, [
            {"op": "put_import", "id": "system", "provider": SYSTEM_PROVIDER},
            {"op": "put_contract", "id": "abi", "rules": [{"kind": "foreign_abi", "predicate": abi}]},
            {"op": "put_function", "id": "wrong", "signature": "unsafe " + signature,
             "canonical_body": {"foreign": {"import": local("system"), "symbol": "fcntl"}},
             "provided_contract": local("abi"), **DARWIN_TARGET},
        ]), succeeds=False)
        assert diagnostic in rejected["message"], rejected


def check_sdk_layout():
    subprocess.run(["clang", "-arch", "arm64", "-x", "c", "-fsyntax-only", "-"], input="""
#include <fcntl.h>
#include <limits.h>
#include <stddef.h>
#include <sys/stat.h>
#include <unistd.h>
_Static_assert(sizeof(struct stat) == 144 && _Alignof(struct stat) == 8, "stat storage");
_Static_assert(offsetof(struct stat, st_mode) == 4 && sizeof(mode_t) == 2, "st_mode");
_Static_assert(sizeof(off_t) == 8 && sizeof(ssize_t) == 8, "I/O result width");
_Static_assert(PATH_MAX == 1024 && INT_MAX == 2147483647, "path and transfer limits");
_Static_assert((O_CLOEXEC | O_NOCTTY | O_NONBLOCK) == 0x01020004, "open safety flags");
_Static_assert(O_CREAT == 0x200 && O_EXCL == 0x800 && O_TRUNC == 0x400 && O_APPEND == 8, "open options");
_Static_assert(F_DUPFD_CLOEXEC == 67 && F_GETFL == 3, "fcntl commands");
""", text=True, check=True, timeout=15)


def check_library(built, package, work):
    work.mkdir()
    os.mkfifo(work / "fifo")
    exports = built["exports"]
    imports = [f"use llmlang_native::{exports['stdlib.io.' + name]} as {name};" for name in OPERATIONS]
    version = json.loads((package / "package.json").read_text())["selection"]["version"]
    selected, = (row["versionHash"] for row in json.loads((package / "versions.json").read_text())
                 if row["version"] == version)
    file_impl, = (row["structImplHash"] for row in json.loads((package / "structure_bindings.json").read_text())
                  if row["versionHash"] == selected and row["name"] == "stdlib.File"
                  and (row["arch"], row["os"]) == ("aarch64", "macos"))
    for table, identity, prefix in (
        ("structures", "structImplHash", "Record"),
        ("constants", "constantHash", "Constant"),
    ):
        for row in json.loads((package / f"{table}.json").read_text()):
            name = row.get("name") or row["canonicalDeclaration"]["name"]
            if name == "stdlib.File" and row[identity] != file_impl:
                continue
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
    undefined = subprocess.check_output(["nm", "-u", executable], text=True, timeout=10)
    assert "llmlang_darwin_" not in undefined, undefined
    subprocess.run([executable], cwd=work, umask=0o027, preexec_fn=limit_resources, check=True, timeout=10)
    check_stdio_fixture(executable)
    read_end, write_end = os.pipe()
    os.close(read_end)
    try:
        subprocess.run([executable, "--broken-stdout"], stdout=write_end, check=True, timeout=10)
    finally:
        os.close(write_end)


def check_import_library(built, work, package):
    wrapper = built["exports"][f"{package}.abs"]
    harness = work / "system_import.rs"
    harness.write_text(f"fn main() {{ assert_eq!(unsafe {{ llmlang_native::{wrapper}(-7) }}, 7); }}")
    executable = work / "system_import"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
        f"llmlang_native={built['artifact']}", harness, "-o", executable,
    ], check=True, timeout=40)
    subprocess.run([executable], check=True, timeout=10)


def check_shipped_hello(executable, state):
    packages = DRAFT / "packages"
    with server(executable, state) as client:
        boundary = packages / "darwin_io"
        check_import_storage(boundary, IO_SYMBOLS)
        for dependency in (packages / "builtin", packages / "syscalls", boundary,
                           packages / "stdlib"):
            client.call("import_package", {"path": str(dependency)})
        hello = DRAFT / "examples" / "0001-hello-world"
        imported = client.call("import_package", {"path": str(hello)})
        assert imported["snapshot_id"] == json.loads((hello / "package.json").read_text())["snapshot_id"]
        built = client.call("build_package", {"snapshot_id": imported["snapshot_id"], "target": TARGET})
        assert {entry["library"] for entry in built["native_imports"].values()} == {"System"}
        result = subprocess.run([built["artifact"]], capture_output=True, check=True, timeout=10)
        assert result.stdout == b"Hello, world!\n" and result.stderr == b""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--unified-variadic", action="store_true",
                        help="run only the System ABI smoke with the unified-conformance server")
    args = parser.parse_args()
    if (platform.system(), platform.machine()) != ("Darwin", "arm64"):
        parser.error("this test requires Apple Silicon macOS")

    if args.unified_variadic:
        from macos_unified_variadic import check_unified_variadic

        with tempfile.TemporaryDirectory(prefix="llmlang-macos-unified-") as directory:
            try:
                check_unified_variadic(args.server.resolve(), Path(directory))
            finally:
                shutdown_suite_daemons()
        return

    check_sdk_layout()
    with tempfile.TemporaryDirectory(prefix="llmlang-macos-io-") as directory:
        try:
            work = Path(directory)
            check_shipped_hello(args.server.resolve(), work / "shipped")
            with server(args.server.resolve(), work / "server", timeout=300) as client:
                check_invalid_foreign_abi(client)
                stdlib = publish(client.call)
                consumer = publish_consumer(client, stdlib["version"])
                library = publish_consumer(client, stdlib["version"], name="macos_io_lib", executable=False)
                wrong_system = publish_consumer(client, stdlib["version"], name="wrong_system",
                                                provider={"abi": "macos-aarch64-c", "linkage": "system_library",
                                                          "library": "z"})
                colliding_archive = make_archive(work, "colliding", colliding=True)
                colliding = publish_consumer(client, stdlib["version"], name="colliding_archive",
                                             provider={"abi": "macos-aarch64-c", "linkage": "static_archive",
                                                       "library": "colliding"}, symbol="fixture_abs")
                static_archive = make_archive(work, "named_static")
                static_library = publish_consumer(
                    client, stdlib["version"], name="macos_static_lib", executable=False,
                    provider={"abi": "macos-aarch64-c", "linkage": "static_archive", "library": "named_static"},
                    symbol="fixture_abs",
                )

            package = Path(stdlib["package_path"])
            boundary = Path(stdlib["boundary_path"])
            check_import_storage(boundary, IO_SYMBOLS)
            check_import_storage(Path(consumer["package_path"]), ("abs",))
            with server(args.server.resolve(), work / "reload", timeout=300) as client:
                for dependency in (DRAFT / "packages" / "builtin", DRAFT / "packages" / "syscalls", boundary):
                    client.call("import_package", {"path": str(dependency)})
                for snapshot in (stdlib, consumer, library, wrong_system, colliding, static_library):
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

                wrong_library = client.call("build_package", {
                    "snapshot_id": wrong_system["snapshot_id"], "target": TARGET,
                }, succeeds=False)
                assert "cannot resolve C imports from macOS system library z" in wrong_library["message"], wrong_library
                static_request = {"snapshot_id": static_library["snapshot_id"], "target": TARGET}
                obsolete_request = client.call("build_package", {
                    **static_request, "native_archives": {},
                }, succeeds=False)
                assert "native_archives" in obsolete_request["message"], obsolete_request
                missing = client.call("build_package", static_request, succeeds=False)
                assert "missing C import archive libnamed_static.a" in missing["message"], missing
                client.install_archives(colliding_archive, static_archive, target=TARGET)
                named_static = client.call("build_package", static_request)
                provider, = named_static["native_imports"].values()
                assert provider["library"] == "named_static" and provider["linkage"] == "static_archive", provider
                static_work = work / "static"
                static_work.mkdir()
                check_import_library(named_static, static_work, "macos_static_lib")
                collision = client.call("build_package", {
                    "snapshot_id": colliding["snapshot_id"], "target": TARGET,
                }, succeeds=False)
                assert "C import symbol close is also defined by archive" in collision["message"], collision

                for optimize in (False, True):
                    def build(package):
                        return client.call("build_package", {
                            "snapshot_id": package["snapshot_id"], "target": TARGET, "optimize": optimize,
                        })

                    stdlib_artifact = build(stdlib)
                    imports = stdlib_artifact["native_imports"].values()
                    assert {entry["symbol"] for entry in imports} == IO_SYMBOLS, stdlib_artifact
                    assert all(entry["library"] == "System" for entry in imports), stdlib_artifact
                    artifacts = work / str(optimize)
                    check_library(stdlib_artifact, package, artifacts)
                    check_import_library(build(library), artifacts, "macos_io_lib")
                    built = build(consumer)
                    assert any(entry.get("library") == "System" and entry["symbol"] == "abs"
                               for entry in built["native_imports"].values()), built
                    artifact = built["artifact"]
                    undefined = subprocess.check_output(["nm", "-u", artifact], text=True, timeout=10)
                    assert "llmlang_darwin_" not in undefined, undefined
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
