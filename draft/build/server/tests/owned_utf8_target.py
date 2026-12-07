"""Check owned UTF-8 conversion, its failure path, and affine borrows."""

import os
from pathlib import Path
import subprocess

from libc_fixtures import export, publish_package
import run_timing


PACKAGE = "utf8_boundary"
ALLOC_RESULT = '{"result":["Text","Allocation<U8>"]}'


def publish_utf8(client):
    return publish_package(client.call, PACKAGE, {}, [
        *export(f"{PACKAGE}.convert", f"(owner: Allocation<U8>) -> {ALLOC_RESULT}",
                "{ allocation::into_utf8(owner) }"),
        *export(f"{PACKAGE}.decode", f"(input: ByteSlice) -> {ALLOC_RESULT}", """{
    let mut buffer: Allocation<U8> = allocation::values(slice::len(input));
    for byte in input {
        if let Err(_) = allocation::push(&mut buffer, *byte) { return Err(buffer); }
    }
    utf8_boundary::convert(buffer)
}"""),
        *export(f"{PACKAGE}.recover", "(owner: Allocation<U8>) -> ByteVec",
                "{ allocation::into_values(owner) }"),
    ])


def build(client, name, dependency, body, *, succeeds=True):
    caller = publish_package(client.call, name, {PACKAGE: dependency}, export(
        f"{name}.main", "() -> ExitStatus", body,
    ))
    return client.call("build_package", {
        "snapshot_id": caller["snapshot_id"], "target": "linux-x86_64",
    }, succeeds=succeeds)


def check_owned_utf8(client, directory):
    utf8 = publish_utf8(client)
    positive = build(client, "owned_utf8_probe", utf8, r"""{
    let text = match utf8_boundary::decode(&b"\xc3\xa9\xe7\x95\x8c"[..]) {
        Ok(text) => text, Err(_) => return 1,
    };
    if text != "é界" { return 2; }

    let mut owner: Allocation<U8> = allocation::values(8);
    for value in [0xedu8, 0xa0u8, 0x80u8] {
        if let Err(_) = allocation::push(&mut owner, value) { return 3; }
    }
    let mut recovered = match utf8_boundary::convert(owner) {
        Err(owner) => owner, Ok(_) => return 4,
    };
    if allocation::capacity(&recovered) != 8 || allocation::len(&recovered) != 3 ||
        allocation::prefix(&recovered) != &b"\xed\xa0\x80"[..] { return 5; }
    if let Err(_) = allocation::push(&mut recovered, 0x21u8) { return 6; }
    if allocation::prefix(&recovered) == &b"\xed\xa0\x80!"[..] { 0 } else { 7 }
}""")
    subprocess.run([positive["artifact"]], check=True, timeout=10)

    for name, body, code in (
        ("utf8_live_borrow", """{
    let owner: Allocation<U8> = allocation::values(4);
    let bytes = allocation::prefix(&owner);
    let _converted = utf8_boundary::convert(owner);
    if slice::len(bytes) == 0 { 0 } else { 1 }
}""", "E0505"),
        ("utf8_moved_owner", """{
    let owner: Allocation<U8> = allocation::values(4);
    let _converted = utf8_boundary::convert(owner);
    if allocation::len(&owner) == 0 { 0 } else { 1 }
}""", "E0382"),
    ):
        error = build(client, name, utf8, body, succeeds=False)
        assert error["code"] == "BuildFailed" and code in error["message"], error

    library = client.call("build_package", {
        "snapshot_id": utf8["snapshot_id"], "target": "linux-x86_64",
    })
    check_backing_storage(library, Path(directory))


def check_backing_storage(library, root):
    decode = library["exports"][f"{PACKAGE}.decode"]
    recover = library["exports"][f"{PACKAGE}.recover"]
    source = root / "utf8-ownership.rs"
    executable = root / "utf8-ownership"
    source.write_text(fr"""
use std::alloc::{{GlobalAlloc, Layout, System}};
use std::sync::atomic::{{AtomicPtr, AtomicUsize, Ordering::SeqCst}};
use llmlang_native::{{{decode} as decode, {recover} as recover}};

const SIZE: usize = 7173;
static BACKING: AtomicPtr<u8> = AtomicPtr::new(std::ptr::null_mut());
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static FREES: AtomicUsize = AtomicUsize::new(0);

struct Counted;
unsafe impl GlobalAlloc for Counted {{
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {{
        let address = System.alloc(layout);
        if layout.size() == SIZE && !address.is_null() {{
            BACKING.store(address, SeqCst);
            ALLOCS.fetch_add(1, SeqCst);
        }}
        address
    }}
    unsafe fn dealloc(&self, address: *mut u8, layout: Layout) {{
        if layout.size() == SIZE {{ FREES.fetch_add(1, SeqCst); }}
        System.dealloc(address, layout);
    }}
}}

#[global_allocator]
static GLOBAL: Counted = Counted;

fn main() {{
    for invalid in [b"\x80".as_slice(), b"\xc0\x80", b"\xe2\x82", b"\xed\xa0\x80",
                    b"\xf4\x90\x80\x80"] {{
        let owner = match decode(invalid) {{ Ok(_) => panic!("invalid UTF-8 accepted"), Err(owner) => owner }};
        assert_eq!(recover(owner), invalid);
    }}
    for valid in [b"".as_slice(), b"\0", b"\xf4\x8f\xbf\xbf"] {{
        let text = match decode(valid) {{ Ok(text) => text, Err(_) => panic!("valid UTF-8 rejected") }};
        assert_eq!(text.as_bytes(), valid);
    }}

    let mut data = [b'x'; SIZE];
    data[..2].copy_from_slice(b"\xc3\xa9");
    let text = match decode(&data) {{ Ok(text) => text, Err(_) => panic!("valid UTF-8 rejected") }};
    assert_eq!(text.as_bytes(), data);
    assert_eq!(text.as_ptr(), BACKING.load(SeqCst));
    assert_eq!(ALLOCS.load(SeqCst), 1);
    drop(text);
    assert_eq!(FREES.load(SeqCst), 1);

    data[1] = 0xff;
    let owner = match decode(&data) {{ Ok(_) => panic!("invalid UTF-8 accepted"), Err(owner) => owner }};
    let bytes = recover(owner);
    assert_eq!(bytes, data);
    assert_eq!(bytes.as_ptr(), BACKING.load(SeqCst));
    assert_eq!(ALLOCS.load(SeqCst), 2);
    drop(bytes);
    assert_eq!(FREES.load(SeqCst), 2);
}}
""", encoding="utf-8")
    rustc = os.environ.get("LLMLANG_REAL_RUSTC", os.environ.get("RUSTC", "rustc"))
    with run_timing.step("compiler", "UTF-8 allocator ownership probe"):
        subprocess.run(
            [rustc, "--edition=2021", "--extern", f"llmlang_native={library['artifact']}",
             source, "-o", executable], check=True, timeout=30,
        )
    subprocess.run([executable], check=True, timeout=10)
