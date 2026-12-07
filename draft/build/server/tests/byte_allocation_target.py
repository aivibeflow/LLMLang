"""Use a verified byte-prefix function on affine allocated storage."""

import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import apply_request, local, scope
import run_timing
from typed_allocation_transition import check_typed_push_transition


def publish_allocator(client):
    name = "byte_allocator"
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    plain = local("plain")
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
    ]
    for symbol, signature, body in (
        ("allocate", "(capacity: Usize) -> Option<ByteAllocation>", "{ allocation::try_bytes(capacity) }"),
        ("allocate_values", "(capacity: Usize) -> Option<Allocation<ByteAllocation>>",
         "{ allocation::try_values(capacity) }"),
        ("pop_on_exit", "(size: Usize) -> Option<ByteAllocation>", """{
    let mut values: Allocation<ByteAllocation> = match allocation::try_values(3) {
        Some(value) => value, None => return None,
    };
    for _ in 0..2 {
        let value = match allocation::try_bytes(size) {
            Some(value) => value, None => return None,
        };
        if let Err(_) = allocation::push(&mut values, value) { return None; }
    }
    allocation::pop(&mut values)
}"""),
        ("release", "(owner: ByteAllocation) -> Unit", "{ }"),
        ("fail_after_allocate", "(capacity: Usize) -> Option<ByteAllocation>", """{
    let _owner = match allocation::try_bytes(capacity) {
        Some(value) => value, None => return None,
    };
    return None;
}"""),
    ):
        interface = f"{symbol}_interface"
        operations.extend([
            {"op": "put_function", "id": symbol, "signature": signature,
             "canonical_body": body, "provided_contract": plain},
            {"op": "put_interface", "id": interface, "name": f"{name}.{symbol}",
             "public_contract": plain},
            {"op": "bind", "interface": local(interface), "implementation": local(symbol),
             "expected_implementation": None},
        ])
    edits = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, operations))
    return client.call("commit_workspace", scope(edits))


def build(client, name, allocator, storage, body, *, succeeds=True):
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    plain = local("plain")
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "byte_allocator", "version": allocator["version"],
         "expected_version": None},
        {"op": "pin_dependency", "name": "byte_storage", "version": storage["version"],
         "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
         "canonical_body": """{
    let mut owner: ByteAllocation = match byte_allocator::allocate(3) {
        Some(value) => value, None => return 1,
    };
""" + body + "}", "provided_contract": plain},
        {"op": "put_interface", "id": "entry", "name": f"{name}.main", "public_contract": plain},
        {"op": "bind", "interface": local("entry"), "implementation": local("main"),
         "expected_implementation": None},
    ]))
    committed = client.call("commit_workspace", scope(edited))
    return client.call("build_package", {
        "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
    }, succeeds=succeeds)


def check_deallocation(artifact, exports):
    allocate = exports["byte_allocator.allocate"]
    release = exports["byte_allocator.release"]
    fail = exports["byte_allocator.fail_after_allocate"]
    pop_on_exit = exports["byte_allocator.pop_on_exit"]
    with TemporaryDirectory() as directory:
        source = Path(directory, "count_releases.rs")
        executable = Path(directory, "count_releases")
        source.write_text(f"""
use std::alloc::{{GlobalAlloc, Layout, System}};
use std::sync::atomic::{{AtomicBool, AtomicUsize, Ordering::SeqCst}};
use llmlang_native::{{{allocate} as allocate, {release} as release, {fail} as fail,
                     {pop_on_exit} as pop_on_exit}};

const SIZE: usize = 15187;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static RELEASES: AtomicUsize = AtomicUsize::new(0);
static REFUSE: AtomicBool = AtomicBool::new(false);

struct Counted;
unsafe impl GlobalAlloc for Counted {{
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {{
        if layout.size() == SIZE && REFUSE.load(SeqCst) {{
            return std::ptr::null_mut();
        }}
        let address = System.alloc(layout);
        if layout.size() == SIZE && !address.is_null() {{ ALLOCS.fetch_add(1, SeqCst); }}
        address
    }}
    unsafe fn dealloc(&self, address: *mut u8, layout: Layout) {{
        if layout.size() == SIZE {{ RELEASES.fetch_add(1, SeqCst); }}
        System.dealloc(address, layout);
    }}
}}

#[global_allocator]
static GLOBAL: Counted = Counted;

fn main() {{
    let owner = allocate(SIZE).expect("allocation");
    assert_eq!(ALLOCS.load(SeqCst), 1);
    release(owner);
    assert_eq!(RELEASES.load(SeqCst), 1);
    assert!(fail(SIZE).is_none());
    assert_eq!(ALLOCS.load(SeqCst), 2);
    assert_eq!(RELEASES.load(SeqCst), 2);
    let popped = pop_on_exit(SIZE).expect("popped allocation");
    assert_eq!(ALLOCS.load(SeqCst), 4);
    assert_eq!(RELEASES.load(SeqCst), 3);
    drop(popped);
    assert_eq!(RELEASES.load(SeqCst), 4);
    REFUSE.store(true, SeqCst);
    assert!(allocate(SIZE).is_none());
    assert_eq!(ALLOCS.load(SeqCst), RELEASES.load(SeqCst));
}}
""", encoding="utf-8")
        compiler = os.environ.get("LLMLANG_REAL_RUSTC", os.environ.get("RUSTC", "rustc"))
        with run_timing.step("compiler", "rustc allocation harness"):
            subprocess.run(
                [compiler, "--edition=2021", "--extern", f"llmlang_native={artifact}",
                 str(source), "-o", str(executable)], check=True, timeout=30,
            )
        subprocess.run([executable], check=True, timeout=10)


def check_byte_allocation(client, storage):
    allocator = publish_allocator(client)
    positive = build(client, "byte_allocation_probe", allocator, storage, """
    let view = allocation::bytes_mut(&mut owner);
    if slice::len(view) != 3 || view != &[0u8, 0u8, 0u8] { return 2; }
    let prefix = byte_storage::append(view, 0, 0xffu8);
    let prefix = byte_storage::append(view, prefix, 0x80u8);
    if prefix != 2 || view != &[0xffu8, 0x80u8, 0u8] { return 3; }
    byte_allocator::release(owner);
    if let Some(_) = byte_allocator::allocate(18446744073709551615) { return 4; }
    0
""")
    subprocess.run([positive["artifact"]], check=True, timeout=10)

    for name, body, code in (
        ("allocation_double_release", """
    byte_allocator::release(owner);
    byte_allocator::release(owner);
    0
""", "E0382"),
        ("allocation_borrow_after_move", """
    byte_allocator::release(owner);
    let view = allocation::bytes_mut(&mut owner);
    if slice::len(view) != 3 { return 2; }
    0
""", "E0382"),
        ("allocation_release_with_live_borrow", """
    let view = allocation::bytes_mut(&mut owner);
    byte_allocator::release(owner);
    if slice::len(view) != 3 { return 2; }
    0
""", "E0505"),
        ("allocation_private_field", """
    let bytes = owner.0;
    if slice::len(bytes) != 3 { return 2; }
    0
""", "E0616"),
    ):
        error = build(client, name, allocator, storage, body, succeeds=False)
        assert error["code"] == "BuildFailed" and code in error["message"], error

    library = client.call("build_package", {
        "snapshot_id": allocator["snapshot_id"], "target": "linux-x86_64",
    })
    check_deallocation(library["artifact"], library["exports"])
    check_typed_push_transition()


    typed_setup = """
    let mut values: Allocation<ByteAllocation> = match byte_allocator::allocate_values(1) {
        Some(value) => value, None => return 2,
    };
"""
    positive = build(client, "typed_allocation_probe", allocator, storage, typed_setup + """
    if allocation::capacity(&values) != 1 || allocation::len(&values) != 0 ||
        slice::len(allocation::prefix(&values)) != 0 { return 3; }
    allocation::bytes_mut(&mut owner)[0] = 37u8;
    if let Err(_) = allocation::push(&mut values, owner) { return 4; }
    let mut extra = match byte_allocator::allocate(2) {
        Some(value) => value, None => return 5,
    };
    allocation::bytes_mut(&mut extra)[0] = 81u8;
    let mut extra = match allocation::push(&mut values, extra) {
        Ok(()) => return 6, Err(value) => value,
    };
    if allocation::bytes_mut(&mut extra) != &[81u8, 0u8] ||
        allocation::len(&values) != 1 ||
        slice::len(allocation::prefix(&values)) != 1 { return 7; }
    let mut popped = match allocation::pop(&mut values) {
        Some(value) => value, None => return 8,
    };
    if allocation::bytes_mut(&mut popped) != &[37u8, 0u8, 0u8] ||
        allocation::len(&values) != 0 ||
        slice::len(allocation::prefix(&values)) != 0 { return 9; }
    if let Some(_) = allocation::pop(&mut values) { return 10; }
    if let Some(_) = byte_allocator::allocate_values(18446744073709551615) { return 11; }
    0
""")
    subprocess.run([positive["artifact"]], check=True, timeout=10)

    for name, body, code in (
        ("typed_allocation_reuse_moved_value", """
    let _ = allocation::push(&mut values, owner);
    allocation::bytes_mut(&mut owner)[0] = 99u8;
    0
""", "E0382"),
        ("typed_allocation_mutate_borrowed_prefix", """
    let view = allocation::prefix(&values);
    let _ = allocation::push(&mut values, owner);
    if slice::len(view) != 0 { return 3; }
    0
""", "E0502"),
    ):
        error = build(client, name, allocator, storage, typed_setup + body, succeeds=False)
        assert error["code"] == "BuildFailed" and code in error["message"], error
