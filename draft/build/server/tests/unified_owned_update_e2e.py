"""The owner move, complete slice loan, reborrow, update and return all run in LLMLang."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_borrowed_update_e2e import inspect
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_owned_byte_vec_e2e import CLAIM, PLAIN
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import (
    PACKAGE, UPDATE, UPDATE_RULE, BUILD, clean_git_package, fixture, operations,
)
from unified_stdlib_vector_e2e import run_native_witness

SIGNATURE = "(value: ByteVec, prefix: USize, byte: U8) -> ByteVec"


def source(writer, required):
    return f"""{{
        let mut storage = value;
        let written = call("{writer}", "{required}", &mut storage[..], prefix, byte);
        return storage;
    }}"""


def expected(writer, required):
    owner = "Vector<U8>"
    view = ["MutSequence<U8>", "usize", "u8"]
    call = dict(kind="direct_call", reference=dict(impl_hash=writer, required_contract_hash=required),
                signature=dict(parameters=view, result="usize", argument_roles=["exclusive", "value", "value"]),
                arguments=[binding(3), binding(1), binding(2)])
    return dict(encoding_version=1, body=dict(parameters=[owner, "usize", "u8"], result=owner, statements=[
        dict(kind="let", id=3, ty=owner, initializer=binding(0)),
        dict(kind="let", id=4, ty="usize", initializer=call),
        dict(kind="return", value=binding(3))]))


def check(client, ws, owners, leaf, writer):
    report = verify(client, ws)["report"]["report"]
    assert report["status"] == "VERIFIED", report
    checks = report["sequence_checks"]
    def receipt(pin, kind):
        row, = [c for c in checks if c["implementation_hash"] == pin and c["kind"] == kind]
        assert row["status"] == "VERIFIED"
        return row
    def link(pin):
        row = receipt(pin, "body_conformance")
        return {k: row[k] for k in ("implementation_hash", "contract_hash", "rule_hash")}
    assert receipt(writer, "body_conformance")["byte_update_provider"] == link(leaf)
    for pin, provider in zip(owners, [leaf, writer]):
        assert receipt(pin, "owned_byte_update")["owned_byte_provider"] == link(provider)
        assert pin not in report.get("no_behavioral_obligations", [])


def false_public(client):
    package = "invalid_owner_claim"
    _, signature, original = fixture("append_byte", UPDATE)
    ws = apply(client, create(client, package), "private", operations("writer", signature, original, UPDATE_RULE)[:2])
    body = source(ws["identities"]["writer"], ws["identities"]["writer_rule"])
    ops = public_function(package, "update", SIGNATURE, body)
    ops[1]["public_contract"] = local("claim")
    ws = apply(client, ws, "claim", [PLAIN, CLAIM, *ops])
    assert not client.call("verify_workspace", scope(ws))["report"]["ok"]
    error = client.call("commit_workspace", scope(ws), succeeds=False)
    assert error["code"] == "VerificationFailed", error
    assert client.call("inspect_spg", {})["packages"] == []


def author(client):
    _, signature, original = fixture("append_byte", UPDATE)
    ws = apply(client, create(client, PACKAGE), "leaf", operations("leaf", signature, original, UPDATE_RULE)[:2])
    leaf, required = (ws["identities"][key] for key in ("leaf", "leaf_rule"))
    writer_body = f"""{{
        let written = call("{leaf}", "{required}", &mut dst[..], prefix, 0u8);
        if written != prefix {{ dst[prefix] += byte; }}
        written
    }}"""
    ws = apply(client, ws, "private", operations("writer", signature, writer_body, UPDATE_RULE)[:2])
    writer = ws["identities"]["writer"]
    body = source(writer, required)
    ws = apply(client, ws, "owned", [
        PLAIN, *public_function(PACKAGE, "direct", SIGNATURE, source(leaf, required)),
        *public_function(PACKAGE, "nested", SIGNATURE, body),
    ])
    owners = [ws["identities"][key] for key in ("direct", "nested")]
    assert owners[0] != owners[1]
    empty = ws["identities"]["plain"]
    print("owners", owners, flush=True)
    def edit(text, sig=SIGNATURE):
        return [PLAIN, public_function(PACKAGE, "same", sig, text)[0]]
    for key, old, new in [
        ("moved", "return storage", "return value"),
        ("use_after_move", "&mut storage", "&mut value"),
        ("lost_owner", "return storage", "return written"),
        ("duplicate", "let written", "let other = storage; let written"),
        ("immutable", "let mut storage", "let storage"),
        ("escape", "return storage", "return &mut storage[..]"),
        ("alias", "let written", "let alias = &storage[..]; let written"),
        ("read_loan", "prefix, byte", "prefix, storage[prefix]"),
        ("wrong_extent", "storage[..]", "storage[..prefix]"),
        ("suffix", "storage[..]", "storage[prefix..]"),
        ("capacity", "storage[..]", "storage[..allocation::capacity(storage)]"),
        ("shared", "&mut storage", "&storage"),
        ("wrong_index", "prefix, byte", "prefix + 1usize, byte"),
        ("overflow", "prefix, byte", "prefix, byte + 1u8"),
        ("uninitialized", "let mut storage = value", "let mut storage: ByteVec"),
        ("stale", required, "1" * 64),
        ("missing", writer, "2" * 64),
        ("wrong_provider", writer, owners[0]),
    ]:
        assert old in body
        error = apply(client, ws, key, edit(body.replace(old, new)), succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    for key, sig in [("async", "async " + SIGNATURE), ("wide", SIGNATURE.replace("USize", "U64")),
                     ("nonbyte", SIGNATURE.replace("ByteVec", "Vector<U16>"))]:
        error = apply(client, ws, key, edit(body, sig), succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
    for key, text, contract in [
        ("wrong_signature", source(owners[0], empty), empty),
        ("wrong_claim", body, required),
    ]:
        bad = {**edit(text)[1], "provided_contract": contract}
        error = apply(client, ws, key, [bad], succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
    assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    alt = body.replace("storage", "buffer").replace("written", "count").replace("let mut", "// owner\nlet   mut")
    ws = apply(client, ws, "renamed", edit(alt))
    assert ws["identities"]["same"] == owners[1]
    check(client, ws, owners, leaf, writer)
    pub = publish(client, ws)
    tables = inspect(client)
    for pin, provider in zip(owners, [leaf, writer]):
        row = tables["functions"][pin]
        assert "let mut storage" in row["canonicalBody"] and "let written" in row["canonicalBody"]
        assert row["semanticBody"] == expected(provider, required), row
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected(provider, required))
        assert digest("llmlang-implementation/v2", {"function_signature_hash": row["functionSignatureHash"],
                    "body_hash": row["bodyHash"], "provided_contract_hash": row["providedContractHash"]}) == pin
    print("published", pub["version_hash"], tables["functions"][owners[1]]["bodyHash"])
    return pub, tables, (owners, leaf, writer)


def native(root, built, level):
    assert set(built["exports"]) == {"stdlib.nested", "stdlib.direct"}, built["exports"]
    direct, nested = (built["exports"]["stdlib." + name] for name in ("direct", "nested"))
    run_native_witness(root, built, level, "moved", f"""
fn main() {{
    let data = vec![0u8];
    let _result = llmlang_native::{nested}(data, 0, 1).unwrap();
    assert_eq!(data.len(), 1);
}}
""", expected_error="E0382")
    # Track just the input allocation. The zero-capacity sentinel has no allocation.
    run_native_witness(root, built, level, "owner", """
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering::SeqCst};
static WATCH: AtomicPtr<u8> = AtomicPtr::new(std::ptr::null_mut());
static RELEASES: AtomicUsize = AtomicUsize::new(0);
struct Tracker;
unsafe impl GlobalAlloc for Tracker {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 { System.alloc(layout) }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if WATCH.load(SeqCst) == ptr { RELEASES.fetch_add(1, SeqCst); }
        System.dealloc(ptr, layout);
    }
}
#[global_allocator]
static ALLOC: Tracker = Tracker;
""" + f"""
fn main() {{
    for len in 0..=8usize {{
        for spare in [0, 7] {{
            for index in (0u64..=9).chain([u64::MAX]) {{
                for byte in 0..=255u8 {{
                    let mut input = Vec::with_capacity(len + spare);
                    input.extend((0..len).map(|i| byte.wrapping_add(i as u8 + 1)));
                    let mut expected = input.clone();
                    RELEASES.store(0, SeqCst);
                    if input.capacity() > 0 {{ WATCH.store(input.as_mut_ptr(), SeqCst); }}
                    let address = input.as_ptr();
                    let capacity = input.capacity();
                    if index < len as u64 {{ expected[index as usize] = byte; }}
                    let updated = llmlang_native::{nested}(input, index, byte).unwrap();
                    assert_eq!(updated, expected);
                    assert_eq!((updated.as_ptr(), updated.capacity()), (address, capacity));
                    let other = byte.wrapping_add(99);
                    if index < len as u64 {{ expected[index as usize] = other; }}
                    let returned = llmlang_native::{direct}(updated, index, other).unwrap();
                    assert_eq!(returned, expected);
                    assert_eq!((returned.as_ptr(), returned.capacity()), (address, capacity));
                    assert_eq!(RELEASES.load(SeqCst), 0);
                    drop(returned);
                    WATCH.store(std::ptr::null_mut(), SeqCst);
                    assert_eq!(RELEASES.load(SeqCst), usize::from(capacity > 0));
                }}
            }}
        }}
    }}
}}
""")


def exercise(binary, root):
    versions = []
    for store in ("file", "sqlite"):
        with session(binary, root / ("author-" + store), store) as client:
            false_public(client)
            pub, tables, ids = author(client)
            versions.append((pub["version_hash"], tables, ids, clean_git_package(root / ("git-" + store), pub)))
    assert versions[0][0] == versions[1][0]
    assert versions[0][1]["functions"] == versions[1][1]["functions"]
    for store, (version, tables, ids, package) in zip(("sqlite", "file"), versions):
        state = root / store
        with session(binary, state, store) as client:
            restored = client.call("import_package", {"path": str(package)})
            assert restored["verification_status"] == "unchecked" and restored["version_hash"] == version
        with session(binary, state, store) as client:
            assert inspect(client) == tables
            ws = client.call("open_workspace", {"package_name": PACKAGE})
            edits = [PLAIN]
            for key, pin in zip(("direct", "nested"), ids[0]):
                text = tables["functions"][pin]["canonicalBody"]
                edits.append(public_function(PACKAGE, key, SIGNATURE, text)[0])
            ws = apply(client, ws, "replay", edits)
            assert [ws["identities"][key] for key in ("direct", "nested")] == ids[0]
            check(client, ws, *ids)
            for level in (0, 3):
                built = client.call("build_package", {**BUILD, "optimize": bool(level), "expected_version_hash": version})
                native(root, built, level)
            print(store, "restored, verified and executed O0/O3")


if __name__ == "__main__":
    with TemporaryDirectory() as temp:
        exercise(Path(sys.argv[1]).resolve(), Path(temp))
