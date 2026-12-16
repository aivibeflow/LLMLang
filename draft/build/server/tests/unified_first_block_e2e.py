"""Restore the independent shipped first-block components together."""

import argparse
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_bootstrap_binary_e2e import (
    BINARY, BINARY_SIGNATURE, OPERATOR, OPERATOR_SIGNATURE, body_hashes, witness as check_binary,
)
from unified_bootstrap_guard_projector_e2e import (
    author_guard_component, current_spelling, execute_guard, function as compiler_function,
    historical, inputs_and_expected, tables,
)
from unified_compound_text_e2e import archived, authored_records, stock_body
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_framing_vector_e2e import (
    FRAMING, PLAIN, author_callers, author_providers, header_cases, rows, source,
)
from unified_shared_byte_order_e2e import probe_native as check_search
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import (
    ORIGINAL as FIRST_BYTE, SEARCH_RULE, UPDATE as APPEND_BYTE, UPDATE_RULE, clean_git_package,
    fixture, inspect, inspect_update, operations,
)
from unified_stdlib_vector_e2e import (
    BYTE_LITERAL, COMPILER, SCANNER, author_link_emitters, author_offset_emitter, author_prefix,
    author_read_emitter, author_source_rewrites, close_available_projector_dependencies,
    execute as check_vectors, execute_offset_emitter, execute_read_emitter, execute_row_projector,
    historical_row, run_native_witness, rust_byte_literal,
)

LEVELS = (0, 3)
STDLIB = "stdlib"
AUTHENTICATED = "184ee0382ceda231744b3f3fe8e0b4f7876466bf3461b099bec057ba1a61acb9"


def open_workspace(client, name):
    return client.call("open_workspace", {"package_name": name})


def package_tables(client, name):
    return client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]


def author_stdlib(client):
    workspace, digits, failure, _ = authored_records(client, open_workspace(client, STDLIB), STDLIB, True)
    abi = {"abi": "linux-x86_64-sysv", "version": 1}
    layouts = []
    for name, pin in (("digits", digits), ("failure", failure)):
        layouts.extend([
            {"op": "put_structure_layout", "id": name + "_layout", "structure": pin,
             "target_abi_profile": abi, "fields": []},
            {"op": "put_structure_type", "id": name + "_type", "layout": local(name + "_layout")},
        ])
    workspace = apply(client, workspace, "stock-layouts", layouts)
    source_declaration = next(row["structImplHash"] for row in archived("structures")
                              if row["canonicalDeclaration"]["name"] == "stdlib.DecimalDigits")

    def shipped_value(name, archived_pin):
        signature, body, contract = stock_body(archived_pin)
        changes = public_function(STDLIB, name, current_spelling(signature).replace(source_declaration, digits),
                                  current_spelling(body).replace(source_declaration, digits))
        for change in changes:
            if change["op"] in ("put_function", "bind"):
                change.update(arch="x86_64", os="linux")
            if change["op"] == "put_function":
                change["provided_contract"] = local(name + "_contract")
            if change["op"] == "put_interface":
                change["public_contract"] = local(name + "_contract")
        rules = [{"kind": row["kind"], "predicate": row["predicate"]["expression"]}
                 for row in archived("contract_rules") if row["contractHash"] == contract]
        return [{"op": "put_contract", "id": name + "_contract", "rules": rules}, *changes]

    search, search_signature, search_source = fixture("first_byte", FIRST_BYTE)
    update, update_signature, update_source = fixture("append_byte", APPEND_BYTE)
    push = shipped_value("push_value", "9ec49a7e")
    for label, body in (
        ("wrong-reservation", push[1]["canonical_body"].replace("reserve(output, 1)", "reserve(output, 0)")),
        ("reused-move", push[1]["canonical_body"].replace("vector::push(output, value);",
                                                          "vector::push(output, value); vector::push(output, value);")),
    ):
        assert body != push[1]["canonical_body"]
        rejected = apply(client, workspace, label, [push[0], {**push[1], "canonical_body": body}], succeeds=False)
        assert rejected["code"] == "ValidationFailed", rejected
    bad_contract = {**push[0], "rules": [{"kind": "ensures", "predicate": "true"}]}
    rejected = apply(client, workspace, "false-push-contract", [bad_contract, push[1]], succeeds=False)
    assert "exact move-to-tail contract" in rejected["message"], rejected
    result = apply(client, workspace, "stock-value-and-ownership-providers", [
        *push,
        *operations("first_byte", search_signature, search_source, SEARCH_RULE),
        *operations("append_byte", update_signature, update_source, UPDATE_RULE),
        *shipped_value("result_ok", "0f467c51"),
        *shipped_value("decimal_digits", "9d5c2d55"),
        *shipped_value("write_decimal_digits", "45e131cf"),
    ])
    wrapper = apply(client, result, "stock-decimal-caller", shipped_value("write_decimal", "7ecf5a08"))
    proof = verify(client, wrapper)["report"]["report"]
    wrapper_pin = wrapper["identities"]["write_decimal"]
    for kind in ("sequence_checks", "record_result_checks"):
        assert [row["status"] for row in proof[kind] if row.get("caller_impl_hash") == wrapper_pin] == ["VERIFIED"], proof[kind]
    push_pin = result["identities"]["push_value"]
    checks = [check for check in proof["sequence_checks"] if check["implementation_hash"] == push_pin]
    assert {(check["kind"], check["status"]) for check in checks} == {
        ("body_conformance", "VERIFIED"), ("public_refinement", "VERIFIED"),
    }, checks
    package = publish(client, wrapper)
    inspect(client, result["identities"]["first_byte"], search)
    inspect_update(client, result["identities"]["append_byte"], update)
    stored = package_tables(client, STDLIB)["functions"]
    for name, pin in (("result_ok", "0f467c51"), ("decimal_digits", "9d5c2d55"),
                      ("write_decimal_digits", "45e131cf"), ("write_decimal", "7ecf5a08")):
        active = wrapper_pin if name == "write_decimal" else result["identities"][name]
        assert stored[active]["providedContractHash"] == stock_body(pin)[2]
        assert stored[active]["canonicalTextVersion"] == 1
    push_row = stored[push_pin]
    assert push_row["providedContractHash"] == stock_body("9ec49a7e")[2]
    assert push_row["canonicalTextVersion"] == 1 and "vector::push(output, value)" in push_row["canonicalBody"]
    assert push_row["semanticBody"] == {"encoding_version": 1, "body": {
        "kind": "generic_vector_push", "type_parameter": 0, "exclusive_vector": 0, "moved_value": 1,
    }}
    return package


def author_compiler(client, stdlib, vectors):
    _, prefix = author_prefix(client, stdlib, [(name, signature, predicate)
                                                for name, _, signature, _, predicate in vectors])
    _, offset, _ = author_offset_emitter(client, prefix)
    _, read, _, quoted, _ = author_read_emitter(client)
    _, rewrites = author_source_rewrites(client)
    _, links = author_link_emitters(client, quoted)
    close_available_projector_dependencies(client, offset, read, rewrites | links)
    public = tables(client)
    scanner_hash = "f3df7643d615f21861c58286608439026da9f776249663bfcfe09af98ca86a63"
    scanner, = (pin for pin, row in public["functions"].items() if row["bodyHash"] == scanner_hash)
    field = "bbfb4499c22449c9ec2f20b8f6e98608aec26163eb2052c6d04403e51f582c74"
    assert field in public["functions"]
    workspace = open_workspace(client, COMPILER)
    operator = apply(client, workspace, "stock-operator", [PLAIN, *public_function(
        COMPILER, "operator", OPERATOR_SIGNATURE,
        historical_row(OPERATOR)["canonicalBody"].replace(SCANNER, scanner))])
    operator_pin = operator["identities"]["operator"]
    binary = apply(client, operator, "stock-binary-consumer", [PLAIN, *public_function(
        COMPILER, "binary", BINARY_SIGNATURE,
        historical_row(BINARY)["canonicalBody"].replace(SCANNER, scanner).replace(OPERATOR, operator_pin))])
    binary_pin = binary["identities"]["binary"]
    _, signature, body = source(COMPILER, AUTHENTICATED)
    authenticated = apply(client, binary, "stock-authenticated-source", [
        PLAIN, *compiler_function("authenticated_source", signature, current_spelling(body)),
    ])
    authenticated_pin = authenticated["identities"]["authenticated_source"]
    package, records = author_guard_component(client, authenticated, field)
    row = records[authenticated_pin]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"]), row
    assert row["providedContractHash"] == source(COMPILER, AUTHENTICATED)[0]["providedContractHash"]
    print(f"{AUTHENTICATED} -> {authenticated_pin}, BodyHash {row['bodyHash']}", flush=True)
    hashes = body_hashes(scanner, operator_pin, historical_row(OPERATOR)["providedContractHash"])
    assert tuple(records[pin]["bodyHash"] for pin in (operator_pin, binary_pin)) == hashes
    assert all(row["canonicalTextVersion"] == 1 for row in records.values())
    return package


def execute_stdlib(work, artifact, level):
    first, append, result, decimal, push = [artifact["exports"][f"{STDLIB}.{name}"]
                                     for name in ("first_byte", "append_byte", "result_ok", "write_decimal", "push_value")]
    check_vectors(work, artifact, level)
    run_native_witness(work, artifact, level, "assembled-stdlib", f"""
use llmlang_native::{{{first} as first, {append} as append, {result} as result_ok, {decimal} as decimal, {push} as push}};
fn main() {{
    assert_eq!(result_ok(Ok::<u64, u8>(7)), Some(7));
    assert_eq!(result_ok(Err::<u64, u8>(12)), None);
    let mut bytes = vec![5u8, 6];
    for byte in 0..=255u8 {{ push(&mut bytes, byte); }}
    assert_eq!(&bytes[..2], &[5, 6]);
    assert!(bytes[2..].iter().copied().eq(0..=255));
    let prior = Box::new(1u64);
    let moved = Box::new(u64::MAX);
    let prior_address = &*prior as *const u64;
    let moved_address = &*moved as *const u64;
    let mut owners = vec![prior];
    push(&mut owners, moved);
    assert_eq!(owners.len(), 2);
    assert_eq!(&*owners[0] as *const u64, prior_address);
    assert_eq!(&*owners[1] as *const u64, moved_address);
    assert_eq!(*owners[1], u64::MAX);
    let bytes: Vec<u8> = (0..=255).rev().collect();
    for byte in 0..=255u8 {{
        assert_eq!(first(&bytes, byte).unwrap(), Some(u64::from(255 - byte)));
        assert_eq!(first(&[], byte).unwrap(), None);
        for index in [0u64, 4, 5, u64::MAX] {{
            let mut guarded = [17, 0, 1, 2, 3, 4, 19];
            let mut expected = guarded;
            let next = if index < 5 {{
                expected[index as usize + 1] = byte;
                index + 1
            }} else {{ index }};
            assert_eq!(append(&mut guarded[1..6], index, byte).unwrap(), next);
            assert_eq!(guarded, expected);
        }}
    }}
    for value in [0, 1, 9, 10, 42_987, i64::MAX as u64, (i64::MAX as u64) + 1, u64::MAX] {{
        let digits = value.to_string().into_bytes();
        for capacity in [0usize, 1, 18, 19, 20, 21, 39, 64] {{
            let mut output = vec![29; capacity];
            let offset = if capacity < 20 {{ capacity }} else {{ capacity - digits.len() }};
            assert_eq!(decimal(&mut output, value).unwrap(), offset as u64);
            if capacity >= 20 {{ assert_eq!(output[offset..], digits); }}
            assert!(output[..offset].iter().all(|byte| *byte == 29));
        }}
    }}
}}
""")


def execute_authenticated(work, built, level):
    _, _, body = source(COMPILER, AUTHENTICATED)
    entries = [rust_byte_literal(match) for match in re.findall(BYTE_LITERAL, body)][:6]
    headers = dict(zip(entries[::2], entries[1::2], strict=True))
    def table(name):
        text = re.search(r"let " + name + r" = \[(.*?)\n    \];", body, re.DOTALL)[1]
        return [rust_byte_literal(match) for match in re.findall(BYTE_LITERAL, text)]
    operands, replacements = table("operands"), table("lowered")
    lookup = dict(zip(operands, replacements, strict=True))
    token = re.compile(rb""""(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|""" + b"|".join(map(re.escape, operands)), re.DOTALL)
    candidates = [b"", b"stdlib::to_vec(U8); 'U8' \"Usize\"", b"USize Usize",
                  b" ".join(operands), b"\x00\xff"]
    cases = [(payload, signature, prefix + token.sub(lambda match: lookup.get(match[0], match[0]), payload))
             for signature, prefix in headers.items() for payload in candidates]
    cases.extend((payload, next(iter(headers)), b"") for payload in (b'"unterminated', b"'\\"))
    cases.append((b"Usize", b"wrong signature", b""))
    case_table = ",\n".join(f"(&{list(payload)}, &{list(signature)}, &{list(expected)})"
                               for payload, signature, expected in cases)
    symbol = built["exports"][f"{COMPILER}.authenticated_source"]
    run_native_witness(work, built, level, "authenticated-source", f"""
fn main() {{
    let cases: &[(&[u8], &[u8], &[u8])] = &[{case_table}];
    for (input, signature, expected) in cases {{
        assert_eq!(llmlang_native::{symbol}(input, signature).unwrap(), *expected);
    }}
}}
""")


def execute_framing(work, built, level, cases):
    path, content, header = [built["exports"][f"{FRAMING}.{name}"]
                             for name in ("path_material", "content_material", "header_fields")]
    case_table = ",\n".join(f"(&{list(data)}, {expected}u64)" for data, expected in cases)
    prefix = list(b'llmlang-spg-content/v1\0{"content":')
    separator = list(b',"key":"')
    suffix = list(b'"}')
    run_native_witness(work, built, level, "assembled-framing", f"""
use llmlang_native::{{{path} as path, {content} as content, {header} as header}};
fn main() {{
    let frames: &[(&[u8], u64)] = &[{case_table}];
    for (frame, expected) in frames {{ assert_eq!(header(frame).unwrap(), *expected); }}
    for byte in 0..=255u8 {{
        let payload = [byte, b'"', 0, 255 - byte];
        let (left, right) = payload.split_at(2);
        assert_eq!(path(left, right).unwrap(), payload);
        assert_eq!(content(left, right).unwrap(),
            [&{prefix}[..], right, &{separator}, left, &{suffix}].concat());
    }}
}}
""")


def exercise(server, stage0, work):
    oracle = inputs_and_expected()
    cases, _ = header_cases()
    catalog = "".join(sorted({row["functionSignatureHash"] for row in rows(COMPILER, "function_signatures")}))
    with session(server, work / "author", "file") as client:
        builtin, _, vector_specs, vector_pins = author_providers(client)
        stdlib = author_stdlib(client)
        compiler = author_compiler(client, stdlib, vector_specs)
        framing, _ = author_callers(client, stdlib, vector_specs, vector_pins)
        packages = (builtin, stdlib, compiler, framing)
        versions = {package["package_name"]: package["version_hash"] for package in packages}
        records = {name: package_tables(client, name)["functions"] for name in versions}
        targets = (STDLIB, COMPILER, FRAMING)
        receipts = {(name, level): client.call("build_package", {
            "target": "linux-x86_64", "package_name": name, "optimize": bool(level),
            "expected_version_hash": versions[name],
        })["build_inputs"] for name in targets for level in LEVELS}
    paths = [clean_git_package(work / package["package_name"], package) for package in packages]
    archived_guard = historical(stage0, work, LEVELS)
    for backend in ("file", "sqlite"):
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            for path in paths[2:]:
                assert client.call("import_package", {"path": str(path)}, succeeds=False)["code"] == "MissingDependency"
            for name, path in zip(versions, paths, strict=True):
                restored = client.call("import_package", {"path": str(path)})
                assert restored["version_hash"] == versions[name]
                assert package_tables(client, name)["functions"] == records[name]
            for level in LEVELS:
                built = {}
                for name in targets:
                    receipt = receipts[name, level]
                    built[name] = client.call("build_package", {
                        "target": "linux-x86_64", "package_name": name, "optimize": bool(level),
                        "expected_build_inputs": receipt,
                    })
                    assert built[name]["build_inputs"] == receipt
                execute_stdlib(work, built[STDLIB], level)
                execute_framing(work, built[FRAMING], level, cases)
                check_search(work, built[FRAMING], level, backend, catalog)
                artifact = built[COMPILER]
                execute_offset_emitter(work, artifact, level)
                execute_read_emitter(work, artifact, level)
                execute_row_projector(work, artifact, level)
                execute_authenticated(work, artifact, level)
                check_binary(work, artifact, level, backend)
                size, refusals = execute_guard(work, artifact, level, oracle, archived_guard[level])
                print(f"{backend} O{level}: stock vector, value, framing, and compiler oracles passed, "
                      f"including the {size}-byte guarded projection and {refusals} refusals", flush=True)
    for name, version in versions.items():
        print(f"{name}: {len(records[name])} function rows, VersionHash {version}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("stage0", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-first-block-") as directory:
        exercise(args.server.resolve(strict=True), args.stage0.resolve(strict=True), Path(directory))
