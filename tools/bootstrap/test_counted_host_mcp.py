"""Build one authored LLMLang caller of the counted C11 host through MCP."""

import argparse
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile


HERE = Path(__file__).resolve().parent
SERVER = HERE.parents[1] / "draft" / "build" / "server"
sys.path[:0] = [str(SERVER / "tests"), str(SERVER)]

from c_import_target import binding, declaration, file_digest
from libc_fixtures import EDITION, export, publish_package
from mcp_e2e import apply_request, local, server, shutdown_suite_daemons


BODY = """{
    let mut byte = 165u8;
    let count = unsafe {
        host_probe::read_byte(&mut byte as CMutPtr<U8>, 1u64)
    };
    if count == 0i64 {
        if byte == 165u8 { return 47; }
        return 1;
    }
    if count != 1i64 { return 2; }
    match unsafe { host_probe::write_byte(1i32, &byte as CConstPtr<U8>, 1u64) } {
        1i64 => 37,
        -28i64 => 49,
        _ => 3,
    }
}"""


def command(*args):
    print(shlex.join(map(str, args)), flush=True)
    subprocess.run(args, check=True, timeout=30)


def imported(name, symbol, archive, signature):
    function = declaration(name, symbol, archive)
    function["signature"] = signature
    function["c_import"].pop("signature")
    return function


def check_slice_refusal(client, archive):
    workspace = client.call("create_package", {"name": "host_slice_refusal", "language_version": EDITION})
    refused = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "slice", [
        {"op": "put_contract", "id": "plain", "rules": []},
        imported("read_slice", "llmlang_bootstrap_read", archive, 'unsafe (bytes: "&mut [U8]") -> I64'),
        *binding("read_slice", target=True),
    ]), succeeds=False)
    assert refused["code"] == "ValidationFailed", refused
    assert "unsupported C import type" in refused["message"], refused
    print(f"Linux borrowed slice refusal: {refused['message']}", flush=True)


def check_consumer(executable, work, level):
    obj = work / "counted_host.o"
    archive = work / "libcounted_host.a"
    source = HERE / "host-boundary" / "counted_host.c"
    command(os.environ.get("CC", "cc"), "-std=c11", "-D_POSIX_C_SOURCE=200809L",
            "-DLLMLANG_BOOTSTRAP_HOST_NO_ENTRY", "-pedantic-errors", "-Wall", "-Wextra",
            "-Werror", "-fPIC", f"-O{level}", "-c", source, "-o", obj)
    command("ar", "rcs", archive, obj)
    with server(executable, work) as client:
        if level == 0:
            check_slice_refusal(client, archive)
        package = publish_package(client.call, "host_probe", {}, [
            imported("read_byte", "llmlang_bootstrap_read", archive,
                     "unsafe (bytes: CMutPtr<U8>, capacity: U64) -> I64"),
            *binding("read_byte", target=True),
            imported("write_byte", "llmlang_bootstrap_write", archive,
                     "unsafe (stream: I32, bytes: CConstPtr<U8>, length: U64) -> I64"),
            *binding("write_byte", target=True),
            *export("main", "() -> ExitStatus", BODY),
            {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
        ])
        optimized = level == 3
        print(f"MCP build_package linux-x86_64 optimize={str(optimized).lower()}", flush=True)
        built = client.call("build_package", {
            "snapshot_id": package["snapshot_id"], "target": "linux-x86_64", "optimize": optimized,
            "native_archives": {file_digest(archive): str(archive)},
        })
        assert {entry["symbol"] for entry in built["native_imports"].values()} == {
            "llmlang_bootstrap_read", "llmlang_bootstrap_write",
        }, built
        for data, status in ((b"", 47), (b"\x00", 37), (b"\xff", 37)):
            child = subprocess.run([built["artifact"]], input=data, capture_output=True, timeout=5)
            assert (child.returncode, child.stdout, child.stderr) == (status, data, b""), child
            print(f"O{level} stdin={data.hex() or '<empty>'} stdout={child.stdout.hex() or '<empty>'}"
                  f" stderr=<empty> status={status}", flush=True)
        with open("/dev/full", "wb") as full:
            child = subprocess.run([built["artifact"]], input=b"\xff", stdout=full,
                                   stderr=subprocess.PIPE, timeout=5)
        assert (child.returncode, child.stderr) == (49, b""), child
        print(f"O{level} stdout=/dev/full stderr=<empty> status=49", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("daemon", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        try:
            for level in (0, 3):
                work = root / f"O{level}"
                work.mkdir(mode=0o700)
                check_consumer(args.daemon.resolve(strict=True), work, level)
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()
