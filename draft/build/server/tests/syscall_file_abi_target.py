"""Check file syscall ABI from a package importing pinned syscall wrappers."""

import json
import os
from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, scope, server


PACKAGES = Path(__file__).resolve().parents[3] / "packages"

BODY = """{
    match stdlib::cstring_from_bytes(b"a\\0b") {
        Ok(_) => return 1,
        Err(_) => (),
    }
    let path = match stdlib::cstring_from_bytes(&args[0]) {
        Ok(value) => value,
        Err(_) => return 2,
    };
    let fd = unsafe { syscalls::openat(-100i32, path, 0i32, 0u16) };
    if fd < 0 { return 3; }
    let fd = fd as U32;
    let mut stat_words = [0u64; 18];
    let status = unsafe { syscalls::fstat(fd, &mut stat_words) };
    if status != 0 || (stat_words[3] as U32 & 0o170000u32) != 0o100000u32 {
        return 4;
    }
    let mut storage = [0x55u8; 8];
    let count = {
        let bytes = &mut storage[1..7];
        let length = slice::len(bytes);
        unsafe { syscalls::read(fd, bytes, length) }
    };
    if count != 6 || storage[0] != 0x55u8 || storage[7] != 0x55u8 { return 5; }
    if unsafe { syscalls::close(fd) } != 0 { return 6; }
    let bytes = &storage[1..7];
    if unsafe { syscalls::write(1u32, bytes, slice::len(bytes)) } != count {
        return 7;
    }
    0
}"""


def check_syscall_file_abi(executable, root, state, edition="2.5.8.1.1", packages=PACKAGES):
    pins = json.loads((packages / "stdlib" / "manifest.json").read_text())["dependencies"]
    dependencies = ("builtin", "syscalls", *sorted(set(pins) - {"builtin", "syscalls"}), "stdlib")
    # The author and reload blocks share the run's state directory: the
    # reload import of the just-committed snapshot is idempotent there, and
    # the snapshot equality assert compares content hashes, not catalogs.
    with server(executable, state) as client:
        operations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
        ]
        for name in dependencies:
            dependency = client.call("import_package", {"path": str(packages / name)})
            if name in {"syscalls", "stdlib"}:
                operations.append({"op": "pin_dependency", "name": name, "version": dependency["version"],
                                   "expected_version": None})
        operations.extend([
            {"op": "put_function", "id": "main", "signature": "(args: LaunchArgs) -> ExitStatus",
             "canonical_body": BODY, "provided_contract": local("plain")},
            {"op": "put_interface", "id": "entry", "name": "main", "public_contract": local("plain")},
            {"op": "bind", "interface": local("entry"), "implementation": local("main"),
             "expected_implementation": None},
        ])
        workspace = client.call("create_package", {"name": "syscall_file_abi", "language_version": edition})
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "abi", operations))
        snapshot = client.call("commit_workspace", scope(edited))
    path = os.fsencode(root) + b"/file-\xff"
    payload = b"\x00A\xffB\nC"
    with open(path, "wb") as target:
        target.write(payload)
    with server(executable, state) as client:
        for name in dependencies:
            client.call("import_package", {"path": str(packages / name)})
        reloaded = client.call("import_package", {"path": snapshot["package_path"]})
        assert reloaded["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": reloaded["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            run = subprocess.run([built["artifact"], path], capture_output=True, check=True, timeout=10)
            assert run.stdout == payload
