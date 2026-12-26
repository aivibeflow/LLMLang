"""Exercise a bounded package-file read with the checked stdlib over MCP."""

import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile


HERE = Path(__file__).resolve().parent
SERVER = HERE.parents[1] / "draft" / "build" / "server"
sys.path[:0] = [str(SERVER / "tests"), str(SERVER)]

from libc_fixtures import PACKAGES, export, publish_package
from mcp_e2e import local, server, shutdown_suite_daemons


READ_ROW = """{
    let options = record::stdlib::OpenOptions {
        access: constant::stdlib::FileAccess::ReadOnly,
        creation: constant::stdlib::FileCreation::OpenExisting,
        truncate: false,
        append: false,
    };
    let mut file = match stdlib::io::open(path, options) {
        Ok(file) => file,
        Err(constant::stdlib::IoError::InvalidInput) => return 2i32,
        Err(constant::stdlib::IoError::NotFound) => return 3i32,
        Err(constant::stdlib::IoError::NotRegularFile) => return 4i32,
        Err(_) => return 7i32,
    };
    match stdlib::io::read_exact(&mut file, bytes) {
        Ok(()) => (),
        Err(error) => {
            return match error.cause {
                constant::stdlib::IoError::UnexpectedEof => 5i32,
                _ => 7i32,
            };
        }
    }
    let mut extra = [0u8; 1];
    match stdlib::io::read_exact(&mut file, &mut extra) {
        Ok(()) => 6i32,
        Err(error) => match error.cause {
            constant::stdlib::IoError::UnexpectedEof if error.transferred == 0u64 => 0i32,
            _ => 7i32,
        },
    }
}"""

BODY = r"""{
    let mut bytes = [0u8; EXTENT];
    if directory_read_probe::read_row(b"row-\xff\0suffix", &mut bytes) != 2i32 {
        return 8;
    }
    let status = directory_read_probe::read_row(b"row-\xff", &mut bytes);
    if status != 0i32 { return status; }
    let mut output = match stdlib::io::stdout() {
        Ok(output) => output,
        Err(_) => return 9,
    };
    match stdlib::io::write_all(&mut output, &bytes) {
        Ok(()) => 0,
        Err(_) => 9,
    }
}"""


def check_output(artifact, work, label, expected_status, expected_bytes=b""):
    result = subprocess.run([artifact], cwd=work, capture_output=True, timeout=5)
    assert (result.returncode, result.stdout, result.stderr) == (expected_status, expected_bytes, b""), (
        label, result,
    )


def check_directory_read(client, root):
    for dependency in ("builtin", "syscalls", "stdlib"):
        stdlib = client.call("import_package", {"path": str(PACKAGES / dependency)})
    original = (SERVER / "tests/fixtures/bootstrap_rust_compiller" / "package.json").read_bytes()
    assert original
    caller = publish_package(client.call, "directory_read_probe", {"stdlib": stdlib}, [
        *export("read_row", '(path: ByteSlice, bytes: "&mut [U8]") -> I32', READ_ROW),
        *export("main", "() -> ExitStatus", BODY.replace("EXTENT", str(len(original)))),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ])
    for level in (0, 3):
        built = client.call("build_package", {
            "snapshot_id": caller["snapshot_id"], "target": "linux-x86_64", "optimize": level == 3,
        })
        assert not built.get("native_imports"), built
        artifact = built["artifact"]
        work = root / f"O{level}"
        work.mkdir()
        row = work / os.fsdecode(b"row-\xff")
        check_output(artifact, work, "missing", 3)
        row.mkdir()
        check_output(artifact, work, "directory", 4)
        row.rmdir()
        os.mkfifo(row)
        check_output(artifact, work, "FIFO", 4)
        row.unlink()
        row.write_bytes(original[:-1])
        check_output(artifact, work, "short", 5)
        row.write_bytes(original + b"\x00")
        check_output(artifact, work, "long", 6)
        row.write_bytes(original)
        check_output(artifact, work, "exact", 0, original)
        target = work / "regular"
        row.rename(target)
        row.symlink_to(target.name)
        check_output(artifact, work, "final symlink follows the ordinary stdlib policy", 0, original)
        print(f"O{level}: {len(original)}-byte declaration preserved, malformed path and wrong sizes refused, "
              "final symlink followed", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("daemon", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        try:
            with server(args.daemon.resolve(strict=True), work) as client:
                check_directory_read(client, work)
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()
