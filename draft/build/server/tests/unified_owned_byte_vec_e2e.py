"""Publish, restore and build the local unified ByteVec ownership fragment."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


PACKAGE = "local_owned_bytes"
COPY = """{
    let mut storage: Allocation<U8> = allocation::values(slice::len(bytes));
    for byte in bytes {
        allocation::push(&mut storage, *byte);
    }
    return allocation::into_values(storage);
}"""
GROUPED_COPY = COPY.replace("for byte in bytes", "for byte in (bytes)")
MOVE = "{ let moved = value; return moved; }"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
CLAIM = {"op": "put_contract", "id": "claim", "rules": [{"kind": "ensures", "predicate": False}]}
COPY_CONTRACT = {"op": "put_contract", "id": "copies",
                 "rules": [{"kind": "ensures", "predicate": "copies_sequence(bytes)"}]}
SIGNATURES = {"copy": "(bytes: ByteSlice) -> ByteVec", "move": "(value: ByteVec) -> ByteVec"}
BUILD = {"target": "linux-x86_64", "package_name": PACKAGE}


def expected_bodies():
    def ast(parameter, statements):
        return {"encoding_version": 1, "body": {"parameters": [parameter], "result": "Vector<U8>",
                                                "statements": statements}}

    return {
        "copy": ast("Sequence<U8>", [
            {"kind": "let", "id": 1, "ty": "Allocation<U8>", "initializer": {
                "kind": "allocation_values", "capacity": {"kind": "slice_len", "operand": binding(0)},
            }},
            {"kind": "for", "iterator": binding(0), "pattern": {"kind": "binding", "id": 2},
             "body": [{"kind": "discard", "value": {
                 "kind": "allocation_push", "owner": binding(1), "value": binding(2),
             }}]},
            {"kind": "return", "value": {"kind": "allocation_into_values", "owner": binding(1)}},
        ]),
        "move": ast("Vector<U8>", [
            {"kind": "let", "id": 1, "ty": "Vector<U8>", "initializer": binding(0)},
            {"kind": "return", "value": binding(1)},
        ]),
    }


def copy_function(package, source=COPY):
    function = public_function(package, "copy", SIGNATURES["copy"], source)
    function[0]["provided_contract"] = local("copies")
    function[1]["public_contract"] = local("copies")
    return function


def reject_shapes(client, workspace):
    controls = [
        ("copy", "short-reservation", COPY.replace("slice::len(bytes)", "0"), "reservation"),
        ("copy", "two-pushes", COPY.replace("allocation::push(&mut storage, *byte);",
                                          "allocation::push(&mut storage, *byte); allocation::push(&mut storage, *byte);"),
         "one exclusive push"),
        ("copy", "borrow-escape", "{ return bytes; }", "return type mismatch"),
        ("move", "use-after-move", MOVE.replace("return moved", "return value"), "one live owner"),
        ("move", "duplicate-owner", MOVE.replace("return moved", "let again = value; return again"),
         "one live owner"),
    ]
    for name, key, source, diagnostic in controls:
        function = copy_function(PACKAGE, source) if name == "copy" else public_function(
            PACKAGE, name, SIGNATURES[name], source)
        error = apply(client, workspace, key, [PLAIN, COPY_CONTRACT, *function], succeeds=False)
        assert diagnostic in error["message"], error
        after = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert after["revision"] == workspace["revision"]

    function = public_function(PACKAGE, "copy", SIGNATURES["copy"], COPY)
    function[0]["provided_contract"] = local("claim")
    error = apply(client, workspace, "false-provided", [PLAIN, CLAIM, *function], succeeds=False)
    assert "requires the exact copy rule" in error["message"], error

    function = public_function(PACKAGE, "copy", SIGNATURES["copy"], COPY)
    error = apply(client, workspace, "missing-copy-proof", [PLAIN, *function], succeeds=False)
    assert "requires the exact copy rule" in error["message"], error

    other = "invalid_owned_bytes_claim"
    function = copy_function(other)
    function[1]["public_contract"] = local("claim")
    staged = apply(client, create(client, other), "false-public", [COPY_CONTRACT, CLAIM, *function])
    failed = client.call("verify_workspace", scope(staged))
    assert not failed["report"]["ok"], failed
    error = client.call("commit_workspace", scope(staged), succeeds=False)
    assert error["code"] == "VerificationFailed", error


def author(client, copy_source, move_source):
    workspace = create(client, PACKAGE)
    reject_shapes(client, workspace)
    staged = apply(client, workspace, "publish-owned", [
        PLAIN, COPY_CONTRACT, *copy_function(PACKAGE, copy_source),
        *public_function(PACKAGE, "move", SIGNATURES["move"], move_source),
    ])
    proof = verify(client, staged)["report"]["report"]["sequence_checks"]
    assert {check["kind"] for check in proof} == {"body_conformance", "public_refinement"}, proof
    for check in proof:
        assert check["status"] == "VERIFIED" and not check.get("primitive_assumptions"), check
        assert check["implementation_hash"] == staged["identities"]["copy"], check
        assert check["contract_hash"] == staged["identities"]["copies"], check
    committed = publish(client, staged)
    return committed, {name: staged["identities"][name] for name in SIGNATURES}


def inspect(client, identities, expected_text):
    graph = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    hashes = {}
    for name, body in expected_bodies().items():
        row = graph["functions"][identities[name]]
        assert row["canonicalTextVersion"] == 1
        assert row["canonicalBody"] == expected_text[name]
        assert row["semanticBody"] == body
        hashes[name] = digest("llmlang-semantic-ast/v1", body)
        assert row["bodyHash"] == hashes[name]
    return hashes


def check_native(work, built, level):
    source = work / f"owned_bytes_{level}.rs"
    copy, move = (built["exports"][f"{PACKAGE}.{name}"] for name in SIGNATURES)
    source.write_text(f"""fn check(input: Vec<u8>) {{
    let output = llmlang_native::{copy}(&input).unwrap();
    assert_eq!(output.len(), input.len());
    assert_eq!(output, input);
    if !input.is_empty() {{ assert_ne!(output.as_ptr(), input.as_ptr()); }}
    let address = output.as_ptr();
    let moved = llmlang_native::{move}(output).unwrap();
    assert_eq!(moved, input);
    assert_eq!(moved.as_ptr(), address);
}}

fn main() {{
    for value in 0..=u8::MAX {{ check(vec![value]); }}
    for length in [0, 2, 13, 63, 64, 65, 255, 256, 257, 4096] {{
        check((0..length).map(|i| (i * 13 + 251) as u8).collect());
    }}
    check(vec![0, 255, 128, 0, 0]);
}}
""", encoding="utf-8")
    executable = work / f"owned_bytes_{level}"
    compiled = subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}", str(source),
                               "--extern", f"llmlang_native={built['artifact']}", "-o", str(executable)],
                              timeout=60, capture_output=True)
    assert compiled.returncode == 0, compiled.stderr.decode()
    subprocess.run([executable], check=True, timeout=10)


def exercise(server, work, store, equivalent=False, grouped=False):
    copy_source, move_source = COPY, MOVE
    move_text = "{\n    let moved = value;\n    return moved;\n}"
    if equivalent:
        copy_source = COPY.replace("*byte", "byte").replace("return allocation::into_values(storage);",
                                                          "allocation::into_values(storage)")
        move_source = "{ let moved = (value); moved }"
        move_text = "{\n    let moved = (value);\n    moved\n}"
    if grouped:
        copy_source = GROUPED_COPY
    expected_text = {"copy": COPY if grouped else copy_source, "move": move_text}
    with session(server, work / "author", store) as client:
        package, identities = author(client, copy_source, move_source)
        hashes = inspect(client, identities, expected_text)
        package_path = Path(package["package_path"])
        assert (package_path / "manifest.pb").is_file()
        original = (package_path / "functions.dump").read_bytes()
        reopened = client.call("open_workspace", {"package_name": PACKAGE})
        spaced = apply(client, reopened, "copy-trivia", [
            PLAIN, COPY_CONTRACT, copy_function(PACKAGE, copy_source.replace("let mut", "let /* trivia */ mut"))[0],
            public_function(PACKAGE, "move", SIGNATURES["move"], move_source.replace("let moved", "let /* trivia */ moved"))[0],
        ])
        assert all(spaced["identities"][name] == pin for name, pin in identities.items())
        assert publish(client, spaced)["version_hash"] == package["version_hash"]
        assert (package_path / "functions.dump").read_bytes() == original
        if not equivalent:
            reopened = client.call("open_workspace", {"package_name": PACKAGE})
            alternate = COPY if grouped else GROUPED_COPY
            repeated = apply(client, reopened, "copy-grouping", [
                COPY_CONTRACT, copy_function(PACKAGE, alternate)[0],
            ])
            assert repeated["identities"]["copy"] == identities["copy"]
            assert publish(client, repeated)["version_hash"] == package["version_hash"]
            assert (package_path / "functions.dump").read_bytes() == original
        receipts = {level: client.call("build_package", {
            **BUILD, "optimize": bool(level), "expected_version_hash": package["version_hash"],
        })["build_inputs"] for level in (0, 3)}

    cold_store = "file" if store == "sqlite" else "sqlite"
    restored = clean_git_package(work / "restore", package)
    with session(server, work / "cold", cold_store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        imported = client.call("import_package", {"path": str(restored)})
        assert imported["version_hash"] == package["version_hash"]
        assert inspect(client, identities, expected_text) == hashes
        bad_pin = client.call("build_package", {**BUILD, "expected_version_hash": "f" * 64}, succeeds=False)
        assert bad_pin["code"] == "MissingDependency", bad_pin
        for level, receipt in receipts.items():
            built = client.call("build_package", {
                **BUILD, "optimize": bool(level), "expected_build_inputs": receipt,
            })
            assert built["build_inputs"] == receipt
            check_native(work, built, level)
    return {"version_hash": package["version_hash"], "implementations": identities,
            "body_hashes": hashes, "cases_per_build": 267,
            "rust_sha256": {level: receipt["generated_source_sha256"] for level, receipt in receipts.items()}}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    spellings = parser.add_mutually_exclusive_group()
    spellings.add_argument("--equivalent-source", action="store_true")
    spellings.add_argument("--grouped-copy", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-owned-bytes-") as directory:
        receipt = exercise(args.server.resolve(strict=True), Path(directory), args.state_store,
                           args.equivalent_source, args.grouped_copy)
        print(json.dumps(receipt, sort_keys=True))
