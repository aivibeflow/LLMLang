"""Verify the owned C-string wrapper and check its Rust ABI boundaries."""

import os
import subprocess

from mcp_e2e import DRAFT, apply_request, local, scope, server
from stdlib_io_packages import (
    COPY_BYTES_BODY, FIRST_BYTE, c_string_declarations, copy_bytes_declarations, first_byte_declarations,
    owned_c_string_body,
)


HARNESS = """
use std::alloc::{GlobalAlloc, Layout, System};
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use llmlang_native::{COPY as package_copy, BAD_INDEX as bad_index, BAD_TERMINATOR as bad_terminator};

const TRANSFER_SIZE: usize = 1037;
const REFUSE_SIZE: usize = 17391;
static REFUSE: AtomicBool = AtomicBool::new(false);
static COUNT: AtomicUsize = AtomicUsize::new(0);
static LAST_ADDRESS: AtomicUsize = AtomicUsize::new(0);

struct SelectiveAllocator;

unsafe impl GlobalAlloc for SelectiveAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.size() == REFUSE_SIZE && REFUSE.load(Ordering::Relaxed) {
            return std::ptr::null_mut();
        }
        let address = System.alloc(layout);
        if layout.size() == TRANSFER_SIZE {
            COUNT.fetch_add(1, Ordering::Relaxed);
            LAST_ADDRESS.store(address as usize, Ordering::Relaxed);
        }
        address
    }

    unsafe fn dealloc(&self, address: *mut u8, layout: Layout) {
        System.dealloc(address, layout)
    }
}

#[global_allocator]
static ALLOCATOR: SelectiveAllocator = SelectiveAllocator;

fn check_transferred_buffer() {
    let mut input = [255u8; TRANSFER_SIZE - 1];
    let count = COUNT.load(Ordering::Relaxed);
    let valid = package_copy(&input).expect("no embedded NUL");
    assert_eq!(COUNT.load(Ordering::Relaxed), count + 1);
    assert_eq!(valid.as_ptr() as usize, LAST_ADDRESS.load(Ordering::Relaxed));

    input[33] = 0;
    let invalid = package_copy(&input).expect_err("embedded NUL");
    let original = invalid.into_vec();
    assert_eq!(COUNT.load(Ordering::Relaxed), count + 2);
    assert_eq!(original.as_ptr() as usize, LAST_ADDRESS.load(Ordering::Relaxed));
    let legacy_capacity = CString::new(&input[..]).unwrap_err().into_vec().capacity();
    assert_eq!(original.capacity(), legacy_capacity);
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        // These modes call the native conversion guards outside the proved wrapper.
        Some("bad-index") => {
            let _ = bad_index();
        }
        Some("bad-terminator") => {
            let _ = bad_terminator();
        }
        Some("package-oom") | Some("legacy-oom") => {
            let mode = std::env::args().nth(1).unwrap();
            let input = [255u8; REFUSE_SIZE - 1];
            REFUSE.store(true, Ordering::Relaxed);
            if mode == "package-oom" {
                assert!(package_copy(&input).is_ok());
            } else {
                assert!(CString::new(&input[..]).is_ok());
            }
        }
        None => check_transferred_buffer(),
        Some(mode) => panic!("unknown test mode: {mode}"),
    }
}
"""


def check_first_byte_rejections(client):
    candidates = [
        (name, first_byte_declarations(name, body))
        for name, body in (
            ("wrong_byte", FIRST_BYTE.replace("== needle", "!= needle")),
            ("wrong_position", FIRST_BYTE.replace("Some(index)", "Some(index + 1)")),
            ("skipped_byte", FIRST_BYTE.replace("index = index + 1", "index = index + 2")),
        )
    ]
    candidates.append(("wrong_copy", copy_bytes_declarations(
        COPY_BYTES_BODY.replace("output, *byte", "output, 1u8"), package_name="wrong_copy",
    )))
    for name, operations in candidates:
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        declarations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            *operations,
        ]
        applied = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, name, declarations,
        ))
        failure = client.call("commit_workspace", scope(applied), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        checks = failure["verification"]["report"]["report"]["sequence_checks"]
        assert len(checks) == 2 and all(
            item.get("reason") == "a verification condition has a countermodel" for item in checks
        ), checks


def check_wrapper_rejections(client, builtin):
    for suffix, before, after in (
        ("capacity", "slice::len(input) + 1", "slice::len(input) + 0"),
        ("needle", "first_byte(input, 0u8)", "first_byte(input, 1u8)"),
        ("index", "nul_error(buffer, position)", "nul_error(buffer, position + 1)"),
        ("terminator", "&[0u8]", "&[1u8]"),
    ):
        name = f"wrong_owned_c_string_{suffix}"
        source = owned_c_string_body(name)
        assert source.count(before) == 1
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        operations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
             "expected_version": None},
            *first_byte_declarations(name),
            *copy_bytes_declarations(package_name=name),
            *c_string_declarations(name, source.replace(before, after)),
        ]
        applied = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, name, operations,
        ))
        failure = client.call("commit_workspace", scope(applied), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        checks = failure["verification"]["report"]["report"]["sequence_checks"]
        rejected = [item for item in checks if item["predicate"] == "owns_c_string(input)"]
        assert {item["kind"] for item in rejected} == {"body_conformance", "public_refinement"}, rejected
        assert all(item.get("reason") == "a verification condition has a countermodel" for item in rejected), rejected


def check_wrapper_provider_receipt(client, builtin):
    name = "owned_c_string_without_provider_proof"
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
         "expected_version": None},
        *first_byte_declarations(name, "{ None }"),
        *copy_bytes_declarations(package_name=name),
        *c_string_declarations(name),
    ]
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, name, operations,
    ))
    failure = client.call("commit_workspace", scope(edited), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    checks = failure["verification"]["report"]["report"]["sequence_checks"]
    wrapper = [item for item in checks if item["predicate"] == "owns_c_string(input)"]
    assert {item["kind"] for item in wrapper} == {"body_conformance", "public_refinement"}, wrapper
    assert all(item.get("reason") == "a required C-string provider lacks an exact body proof"
               for item in wrapper), wrapper


def check_owned_c_string(executable, root):
    name = "owned_c_string"
    plain = local("plain")
    with server(executable, root / "owned-c-string-author") as client:
        check_first_byte_rejections(client)
        builtin = client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
        check_wrapper_rejections(client, builtin)
        check_wrapper_provider_receipt(client, builtin)
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        declarations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            *first_byte_declarations(name),
            *copy_bytes_declarations(package_name=name),
            *c_string_declarations(name),
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"],
             "expected_version": None},
        ]
        for symbol, signature, body in (
            ("bad_index", "() -> CStringResult", """{
                let mut buffer: Allocation<U8> = allocation::values(2);
                let _ = allocation::push(&mut buffer, 0u8);
                let _ = allocation::push(&mut buffer, 0u8);
                c_string::nul_error(buffer, 1)
            }"""),
            ("bad_terminator", "() -> CStringResult", """{
                let mut buffer: Allocation<U8> = allocation::values(1);
                let _ = allocation::push(&mut buffer, 255u8);
                c_string::from_terminated(buffer)
            }"""),
        ):
            declarations.extend([
                {"op": "put_function", "id": symbol, "signature": signature,
                 "canonical_body": body, "provided_contract": plain},
                {"op": "put_interface", "id": f"{symbol}_api", "name": f"{name}.{symbol}",
                 "public_contract": plain},
                {"op": "bind", "interface": local(f"{symbol}_api"), "implementation": local(symbol),
                 "expected_implementation": None},
            ])
        applied = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, name, declarations,
        ))
        verification = client.call("verify_workspace", scope(applied))["report"]
        assert verification["ok"], verification
        checked = verification["report"]["sequence_checks"]
        for predicate in ("first_byte(bytes, needle)", "appends_bytes_within_capacity(output, input)"):
            evidence = [rule for rule in checked if rule["predicate"] == predicate]
            assert {"body_conformance", "public_refinement", "call_refinement"} == {
                rule["kind"] for rule in evidence
            } and all(rule["status"] == "VERIFIED" for rule in evidence), evidence
        wrapper = [rule for rule in checked if rule["predicate"] == "owns_c_string(input)"]
        assert {rule["kind"] for rule in wrapper} == {"body_conformance", "public_refinement"}, wrapper
        assert all(rule["status"] == "VERIFIED" and len(rule["c_string_providers"]) == 2 for rule in wrapper), wrapper
        snapshot = client.call("commit_workspace", scope(applied))
    with server(executable, root / "owned-c-string-fresh") as client:
        client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
        imported = client.call("import_package", {"path": snapshot["package_path"]})
        assert imported["snapshot_id"] == snapshot["snapshot_id"]
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            compiler = os.environ.get("LLMLANG_REAL_RUSTC", os.environ.get("RUSTC", "rustc"))
            source = root / "check_owned_c_string.rs"
            probe = root / f"check_owned_c_string_{optimize}"
            exports = built["exports"]
            body = HARNESS.replace("COPY", exports[f"{name}.cstring_from_bytes"])
            body = body.replace("BAD_INDEX", exports[f"{name}.bad_index"])
            body = body.replace("BAD_TERMINATOR", exports[f"{name}.bad_terminator"])
            source.write_text(body, encoding="utf-8")
            subprocess.run(
                [compiler, "--edition=2021", "--extern", f'llmlang_native={built["artifact"]}',
                 str(source), "-o", str(probe)], check=True, timeout=30,
            )
            subprocess.run([probe], check=True, timeout=10)
            for mode, diagnostic in (
                ("bad-index", b"must identify the first NUL"),
                ("bad-terminator", b"must have exactly one final NUL"),
                ("package-oom", b"memory allocation of 17391 bytes failed"),
                ("legacy-oom", b"memory allocation of 17391 bytes failed"),
            ):
                check = subprocess.run([probe, mode], cwd=root, capture_output=True, timeout=10)
                assert check.returncode != 0 and diagnostic in check.stderr, (mode, check)
