"""Compare a package-authored owned C string with the historical Rust ABI."""

import os
from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, scope, server


FIRST_BYTE = """{
    let mut index: Usize = 0;
    let length = slice::len(bytes);
    while index < length {
        if bytes[index] == needle { return Some(index); }
        index = index + 1;
    }
    None
}"""


def first_byte_declarations(name, body=FIRST_BYTE):
    contract = local("first_byte_contract")
    return [
        {"op": "put_contract", "id": "first_byte_contract", "rules": [
            {"kind": "ensures", "predicate": "first_byte(bytes, needle)"},
        ]},
        {"op": "put_function", "id": "first_byte", "signature": "(bytes: ByteSlice, needle: U8) -> Option<Usize>",
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": "first_byte_api", "name": f"{name}.first_byte",
         "public_contract": contract},
        {"op": "bind", "interface": local("first_byte_api"), "implementation": local("first_byte"),
         "expected_implementation": None},
    ]


COPY = """{
    let mut buffer: Allocation<U8> = allocation::values(slice::len(input) + 1);
    let nul_position = owned_c_string::first_byte(input, 0u8);
    for index in 0..slice::len(input) {
        let _ = allocation::push(&mut buffer, input[index]);
    }
    match nul_position {
        Some(position) => c_string::nul_error(buffer, position),
        None => {
            let _ = allocation::push(&mut buffer, 0u8);
            c_string::from_terminated(buffer)
        }
    }
}"""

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

fn compare(input: &[u8]) {
    match (CString::new(input), package_copy(input)) {
        (Ok(expected), Ok(actual)) => {
            assert_eq!(expected.as_bytes_with_nul(), actual.as_bytes_with_nul());
        }
        (Err(expected), Err(actual)) => {
            assert_eq!(expected.nul_position(), actual.nul_position());
            let expected_bytes = expected.into_vec();
            let actual_bytes = actual.into_vec();
            assert_eq!(expected_bytes, actual_bytes);
            assert_eq!(expected_bytes.capacity(), actual_bytes.capacity());
        }
        _ => panic!("package changed the C-string result"),
    }
}

fn check_transferred_buffer() {
    let mut input = [255u8; TRANSFER_SIZE - 1];
    let count = COUNT.load(Ordering::Relaxed);
    let valid = package_copy(&input).expect("no embedded NUL");
    assert_eq!(COUNT.load(Ordering::Relaxed), count + 1);
    assert_eq!(valid.as_ptr() as usize, LAST_ADDRESS.load(Ordering::Relaxed));

    input[33] = 0;
    let invalid = package_copy(&input).expect_err("embedded NUL");
    assert_eq!(invalid.nul_position(), 33);
    let original = invalid.into_vec();
    assert_eq!(COUNT.load(Ordering::Relaxed), count + 2);
    assert_eq!(original.as_ptr() as usize, LAST_ADDRESS.load(Ordering::Relaxed));
    assert_eq!(original, input);
}

fn main() {
    match std::env::args().nth(1).as_deref() {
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
        None => {
            check_transferred_buffer();
            for length in 0..=5 {
                for mut choice in 0usize..4usize.pow(length as u32) {
                    let mut input = [0u8; 5];
                    for byte in &mut input[..length] {
                        *byte = [0u8, 41u8, 128u8, 255u8][choice % 4];
                        choice /= 4;
                    }
                    compare(&input[..length]);
                }
            }
        }
        Some(mode) => panic!("unknown test mode: {mode}"),
    }
}
"""


def check_first_byte_rejections(client):
    for name, body in (
        ("wrong_byte", FIRST_BYTE.replace("== needle", "!= needle")),
        ("wrong_position", FIRST_BYTE.replace("Some(index)", "Some(index + 1)")),
        ("skipped_byte", FIRST_BYTE.replace("index = index + 1", "index = index + 2")),
    ):
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        declarations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            *first_byte_declarations(name, body),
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


def check_owned_c_string(executable, root):
    name = "owned_c_string"
    plain = local("plain")
    with server(executable, root / "owned-c-string-author") as client:
        check_first_byte_rejections(client)
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        declarations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            *first_byte_declarations(name),
        ]
        for symbol, signature, body in (
            ("from_bytes", "(input: ByteSlice) -> CStringResult", COPY),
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
        assert {"body_conformance", "public_refinement", "call_refinement"} == {
            rule["kind"] for rule in checked
        } and all(rule["status"] == "VERIFIED" for rule in checked), checked
        snapshot = client.call("commit_workspace", scope(applied))
    with server(executable, root / "owned-c-string-fresh") as client:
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
            body = HARNESS.replace("COPY", exports[f"{name}.from_bytes"])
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
