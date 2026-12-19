"""Publish the shipped stdlib bounded append from its exact source and rule."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from mcp_e2e import DRAFT, scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


PACKAGE = "stdlib"
NAME = "append_bytes"
INTERFACE = f"{PACKAGE}.{NAME}"
IMPL = "b23280508fb94aa9e484831ecc5b76f51b1895066df417c0315121ff3dfb327b"
BINDING = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1"
RULE = "appends_bytes_within_capacity(output, input)"
BUILD = {"target": "linux-x86_64", "package_name": PACKAGE}


def shipped_append():
    def rows(name):
        return json.loads((DRAFT / f"packages/stdlib/{name}.json").read_bytes())

    interface, = (row for row in rows("interfaces") if row["name"] == INTERFACE)
    selected, = (row for row in rows("bindings") if row["interfaceHash"] == interface["interfaceHash"]
                 and row["versionHash"] == BINDING)
    assert selected["implHash"] == IMPL and (selected["arch"], selected["os"]) == ("", "")
    function, = (row for row in rows("functions") if row["implHash"] == IMPL)
    signature, = (row["functionSignatureContent"] for row in rows("function_signatures")
                  if row["functionSignatureHash"] == function["functionSignatureHash"])
    contract = function["providedContractHash"]
    assert interface["publicContractHash"] == contract
    rule, = (row for row in rows("contract_rules") if row["contractHash"] == contract)
    assert rule["kind"] == "ensures" and rule["predicate"] == {"expression": RULE}
    return signature, function["canonicalBody"], contract


def expected():
    def ret(value):
        return {"kind": "return", "value": {"kind": "bool", "value": value}}

    return {"encoding_version": 1, "body": {"parameters": ["&mut Allocation<U8>", "Sequence<U8>"],
        "result": "bool", "statements": [
            {"kind": "let", "id": 2, "ty": "usize", "initializer": {
                "kind": "checked_arithmetic", "operator": "subtract",
                "left": {"kind": "allocation_capacity", "owner": binding(0)},
                "right": {"kind": "allocation_len", "owner": binding(0)},
            }},
            {"kind": "if", "condition": {"kind": "compare", "operator": "greater",
                 "left": {"kind": "slice_len", "operand": binding(1)}, "right": binding(2)},
             "then_branch": [ret(False)], "else_branch": []},
            {"kind": "for", "iterator": binding(1), "pattern": {"kind": "binding", "id": 3},
             "body": [{"kind": "match", "scrutinee": {"kind": "allocation_push", "owner": binding(0),
                                                     "value": binding(3)},
                       "arms": [{"pattern": {"kind": "err", "payload": {"kind": "wildcard"}},
                                 "statements": [ret(False)]},
                                {"pattern": {"kind": "wildcard"}, "statements": []}]}]},
            ret(True),
        ]}}


CONTRACT = {"op": "put_contract", "id": "plain", "rules": [{"kind": "ensures", "predicate": RULE}]}


def stage(client, key, signature, source):
    return apply(client, create(client, PACKAGE), key, [
        CONTRACT, *public_function(PACKAGE, NAME, signature, source),
    ])


def grouped_append(source):
    return source.replace(
        "allocation::capacity(output) - allocation::len(output)",
        "(allocation::capacity(output) - allocation::len(output))",
    ).replace("for byte in input", "for byte in (input)")


def author(client, equivalent=False, grouped=False):
    signature, source, contract = shipped_append()
    refused = create(client, PACKAGE)
    for key, changed_signature, changed_source, message in (
        ("lose-exclusive", signature.replace('"&mut Allocation<U8>"', "Allocation<U8>"), source,
         "does not admit the Allocation<U8> type"),
        ("allow-overflow", signature, source.replace(" > room", " > room + 1"),
         "requires the exact preflight"),
    ):
        error = apply(client, refused, key, [
            CONTRACT, *public_function(PACKAGE, NAME, changed_signature, changed_source),
        ], succeeds=False)
        assert message in error["message"], error
        after = client.call("inspect_workspace", {"workspace_id": refused["workspace_id"]})
        assert after["revision"] == refused["revision"]
    mutation = source.replace("allocation::push(output, *byte)", "allocation::push(output, 0u8)")
    assert mutation != source
    bad = stage(client, "wrong-byte", signature, grouped_append(mutation) if grouped else mutation)
    error = client.call("commit_workspace", scope(bad), succeeds=False)
    assert error["code"] == "VerificationFailed", error
    checks = error["verification"]["report"]["report"]["sequence_checks"]
    assert checks and all(check["reason"] == "a verification condition has a countermodel" for check in checks), checks

    if equivalent:
        source = source.replace("allocation::push(output, *byte)", "allocation::push(output, byte)")
        source = source.replace("\n    true\n", "\n    return true;\n")
    if grouped:
        source = grouped_append(source)
    staged = stage(client, "shipped-append", signature, source)
    assert staged["identities"]["plain"] == contract
    proof = verify(client, staged)["report"]["report"]["sequence_checks"]
    assert {check["kind"] for check in proof} == {"body_conformance", "public_refinement"}, proof
    for check in proof:
        assert check["status"] == "VERIFIED" and not check.get("primitive_assumptions"), check
        assert check["implementation_hash"] == staged["identities"][NAME] and check["contract_hash"] == contract
    return publish(client, staged), staged["identities"][NAME]


def inspect(client, implementation, equivalent=False):
    graph = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    row = graph["functions"][implementation]
    assert row["canonicalTextVersion"] == 1
    assert "let room = allocation::capacity(output) - allocation::len(output);" in row["canonicalBody"]
    assert row["semanticBody"] == expected(), row
    if equivalent:
        assert "allocation::push(output, byte)" in row["canonicalBody"]
        assert "return true;" in row["canonicalBody"]
    independent = digest("llmlang-semantic-ast/v1", expected())
    assert row["bodyHash"] == independent
    return independent


def native_oracle(work, captured, built, rustc, level):
    rust = captured.read_bytes()
    assert hashlib.sha256(rust).hexdigest() == built["build_inputs"]["generated_source_sha256"]
    symbol = built["exports"][INTERFACE]
    runner = work / f"append_{level}.rs"
    runner.write_bytes(rust + f"""
fn check(capacity: usize, prefix: Vec<u8>, input: Vec<u8>) {{
    let mut allocation = llmlang_allocate_values_or_abort::<u8>(capacity);
    for &byte in &prefix {{ llmlang_allocation_push(&mut allocation, byte).unwrap(); }}
    let mut expected = prefix;
    let fits = expected.len() + input.len() <= capacity;
    if fits {{ expected.extend_from_slice(&input); }}
    assert_eq!({symbol}(&mut allocation, &input).unwrap(), fits);
    assert_eq!(llmlang_allocation_capacity(&allocation), capacity);
    assert_eq!(llmlang_allocation_len(&allocation), expected.len());
    assert_eq!(llmlang_allocation_into_values(allocation), expected);
}}

fn main() {{
    for capacity in 0..=12 {{
        for initial in 0..=capacity {{
            for length in 0..=capacity+1 {{
                check(capacity, (0..initial).map(|i| (i * 13 + 251) as u8).collect(),
                      (0..length).map(|i| (i * 31 + 255) as u8).collect());
            }}
        }}
    }}
    for byte in 0..=u8::MAX {{ check(4, vec![61, 0, 255], vec![byte]); }}
}}
""".encode())
    executable = runner.with_suffix("")
    compilation = subprocess.run([rustc, "--edition=2021", "-C", f"opt-level={level}",
                                  str(runner), "-o", str(executable)], capture_output=True, timeout=60)
    assert compilation.returncode == 0, compilation.stderr.decode()
    subprocess.run([executable], check=True, timeout=10)


def exercise(server, work, store, equivalent=False, grouped=False):
    rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
    assert rustc
    captured = work / "captured.rs"
    wrapper = work / "rustc-capture"
    wrapper.write_text(f"""#!{sys.executable}
import os
from pathlib import Path
import sys
source = Path(sys.argv[-1])
if source.name == "package.rs":
    Path({str(captured)!r}).write_bytes(source.read_bytes())
os.execv({rustc!r}, [{rustc!r}, *sys.argv[1:]])
""", encoding="utf-8")
    wrapper.chmod(0o700)
    with session(server, work / "author", store) as client:
        package, implementation = author(client, equivalent, grouped)
        body_hash = inspect(client, implementation, equivalent)
        if not equivalent:
            signature, source, _ = shipped_append()
            alternate = source if grouped else grouped_append(source)
            functions = Path(package["package_path"]) / "functions.dump"
            previous = functions.read_bytes()
            reopened = client.call("open_workspace", {"package_name": PACKAGE})
            repeated = apply(client, reopened, "append-grouping", [
                CONTRACT, public_function(PACKAGE, NAME, signature, alternate)[0],
            ])
            assert repeated["identities"][NAME] == implementation
            assert publish(client, repeated)["version_hash"] == package["version_hash"]
            assert functions.read_bytes() == previous
        receipts = {level: client.call("build_package", {
            **BUILD, "optimize": bool(level), "expected_version_hash": package["version_hash"],
        })["build_inputs"] for level in (0, 3)}

    checkout = clean_git_package(work, package)
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}), session(
        server, work / "cold", "file" if store == "sqlite" else "sqlite",
    ) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        imported = client.call("import_package", {"path": str(checkout)})
        assert imported["version_hash"] == package["version_hash"]
        assert inspect(client, implementation, equivalent) == body_hash
        error = client.call("build_package", {**BUILD, "expected_version_hash": BINDING}, succeeds=False)
        assert error["code"] == "MissingDependency", error
        for level, receipt in receipts.items():
            built = client.call("build_package", {**BUILD, "optimize": bool(level), "expected_build_inputs": receipt})
            assert built["build_inputs"] == receipt
            native_oracle(work, captured, built, rustc, level)
    return {"version_hash": package["version_hash"], "implementation": implementation, "body_hash": body_hash,
            "checks_per_build": sum((capacity + 1) * (capacity + 2) for capacity in range(13)) + 256}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    spellings = parser.add_mutually_exclusive_group()
    spellings.add_argument("--equivalent-source", action="store_true")
    spellings.add_argument("--grouped-append", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-stdlib-bounded-append-") as directory:
        receipt = exercise(args.server.resolve(strict=True), Path(directory), args.state_store,
                           args.equivalent_source, args.grouped_append)
        print(json.dumps(receipt, sort_keys=True))
