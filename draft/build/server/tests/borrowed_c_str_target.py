"""Check the native C-string view and its affine borrow."""

import subprocess

from mcp_e2e import apply_request, local, scope, server


def build(client, name, body, *, succeeds=True):
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    plain = local("plain")
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        {"op": "set_version", "version": "1", "expected_version": None},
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
    let terminated = &[255u8, 120u8, 0u8];
    let mut owner: Allocation<U8> = match allocation::try_values(slice::len(terminated)) {
        Some(owner) => owner, None => return 1,
    };
    for byte in terminated {
        if let Err(_) = allocation::push(&mut owner, *byte) { return 2; }
    }
    let view = match slice::as_c_str(allocation::prefix(&owner)) {
        Some(view) => view, None => return 3,
    };
"""

USE_VIEW = """    let _live_view = view;
    0
}"""


def check_borrowed_c_str(executable, root):
    with server(executable, root / "c_str_state") as client:
        # The borrowed intrinsic has no owned-wrapper postcondition. Exercise
        # its checked Rust conversion independently of any syscall binding.
        validation = """    if let Some(_) = slice::as_c_str(&[]) { return 4; }
    if let Some(_) = slice::as_c_str(&[255u8, 120u8]) { return 5; }
    if let Some(_) = slice::as_c_str(&[255u8, 0u8, 120u8, 0u8]) { return 6; }
    if let None = slice::as_c_str(&[0u8]) { return 7; }

    let mut fixed = match allocation::try_bytes(3) {
        Some(owner) => owner, None => return 8,
    };
    let bytes = allocation::bytes_mut(&mut fixed);
    bytes[0] = 255u8;
    bytes[1] = 120u8;
    if let None = slice::as_c_str(bytes) { return 9; }
"""
        positive = build(client, "borrowed_c_str", SETUP + validation + USE_VIEW)
        subprocess.run([positive["artifact"]], check=True, timeout=10)
        for suffix, before_use, diagnostic in (
            ("owner_moved", "    let _released = allocation::into_values(owner);\n", "E0505"),
            ("owner_mutated", "    let _popped = allocation::pop(&mut owner);\n", "E0502"),
        ):
            error = build(client, f"borrowed_c_str_{suffix}",
                          SETUP + before_use + USE_VIEW, succeeds=False)
            assert error["code"] == "BuildFailed" and diagnostic in error["message"], error
