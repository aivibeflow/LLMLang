"""Publish and replay the bootstrap prefix guard and a bounded byte comparison."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import historical_package
from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


PACKAGE = "guarded_byte_ranges"
PREFIX = b"pub fn scalar"
MARKER = b"\x00\xff\x00"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
PREFIX_SIG = "(source: ByteSlice) -> Bool"
BOUNDED_SIG = "(source: ByteSlice, start: USize, end: USize) -> Bool"
SUFFIX_SIG = "(source: ByteSlice, start: USize) -> Bool"
PREFIX_SOURCE = """{
    let prefix = b"pub fn scalar";
    let width = slice::len(prefix);
    if slice::len(source) <= width || &source[..width] != prefix {
        return false;
    }
    true
}"""
BOUNDED_SOURCE = r"""{
    let marker = b"\0\xff\x00";
    if start > end || end > slice::len(source) || &source[start..end] != marker {
        return false;
    }
    true
}"""
SUFFIX_SOURCE = BOUNDED_SOURCE.replace("start > end || end >", "start >").replace("start..end", "start..")
EMPTY_SUFFIX_SOURCE = SUFFIX_SOURCE.replace(r"\0\xff\x00", "")
EMPTY_SOURCE = BOUNDED_SOURCE.replace(r'\0\xff\x00', '')
INLINE_SOURCE = BOUNDED_SOURCE.replace(r'    let marker = b"\0\xff\x00";' + "\n", "").replace("!= marker", '!= b"linux"')
INLINE_AUTHOR = INLINE_SOURCE.replace("&source[start..end]", "source[(start)..(end)]").replace("    true\n", "    return true;\n")
PREFIX_AUTHOR = PREFIX_SOURCE.replace("let width =", "let width: USize =").replace("&source[..width]", "&(source[(0)..(width)])")
SUFFIX_AUTHOR = SUFFIX_SOURCE.replace("&source[start..]", "&(source[(start)..])")
BUILD = {"target": "linux-x86_64", "package_name": PACKAGE}


def comparison(operator, left, right):
    return {"kind": "compare", "operator": operator, "left": left, "right": right}


def length(index):
    return {"kind": "slice_len", "operand": binding(index)}


def either(left, right):
    return {"kind": "logical_or", "left": left, "right": right}


def returning(value):
    return {"kind": "return", "value": {"kind": "bool", "value": value}}


def expected(prefix, form):
    index = {"bounded": 3, "suffix": 2, "prefix": 1}[form]
    statements = [{"kind": "let", "id": index, "ty": "Sequence<U8>",
                   "initializer": {"kind": "byte_string", "length": len(prefix), "bytes": list(prefix)}}]
    if form == "bounded":
        start, end = binding(1), binding(2)
        guard = either(comparison("greater", start, end), comparison("greater", end, length(0)))
        types = ["Sequence<U8>", "usize", "usize"]
    elif form == "suffix":
        start, end = binding(1), None
        guard = comparison("greater", start, length(0))
        types = ["Sequence<U8>", "usize"]
    else:
        start, end = {"kind": "integer", "ty": "usize", "value": "0"}, binding(2)
        statements.append({"kind": "let", "id": 2, "ty": "usize", "initializer": length(1)})
        guard = comparison("less_or_equal", length(0), end)
        types = ["Sequence<U8>"]
    window = {"kind": "range_slice", "base": binding(0), "start": start}
    if end is not None:
        window["end"] = end
    statements.extend([
        {"kind": "if", "condition": either(guard, comparison("not_equal", window, binding(index))),
         "then_branch": [returning(False)], "else_branch": []},
        returning(True),
    ])
    return {"encoding_version": 1, "body": {"parameters": types, "result": "bool", "statements": statements}}


def check_original_guard():
    compiler = historical_package("bootstrap_rust_compiller")
    rows = json.loads((compiler / "functions.json").read_bytes())
    original, = (row["canonicalBody"] for row in rows
                 if row["implHash"] == "747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868")
    original_guard = PREFIX_SOURCE.split("return false;", 1)[0].strip()
    assert original.strip().startswith(original_guard)


def controls(client, workspace):
    variants = [
        ("unguarded-prefix", PREFIX_SIG, PREFIX_SOURCE.replace("slice::len(source) <= width || ", "")),
        ("wrong-prefix-start", PREFIX_SIG, PREFIX_SOURCE.replace("source[..width]", "source[1..width]")),
        ("wrong-upper-bound", BOUNDED_SIG, BOUNDED_SOURCE.replace("end > slice::len(source) || ", "")),
        ("wrong-lower-bound", BOUNDED_SIG, BOUNDED_SOURCE.replace("start > end || ", "")),
        ("reversed-range", BOUNDED_SIG, BOUNDED_SOURCE.replace("source[start..end]", "source[end..start]")),
        ("inline-unbounded", BOUNDED_SIG, INLINE_SOURCE.replace("end > slice::len(source) || ", "")),
        ("inline-too-late", BOUNDED_SIG,
         INLINE_SOURCE.replace('start > end || end > slice::len(source) || &source[start..end] != b"linux"',
                               '&source[start..end] != b"linux" || start > end || end > slice::len(source)')),
        ("unguarded-suffix", SUFFIX_SIG, SUFFIX_SOURCE.replace("start > slice::len(source) || ", "")),
        ("wrong-suffix-guard", SUFFIX_SIG, SUFFIX_SOURCE.replace("start >", "start >=")),
        ("too-late", BOUNDED_SIG,
         BOUNDED_SOURCE.replace("start > end || end > slice::len(source) || &source[start..end] != marker",
                                "&source[start..end] != marker || start > end || end > slice::len(source)")),
    ]
    for key, signature, candidate in variants:
        error = apply(client, workspace, key, [
            PLAIN, *public_function(PACKAGE, "candidate", signature, candidate),
        ], succeeds=False)
        assert "dominating bounds" in error["message"], error
        after = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert after["revision"] == workspace["revision"]

    old = BOUNDED_SIG.replace("USize", "Usize")
    error = apply(client, workspace, "old-size-spelling", [
        PLAIN, *public_function(PACKAGE, "candidate", old, BOUNDED_SOURCE),
    ], succeeds=False)
    assert "require USize" in error["message"], error

    other = "false_byte_range"
    claim = {"op": "put_contract", "id": "claim", "rules": [{"kind": "ensures", "predicate": False}]}
    function = public_function(other, "prefix", PREFIX_SIG, PREFIX_SOURCE)
    function[1]["public_contract"] = local("claim")
    staged = apply(client, create(client, other), "claim", [PLAIN, claim, *function])
    assert not client.call("verify_workspace", scope(staged))["report"]["ok"]
    error = client.call("commit_workspace", scope(staged), succeeds=False)
    assert error["code"] == "VerificationFailed", error


def author(client):
    workspace = create(client, PACKAGE)
    controls(client, workspace)
    staged = apply(client, workspace, "author", [
        PLAIN, *public_function(PACKAGE, "prefix", PREFIX_SIG, PREFIX_AUTHOR),
        *public_function(PACKAGE, "bounded", BOUNDED_SIG, BOUNDED_SOURCE),
        *public_function(PACKAGE, "inline", BOUNDED_SIG, INLINE_AUTHOR),
        *public_function(PACKAGE, "empty", BOUNDED_SIG, EMPTY_SOURCE),
        *public_function(PACKAGE, "suffix", SUFFIX_SIG, SUFFIX_AUTHOR),
        *public_function(PACKAGE, "empty_suffix", SUFFIX_SIG, EMPTY_SUFFIX_SOURCE),
    ])
    verify(client, staged)
    committed = publish(client, staged)
    return committed, {name: staged["identities"][name] for name in ("prefix", "bounded", "inline", "empty", "suffix", "empty_suffix")}


def inspect(client, identities):
    graph = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    bodies = {"prefix": expected(PREFIX, "prefix"), "bounded": expected(MARKER, "bounded"),
              "empty": expected(b"", "bounded"),
              "suffix": expected(MARKER, "suffix"), "empty_suffix": expected(b"", "suffix")}
    inline = expected(b"linux", "bounded")
    init, guard, _ = inline["body"]["statements"]
    guard["condition"]["right"]["right"] = init["initializer"]
    inline["body"]["statements"].pop(0)
    bodies["inline"] = inline
    hashes, texts = {}, {}
    for name, body in bodies.items():
        row = graph["functions"][identities[name]]
        assert row["canonicalTextVersion"] == 1
        assert row["semanticBody"] == body
        if name == "inline":
            assert row["canonicalBody"] == INLINE_SOURCE
        else:
            assert "source[" in row["canonicalBody"] and "return false;" in row["canonicalBody"]
            if name == "prefix":
                assert "let width: USize =" in row["canonicalBody"]
        hashes[name] = digest("llmlang-semantic-ast/v1", body)
        assert row["bodyHash"] == hashes[name]
        texts[name] = row["canonicalBody"]
    return hashes, texts


def check_native(work, built, level):
    source = work / f"guarded_range_{level}.rs"
    prefix, bounded, inline, empty, suffix, empty_suffix = (built["exports"][f"{PACKAGE}.{name}"] for name in ("prefix", "bounded", "inline", "empty", "suffix", "empty_suffix"))
    source.write_text(fr"""fn main() {{
    let literal = b"pub fn scalar";
    for length in 0..=literal.len() {{
        assert!(!llmlang_native::{prefix}(&literal[..length]).unwrap());
    }}
    let mut buffer = b"pub fn scalar()".to_vec();
    assert!(llmlang_native::{prefix}(&buffer).unwrap());
    for at in 0..literal.len() {{
        for byte in 0..=u8::MAX {{
            buffer[at] = byte;
            assert_eq!(llmlang_native::{prefix}(&buffer).unwrap(), buffer.starts_with(literal));
        }}
        buffer[at] = literal[at];
    }}
    for window in [b"\x00\xff\x00".as_slice(), b"\x00\x00\xff\x00\xff\x00".as_slice(), b"".as_slice()] {{
        for start in [0u64, 1, 2, 3, 5, 6, 7, u64::MAX - 1, u64::MAX] {{
            let tail = usize::try_from(start).ok().and_then(|start| window.get(start..));
            assert_eq!(llmlang_native::{suffix}(window, start).unwrap(),
                       tail == Some(b"\x00\xff\x00".as_slice()));
            assert_eq!(llmlang_native::{empty_suffix}(window, start).unwrap(),
                       tail == Some(b"".as_slice()));
            for end in [0u64, 1, 2, 3, 5, 6, 7, u64::MAX - 1, u64::MAX] {{
                let selected = match (usize::try_from(start), usize::try_from(end)) {{
                    (Ok(s), Ok(e)) => window.get(s..e),
                    _ => None,
                }};
                assert_eq!(llmlang_native::{bounded}(window, start, end).unwrap(),
                           selected == Some(b"\x00\xff\x00".as_slice()));
                assert_eq!(llmlang_native::{empty}(window, start, end).unwrap(),
                           selected == Some(b"".as_slice()));
            }}
        }}
    }}
    for window in [b"linux".as_slice(), b"_linux_".as_slice(), b"linu".as_slice()] {{
        for start in 0..=8u64 {{
            for end in 0..=8u64 {{
                assert_eq!(llmlang_native::{inline}(window, start, end).unwrap(),
                           window.get(start as usize..end as usize) == Some(b"linux".as_slice()));
            }}
        }}
        assert!(!llmlang_native::{inline}(window, 0, u64::MAX).unwrap());
    }}
}}
""", encoding="utf-8")
    executable = work / f"guarded_range_{level}"
    compiled = subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}", str(source),
                               "--extern", f"llmlang_native={built['artifact']}", "-o", str(executable)],
                              timeout=60, capture_output=True)
    assert compiled.returncode == 0, compiled.stderr.decode()
    subprocess.run([executable], check=True, timeout=10)


def exercise(server, work, store):
    check_original_guard()
    with session(server, work / "author", store) as client:
        package, identities = author(client)
        hashes, texts = inspect(client, identities)
        receipts = {level: client.call("build_package", {
            **BUILD, "optimize": bool(level), "expected_version_hash": package["version_hash"],
        })["build_inputs"] for level in (0, 3)}
    checkout = clean_git_package(work, package)
    with session(server, work / "cold", "file" if store == "sqlite" else "sqlite") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        imported = client.call("import_package", {"path": str(checkout)})
        assert imported["version_hash"] == package["version_hash"]
        assert inspect(client, identities) == (hashes, texts)
        error = client.call("build_package", {**BUILD, "expected_version_hash": "f" * 64}, succeeds=False)
        assert error["code"] == "MissingDependency", error
        for level, receipt in receipts.items():
            built = client.call("build_package", {
                **BUILD, "optimize": bool(level), "expected_build_inputs": receipt,
            })
            assert built["build_inputs"] == receipt
            check_native(work, built, level)
    return {"version_hash": package["version_hash"], "implementations": identities, "body_hashes": hashes,
              "checks_per_build": len(PREFIX) + 2 + len(PREFIX) * 256 + 3 * 9 * 10 * 2 + 3 * (9 * 9 + 1)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-byte-range-") as directory:
        print(json.dumps(exercise(args.server.resolve(strict=True), Path(directory), args.state_store), sort_keys=True))
