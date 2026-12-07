"""Check borrowed C-string validation and storage lifetime at a native call."""

import os
from pathlib import Path
import subprocess

from mcp_e2e import DRAFT, apply_request, local, scope, server


def build(client, syscalls, name, body, *, succeeds=True):
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    plain = local("plain")
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "syscalls", "version": syscalls["version"],
         "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
         "canonical_body": body, "provided_contract": plain},
        {"op": "put_interface", "id": "entry", "name": f"{name}.main", "public_contract": plain},
        {"op": "bind", "interface": local("entry"), "implementation": local("main"),
         "expected_implementation": None},
    ]))
    committed = client.call("commit_workspace", scope(edited))
    return client.call("build_package", {
        "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
    }, succeeds=succeeds)


SETUP = """{
    let bytes = &[255u8, 120u8];
    let mut owner: Allocation<U8> = match allocation::try_values(slice::len(bytes) + 1) {
        Some(owner) => owner, None => return 1,
    };
    for index in 0..slice::len(bytes) {
        let byte = bytes[index];
        if byte == 0u8 { return 2; }
        if let Err(_) = allocation::push(&mut owner, byte) { return 3; }
    }
    if let Err(_) = allocation::push(&mut owner, 0u8) { return 4; }
    let path = match slice::as_c_str(allocation::prefix(&owner)) {
        Some(path) => path, None => return 5,
    };
"""

USE_PATH = """    let descriptor = unsafe { syscalls::openat(-100i32, path, 0i32, 0u16) };
    if descriptor < 0 { return 6; }
    0
}"""


def check_borrowed_c_str(executable, root):
    cwd = root / "c_str_call"
    cwd.mkdir()
    with open(os.fsencode(cwd) + b"/\xffx", "wb") as file:
        file.write(b"bytes")
    with server(executable, root / "c_str_state") as client:
        for dependency in ("builtin", "syscalls"):
            syscalls = client.call("import_package", {"path": str(DRAFT / "packages" / dependency)})
        validation = """    if let Some(_) = slice::as_c_str(&[]) { return 7; }
    if let Some(_) = slice::as_c_str(&[255u8, 120u8]) { return 8; }
    if let Some(_) = slice::as_c_str(&[255u8, 0u8, 120u8, 0u8]) { return 9; }
    if let Some(_) = slice::as_c_str(&[0u8, 0u8]) { return 10; }
    if let None = slice::as_c_str(&[0u8]) { return 11; }
"""
        positive = build(client, syscalls, "borrowed_c_str", SETUP + validation + USE_PATH)
        subprocess.run([positive["artifact"]], cwd=cwd, check=True, timeout=10)
        fixed_storage = """{
    let mut owner = match allocation::try_bytes(3) {
        Some(owner) => owner, None => return 1,
    };
    let bytes = allocation::bytes_mut(&mut owner);
    bytes[0] = 255u8;
    bytes[1] = 120u8;
    let path = match slice::as_c_str(bytes) {
        Some(path) => path, None => return 5,
    };
"""
        fixed = build(client, syscalls, "borrowed_c_str_fixed", fixed_storage + USE_PATH)
        subprocess.run([fixed["artifact"]], cwd=cwd, check=True, timeout=10)
        for suffix, body, diagnostic in (
            ("owner_moved", SETUP + "    let _released = allocation::into_values(owner);\n" + USE_PATH, "E0505"),
            ("owner_mutated", SETUP + "    let _popped = allocation::pop(&mut owner);\n" + USE_PATH, "E0502"),
            ("mutable_later_operand", SETUP + USE_PATH.replace(
                "path, 0i32", "path, { let _popped = allocation::pop(&mut owner); 0i32 }",
            ), "E0502"),
            ("unvalidated_slice", SETUP + USE_PATH.replace("path, ", "bytes, "), "E0277"),
        ):
            error = build(client, syscalls, f"borrowed_c_str_{suffix}",
                          body, succeeds=False)
            assert error["code"] == "BuildFailed" and diagnostic in error["message"], error
