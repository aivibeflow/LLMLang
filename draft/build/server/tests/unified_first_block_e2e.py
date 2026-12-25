"""Restore the independent shipped first-block components together."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import field_bytes
from mcp_e2e import local
from unified_bootstrap_binary_e2e import (
    BINARY, BINARY_SIGNATURE, OPERATOR, OPERATOR_SIGNATURE, binary_witness, body_hashes,
)
from unified_bootstrap_guard_projector_e2e import (
    author_guard_component, current_spelling, execute_guard, function as compiler_function,
    regenerate_link_guard, selected_links,
    historical, inputs_and_expected, tables,
)
from unified_compound_text_e2e import archived, authored_records, stock_body
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_framing_vector_e2e import (
    FRAMING, PLAIN, author_callers, author_providers, function as scoped_framing_function, header_cases, rows,
    selected_trap, source,
)
from unified_shared_byte_order_e2e import probe_native as check_search
from unified_utf8_transfer_e2e import exercise as exercise_utf8_transfer
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import (
    ORIGINAL as FIRST_BYTE, SEARCH_RULE, UPDATE as APPEND_BYTE, UPDATE_RULE, clean_git_package,
    fixture, inspect, inspect_update, operations,
)
from unified_stdlib_vector_e2e import (
    BYTE_LITERAL, COMPILER, FIELD, PROJECTOR, SCANNER, author_link_emitters, author_offset_emitter, author_prefix,
    author_read_emitter, author_source_rewrites, close_available_projector_dependencies,
    execute as check_vectors, execute_offset_emitter, execute_read_emitter, execute_row_projector,
    historical_row, run_native_witness, rust_byte_literal,
)

LEVELS = (0, 3)
STDLIB = "stdlib"
COMMAND_ROWS = {
    "command_leaf": "bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238",
    "command_multi": "820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1",
    "command_full": "8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b",
    "command_dispatch": "6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3",
}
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
        *shipped_value("append_bytes", "b2328050"),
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
    text_contract, text_body, text_api, text_bind = shipped_value("to_string", "12fb5c46")
    for label, prior, replacement in (
        ("short-buffer", "[0u8; 20]", "[0u8; 19]"),
        ("changed-suffix", "buffer[start..]", "buffer[..]"),
        ("changed-append", "stdlib::append_bytes", "stdlib::append_byte"),
        ("changed-utf8-error", "Err(_) => builtin::trap()", "Err(_) => text"),
        ("reused-owner", "Ok(text) => text", "Ok(text) => { allocation::into_utf8(owner); text }"),
    ):
        changed = text_body["canonical_body"].replace(prior, replacement)
        assert changed != text_body["canonical_body"], label
        error = apply(client, wrapper, label, [text_contract, {**text_body, "canonical_body": changed}],
                      succeeds=False)
        assert error["code"] == "ValidationFailed", error
    false_claim = apply(client, wrapper, "decimal-text-changed-contract", [
        {**text_contract, "rules": [{"kind": "ensures", "predicate": "true"}]}, text_body,
    ], succeeds=False)
    assert "requires its original empty contract" in false_claim["message"], false_claim
    interfaces = client.call("inspect_spg", {"workspace_id": wrapper["workspace_id"], "mode": "raw"})["tables"]["interfaces"]
    append_interface, = (pin for pin, interface in interfaces.items() if interface["name"] == "stdlib.append_bytes")
    old_append, = (row["implHash"] for row in archived("functions") if row["implHash"].startswith("b2328050"))
    wrong = apply(client, wrapper, "decimal-text-wrong-append-pin", [
        {"op": "bind", "interface": append_interface,
         "implementation": old_append,
         "expected_implementation": result["identities"]["append_bytes"], "arch": "x86_64", "os": "linux"},
    ], succeeds=False)
    assert wrong["code"] == "ValidationFailed" and old_append in wrong["message"], wrong
    text = apply(client, wrapper, "stock-owned-decimal-text", [text_contract, text_body, text_api, text_bind])
    text_pin = text["identities"]["to_string"]
    verified = verify(client, text)
    text_proof = verified["report"]["report"]
    trap_checks = [check for check in verified["dependency_upgrade"]["checks"] if check["caller_impl_hash"] == text_pin]
    trap, _ = selected_trap(client)
    assert len(trap_checks) == 2 and all(
        check["status"] == "VERIFIED" and check["impl_hash"] == trap
        and check["qualified_interface"] == "builtin.trap"
        and check["implementation_proof"]["backend"] == "primitive_registry"
        for check in trap_checks
    ), trap_checks
    assert all(row["status"] == "VERIFIED" for row in text_proof["sequence_checks"]), text_proof
    c_string = shipped_value("cstring_from_bytes", "b4199476")
    changed = c_string[1]["canonical_body"].replace("&[0u8]", "&[1u8]")
    assert changed != c_string[1]["canonical_body"]
    refused = apply(client, text, "changed-c-string-terminator",
                    [c_string[0], {**c_string[1], "canonical_body": changed}], succeeds=False)
    assert "changed its allocation, calls or outcomes" in refused["message"], refused
    text = apply(client, text, "stock-owned-c-string", c_string)
    c_string_pin = text["identities"]["cstring_from_bytes"]
    owned = shipped_value("to_owned", "a99aa235")
    append_text = shipped_value("push_str", "a7cedd43")
    append_char = shipped_value("push_char", "fa1dcbe1")
    for key, before, after, text_ops in (
        ("text-self-alias", "text::bytes(other)", "text::bytes(value)", append_text),
        ("zero-text-reservation", "reserve(&mut owner, slice::len(bytes))", "reserve(&mut owner, 0)", append_text),
        ("repeat-text-move", "Ok(text) => text", "Ok(text) => { allocation::into_utf8(owner); text }", owned),
    ):
        edited = text_ops[1]["canonical_body"].replace(before, after)
        assert edited != text_ops[1]["canonical_body"], key
        rejected = apply(client, text, key, [text_ops[0], {**text_ops[1], "canonical_body": edited}], succeeds=False)
        assert rejected["code"] == "ValidationFailed", rejected
    false_claim = apply(client, text, "different-text-contract", [
        {**owned[0], "rules": [{"kind": "ensures", "predicate": "true"}]}, owned[1],
    ], succeeds=False)
    assert "original public contract" in false_claim["message"], false_claim
    text_providers = apply(client, text, "stock-text-copy-and-append", [*owned, *append_text])
    bad_call = append_char[1]["canonical_body"].replace("stdlib::push_str", "stdlib::push_char")
    assert bad_call != append_char[1]["canonical_body"]
    rejected = apply(client, text_providers, "wrong-text-provider",
                     [append_char[0], {**append_char[1], "canonical_body": bad_call}], succeeds=False)
    assert "checked UTF-8 transfer" in rejected["message"], rejected
    text_append_pin = text_providers["identities"]["push_str"]
    text_interfaces = client.call("inspect_spg", {"workspace_id": text_providers["workspace_id"], "mode": "raw"})["tables"]["interfaces"]
    current_push_interface, = (key for key, interface in text_interfaces.items() if interface["name"] == "stdlib.push_str")
    archived_push, = (row["implHash"] for row in archived("functions") if row["implHash"].startswith("a7cedd43"))
    wrong = apply(client, text_providers, "old-text-provider-pin", [{
        "op": "bind", "interface": current_push_interface, "implementation": archived_push,
        "expected_implementation": text_append_pin, "arch": "x86_64", "os": "linux",
    }], succeeds=False)
    assert wrong["code"] == "ValidationFailed" and archived_push in wrong["message"], wrong
    text_caller = apply(client, text_providers, "shipped-text-caller", append_char)
    text_ids = {
        "a99aa235": (text_providers["identities"]["to_owned"], result["identities"]["append_bytes"]),
        "a7cedd43": (text_append_pin, result["identities"]["append_bytes"]),
        "fa1dcbe1": (text_caller["identities"]["push_char"], text_append_pin),
    }
    assembled = verify(client, text_caller)
    c_string_checks = [check for check in assembled["report"]["report"]["sequence_checks"]
                       if check["implementation_hash"] == c_string_pin]
    assert {(check["kind"], check["status"]) for check in c_string_checks} == {
        ("body_conformance", "VERIFIED"), ("public_refinement", "VERIFIED"),
    }, c_string_checks
    for check in c_string_checks:
        assert {edge["implementation_hash"] for edge in check["c_string_providers"]} == {
            result["identities"]["first_byte"], result["identities"]["append_bytes"],
        }, check
    for archived_pin, (current, provider) in text_ids.items():
        sequence_checks = [check for check in assembled["report"]["report"]["sequence_checks"]
                           if check["implementation_hash"] == current]
        assert {"body_conformance", "public_refinement"} <= {check["kind"] for check in sequence_checks}, sequence_checks
        assert all(check["status"] == "VERIFIED" for check in sequence_checks), sequence_checks
        trap_checks = [check for check in assembled["dependency_upgrade"]["checks"] if check["caller_impl_hash"] == current]
        assert len(trap_checks) == (0 if archived_pin == "fa1dcbe1" else 2), trap_checks
        assert all(check["impl_hash"] == trap and check["status"] == "VERIFIED" for check in trap_checks), trap_checks
    package = publish(client, text_caller)
    inspect(client, result["identities"]["first_byte"], search)
    inspect_update(client, result["identities"]["append_byte"], update)
    stored = package_tables(client, STDLIB)["functions"]
    for name, pin in (("result_ok", "0f467c51"), ("decimal_digits", "9d5c2d55"),
                      ("write_decimal_digits", "45e131cf"), ("write_decimal", "7ecf5a08")):
        active = wrapper_pin if name == "write_decimal" else result["identities"][name]
        assert stored[active]["providedContractHash"] == stock_body(pin)[2]
        assert stored[active]["canonicalTextVersion"] == 1
    obligations = package_tables(client, STDLIB)["verification_obligations"]
    for archived_pin, (current, provider) in text_ids.items():
        row = stored[current]
        original_text = next(row for row in archived("functions") if row["implHash"].startswith(archived_pin))
        assert all(row[field] == original_text[field] for field in ("functionSignatureHash", "providedContractHash")), row
        assert row["canonicalTextVersion"] == 1
        spelling = {
            "a99aa235": ("let bytes = text::bytes(value)", "Ok(text) => text"),
            "a7cedd43": ("let bytes = text::bytes(other)", "*value = match allocation::into_utf8(owner)"),
            "fa1dcbe1": ("let encoded = text::encode_scalar(other, &mut buffer)", "stdlib::push_str(value, encoded)"),
        }
        assert all(fragment in row["canonicalBody"] for fragment in spelling[archived_pin]), row
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert current == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"], "arch": row["arch"], "os": row["os"],
        })
        assert {edge["calleeImplHash"] for edge in obligations.values()
                if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == current} == {provider}
        print(f"Shipped {archived_pin} -> {current}, BodyHash {row['bodyHash']}, provider {provider}", flush=True)
    text_row = stored[text_pin]
    original = next(row for row in archived("functions") if row["implHash"].startswith("12fb5c46"))
    assert text_row["providedContractHash"] == original["providedContractHash"]
    assert text_row["functionSignatureHash"] == original["functionSignatureHash"]
    assert text_row["canonicalTextVersion"] == 1
    for spelling in (
        "let mut buffer = [0u8; 20]", "let start = stdlib::write_decimal(&mut buffer, value)",
        "let digits = &buffer[start..]", "let mut owner: Allocation<U8>",
        "allocation::into_utf8(owner)", "Ok(text) => text",
    ):
        assert spelling in text_row["canonicalBody"], text_row
    transfer = text_row["semanticBody"]["body"]["statements"][-1]
    assert transfer["scrutinee"] == {
        "kind": "allocation_into_utf8", "owner": 4, "role": "move", "result": "Result<Text, Allocation<U8>>",
    }
    assert transfer["arms"][1]["pattern"] == {"kind": "err", "payload": {"kind": "wildcard"}}
    assert text_row["bodyHash"] == digest("llmlang-semantic-ast/v1", text_row["semanticBody"])
    assert text_pin == digest("llmlang-implementation/v2", {
        "function_signature_hash": text_row["functionSignatureHash"], "body_hash": text_row["bodyHash"],
        "provided_contract_hash": text_row["providedContractHash"], "arch": text_row["arch"], "os": text_row["os"],
    })
    expected = {wrapper_pin, result["identities"]["append_bytes"]}
    edges = [edge for edge in package_tables(client, STDLIB)["verification_obligations"].values()
             if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == text_pin]
    assert {edge["calleeImplHash"] for edge in edges} == expected, edges
    print(f"Shipped 12fb5c46 -> {text_pin}, BodyHash {text_row['bodyHash']}, local providers {sorted(expected)}",
          flush=True)
    push_row = stored[push_pin]
    assert push_row["providedContractHash"] == stock_body("9ec49a7e")[2]
    assert push_row["canonicalTextVersion"] == 1 and "vector::push(output, value)" in push_row["canonicalBody"]
    assert push_row["semanticBody"] == {"encoding_version": 1, "body": {
        "kind": "generic_vector_push", "type_parameter": 0, "exclusive_vector": 0, "moved_value": 1,
    }}
    return package


def author_compiler(client, stdlib, vectors, dependency_links, *, current_renderer=False):
    _, prefix = author_prefix(client, stdlib, [(name, signature, predicate)
                                                for name, _, signature, _, predicate in vectors])
    _, offset, _ = author_offset_emitter(client, prefix)
    _, read, _, quoted, _ = author_read_emitter(client)
    _, rewrites = author_source_rewrites(client)
    _, links = author_link_emitters(client, quoted)
    close_available_projector_dependencies(client, offset, read, rewrites | links,
                                           renderer_links=dependency_links if current_renderer else None)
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
    package, records = author_guard_component(client, authenticated, field, links=dependency_links)
    row = records[authenticated_pin]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"]), row
    assert row["providedContractHash"] == source(COMPILER, AUTHENTICATED)[0]["providedContractHash"]
    print(f"{AUTHENTICATED} -> {authenticated_pin}, BodyHash {row['bodyHash']}", flush=True)
    hashes = body_hashes(scanner, operator_pin, historical_row(OPERATOR)["providedContractHash"])
    assert tuple(records[pin]["bodyHash"] for pin in (operator_pin, binary_pin)) == hashes
    assert all(row["canonicalTextVersion"] == 1 for row in records.values())
    return author_command_component(client, field, dependency_links)


def author_command_component(client, field, links):
    workspace = open_workspace(client, COMPILER)
    active = {FIELD: field}
    edges = {}
    for name, pin in COMMAND_ROWS.items():
        original, signature, body = source(COMPILER, pin)
        signature = current_spelling(signature)
        body = current_spelling(body)
        call_pattern = r'(?<=call\(")[0-9a-f]{64}(?=",)'
        calls = set(re.findall(call_pattern, body))
        assert calls <= active.keys(), calls
        candidate = re.sub(call_pattern, lambda match: active[match[0]], body)
        if calls:
            rejected = apply(client, workspace, f"{name}-archived-call", [
                PLAIN, *compiler_function(name, signature, body),
            ], succeeds=False)
            assert rejected["code"] in ("MissingDependency", "InvalidArguments", "ValidationFailed"), rejected
        if name in ("command_multi", "command_full"):
            stale = apply(client, workspace, f"{name}-archived-links", [
                PLAIN, *compiler_function(name, signature, candidate),
            ], succeeds=False)
            assert "command guard links differ from the resolved publications" in stale["message"], stale
            candidate = regenerate_link_guard(candidate, links)
        if name == "command_multi":
            wrong_arm = candidate.replace(", false)", ", 0_u8)", 1)
            assert wrong_arm != candidate
            rejected = apply(client, workspace, "mixed-command-tuple-types", [
                PLAIN, *compiler_function(name, signature, wrong_arm),
            ], succeeds=False)
            assert rejected["code"] in ("InvalidArguments", "ValidationFailed"), rejected
        workspace = apply(client, workspace, name, [PLAIN, *compiler_function(name, signature, candidate)])
        active[pin] = workspace["identities"][name]
        edges[active[pin]] = {active[callee] for callee in calls}
    verify(client, workspace)
    package = publish(client, workspace)
    graph = tables(client)
    for old in COMMAND_ROWS.values():
        new = active[old]
        original = source(COMPILER, old)[0]
        row = graph["functions"][new]
        assert row["canonicalTextVersion"] == 1
        assert row["functionSignatureHash"] == original["functionSignatureHash"]
        assert row["providedContractHash"] == original["providedContractHash"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert new == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"],
            "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"],
            "arch": row["arch"], "os": row["os"],
        })
        actual = {edge["calleeImplHash"] for edge in graph["verification_obligations"].values()
                  if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == new}
        assert actual == edges[new], (actual, edges[new])
        print(f"{old} -> {new}, BodyHash {row['bodyHash']}", flush=True)
    return package


def execute_stdlib(work, artifact, level):
    first, append, result, decimal, text, push = [artifact["exports"][f"{STDLIB}.{name}"]
                                     for name in ("first_byte", "append_byte", "result_ok", "write_decimal", "to_string", "push_value")]
    copy, append_text, append_char = [artifact["exports"][f"{STDLIB}.{name}"]
                                     for name in ("to_owned", "push_str", "push_char")]
    c_string = artifact["exports"]["stdlib.cstring_from_bytes"]
    check_vectors(work, artifact, level)
    run_native_witness(work, artifact, level, "text-self-alias", f"""
use llmlang_native::{append_text} as append;
fn main() {{
    let mut target = String::from("η");
    let suffix = target.as_str();
    let _ = append(&mut target, suffix);
}}
""", expected_error="E0502")
    run_native_witness(work, artifact, level, "assembled-stdlib", fr"""
use llmlang_native::{{{first} as first, {append} as append, {result} as result_ok, {decimal} as decimal, {text} as decimal_text, {push} as push, {c_string} as c_string,
    {copy} as copy, {append_text} as append_text, {append_char} as append_char}};
fn main() {{
    for input in [&b""[..], &b"borrowed\xff"[..], &b"a\0b\0"[..], &b"\0tail"[..]] {{
        let result = {{
            let owner = input.to_vec();
            c_string(&owner).unwrap()
        }};
        if let Some(position) = input.iter().position(|byte| *byte == 0) {{
            let error = result.unwrap_err();
            assert_eq!(error.nul_position(), position);
            assert_eq!(error.into_vec(), input);
        }} else {{
            let mut expected = input.to_vec();
            expected.push(0);
            assert_eq!(result.unwrap().into_bytes_with_nul(), expected);
        }}
    }}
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
    let texts = ["", "abc", "é界", "e\u{{301}}", "𐀀🧪", "\0界"];
    for source in texts {{
        let owned = {{
            let borrowed = String::from(source);
            copy(&borrowed).unwrap()
        }};
        assert_eq!(owned.as_bytes(), source.as_bytes());
        for suffix in texts {{
            for reserved in [0, 256] {{
                let mut target = String::with_capacity(reserved);
                target.push_str(source);
                if reserved == 0 {{ target.shrink_to_fit(); }}
                let before = target.capacity();
                let backing = target.as_ptr();
                let expected = [source, suffix].concat();
                let mut suffix_owner = String::from(suffix);
                append_text(&mut target, suffix_owner.as_str()).unwrap();
                assert_eq!(suffix_owner.as_bytes(), suffix.as_bytes());
                suffix_owner.clear();
                assert_eq!(target.as_bytes(), expected.as_bytes());
                assert_eq!(&target.as_bytes()[..source.len()], source.as_bytes());
                if expected.len() <= before {{ assert_eq!(target.as_ptr(), backing); }}
                else {{ assert!(target.capacity() > before); }}
            }}
        }}
        for scalar in ['\0', '\u{{7f}}', '\u{{80}}', '\u{{7ff}}', '\u{{800}}', '\u{{d7ff}}',
                       '\u{{e000}}', '\u{{ffff}}', '\u{{10000}}', '\u{{10ffff}}'] {{
            let mut target = String::from(source);
            let mut expected = target.clone();
            expected.push(scalar);
            append_char(&mut target, scalar).unwrap();
            assert_eq!(target.as_bytes(), expected.as_bytes());
        }}
    }}
    let thresholds = (1..=19).flat_map(|power| {{
        let boundary = 10u64.pow(power);
        [boundary - 1, boundary, boundary + 1]
    }});
    for value in [0, 1, 9, 10, 42_987, i64::MAX as u64, (i64::MAX as u64) + 1, u64::MAX]
        .into_iter().chain(thresholds) {{
        let digits = value.to_string().into_bytes();
        assert_eq!(decimal_text(value).unwrap().as_bytes(), digits);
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


FRAMING_DECIMAL = "4c2f64de640216bbd3c57a0ecac833be1c9a451b5f44e930c5d116e0b6d36e5c"


def author_framing_decimal(client):
    original, signature, archived_body = source(FRAMING, FRAMING_DECIMAL)
    workspace = open_workspace(client, FRAMING)
    push_signature, _, push_contract = stock_body("9ec49a7e")
    contracts = [{"kind": row["kind"], "predicate": row["predicate"]["expression"]}
                 for row in archived("contract_rules") if row["contractHash"] == push_contract]
    wrong_push = push_signature.replace("value: T", "value: U64")
    assert wrong_push != push_signature
    refused = apply(client, workspace, "wrong-decimal-push-signature", [
        PLAIN, {"op": "put_contract", "id": "push", "rules": contracts},
        {"op": "put_interface", "id": "push_api", "name": "stdlib.push_value",
         "signature": wrong_push, "public_contract": local("push")},
        *scoped_framing_function("emit_decimal", signature, current_spelling(archived_body)),
    ], succeeds=False)
    assert refused["code"] in ("InvalidArguments", "ValidationFailed"), refused
    workspace = apply(client, workspace, "exact-decimal-push-requirement", [
        {"op": "put_contract", "id": "push", "rules": contracts},
        {"op": "put_interface", "id": "push_api", "name": "stdlib.push_value",
         "signature": push_signature, "public_contract": local("push")},
    ])
    body = current_spelling(archived_body)
    for label, candidate in (
        ("decimal-zero-divisor", body.replace("% 10", "% 0", 1)),
        ("decimal-short-digits", body.replace("[0_u8; 20]", "[0_u8; 19]")),
        ("decimal-wrong-reverse-order", body.replace("digits[used]);", "digits[0]);")),
    ):
        assert candidate != body
        refusal = apply(client, workspace, label, [
            PLAIN, *scoped_framing_function("emit_decimal", signature, candidate),
        ], succeeds=False)
        assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
    workspace = apply(client, workspace, "shipped-framing-decimal", [
        PLAIN, *scoped_framing_function("emit_decimal", signature, body),
    ])
    verify(client, workspace)
    published = publish(client, workspace)
    pin = workspace["identities"]["emit_decimal"]
    row = package_tables(client, FRAMING)["functions"][pin]
    assert row["canonicalTextVersion"] == 1
    assert row["functionSignatureHash"] == original["functionSignatureHash"]
    assert row["providedContractHash"] == original["providedContractHash"]
    assert digest("llmlang-semantic-ast/v1", row["semanticBody"]) == row["bodyHash"]
    assert [ref["qualified_interface"] for ref in row["packageReferences"]] == ["stdlib.to_vec", "stdlib.push_value"]
    assert row["packageReferences"][1]["required_contract_hash"] == push_contract
    print(f"{FRAMING_DECIMAL} -> {pin}, BodyHash {row['bodyHash']}", flush=True)
    return published


FRAMING_UTF8 = "a80b34f9f6c5025beaeda5747b1e8a1006c609118f090df8f1067a322a09b10b"
FRAMING_JSON = "8506c4516fc1cd90a0cf6ff3eb0f69052d85a9aa742e18665dff440d52b5cbc4"


def author_framing_utf8(client):
    workspace = open_workspace(client, FRAMING)
    scan, scan_signature, scan_body = source(FRAMING, FRAMING_UTF8)
    renderer, renderer_signature, renderer_body = source(FRAMING, FRAMING_JSON)
    scan_body, renderer_body = map(current_spelling, (scan_body, renderer_body))

    def refuses(at, label, ops):
        error = apply(client, at, label, [PLAIN, *ops], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed", "MissingDependency"), error

    for label, candidate in (
        ("frame-utf8-overlong", scan_body.replace("lead >= 194", "lead >= 192")),
        ("frame-utf8-surrogate", scan_body.replace("first > 159", "first > 191")),
        ("frame-utf8-short-window", scan_body.replace("extra > limit - cursor", "extra > limit")),
    ):
        assert candidate != scan_body
        refuses(workspace, label, public_function(FRAMING, "utf8_scan", scan_signature, candidate))

    workspace = apply(client, workspace, "shipped-framing-utf8", [
        PLAIN, *public_function(FRAMING, "utf8_scan", scan_signature, scan_body),
    ])
    scan_pin = workspace["identities"]["utf8_scan"]
    assert renderer_body.count(FRAMING_UTF8) == 1
    refuses(workspace, "frame-json-archived-provider",
            scoped_framing_function("render_json", renderer_signature, renderer_body))
    renderer_body = renderer_body.replace(FRAMING_UTF8, scan_pin)
    wrong = renderer_body.replace("0..=31", "0..=32")
    assert wrong != renderer_body
    refuses(workspace, "frame-json-wrong-control-range",
            scoped_framing_function("render_json", renderer_signature, wrong))
    workspace = apply(client, workspace, "shipped-framing-json", [
        PLAIN, *scoped_framing_function("render_json", renderer_signature, renderer_body),
    ])
    verify(client, workspace)
    published = publish(client, workspace)
    graph = package_tables(client, FRAMING)
    renderer_pin = workspace["identities"]["render_json"]
    for historical_row, implementation in ((scan, scan_pin), (renderer, renderer_pin)):
        stored = graph["functions"][implementation]
        assert stored["canonicalTextVersion"] == 1 and "input" in stored["canonicalBody"]
        for field in ("functionSignatureHash", "providedContractHash"):
            assert stored[field] == historical_row[field]
        assert digest("llmlang-semantic-ast/v1", stored["semanticBody"]) == stored["bodyHash"]
        identity = {
            "function_signature_hash": stored["functionSignatureHash"],
            "body_hash": stored["bodyHash"],
            "provided_contract_hash": stored["providedContractHash"],
        }
        if stored["arch"] or stored["os"]:
            identity.update(arch=stored["arch"], os=stored["os"])
        assert implementation == digest("llmlang-implementation/v2", identity)
        print(f"{historical_row['implHash']} -> {implementation}, BodyHash {stored['bodyHash']}", flush=True)
    stored = graph["functions"][renderer_pin]
    assert [ref["qualified_interface"] for ref in stored["packageReferences"]] == [
        "stdlib.to_vec", "stdlib.extend_from_slice", "stdlib.push_value",
    ]
    edges = {edge["calleeImplHash"] for edge in graph["verification_obligations"].values()
             if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == renderer_pin}
    assert edges == {scan_pin}
    return published


def framing_utf8_oracle(work):
    boundaries = (
        "é", "ࠀ", "\ud7ff", "\ue000", "\uffff", "\U00010000", "\U0010ffff",
        "𝄞漢🙂", "\0\b\t\n\f\r\"\\\x1f\u2028",
    )
    samples = [
        b"", bytes(range(128)), b"\xe0\x9f\xbf", b"\xed\xa0\x80", b"\xf0\x8f\xbf\xbf",
        b"\xf4\x90\x80\x80", b"\xf5\x80\x80\x80", b"\xf0\x90\x80", b"\xe2\x82",
        b"first valid then \x80", b"\xe1x\x80",
    ]
    samples.extend(case.encode("utf-8") for case in boundaries)
    samples.extend(bytes([value]) for value in range(256))
    samples.extend(value.to_bytes(2, "big") for value in range(65536))
    path = work / "framing-json-oracle.bin"
    with path.open("wb") as output:
        for sample in samples:
            try:
                encoded = json.dumps(sample.decode("utf-8"), ensure_ascii=False).encode("utf-8")
            except UnicodeDecodeError:
                encoded = b""
            output.write(len(sample).to_bytes(2, "little"))
            output.write(len(encoded).to_bytes(2, "little"))
            output.write(sample)
            output.write(encoded)
    print(f"Independent UTF-8 / JSON oracle: {len(samples)} samples", flush=True)
    return path


def execute_framing_utf8(work, artifact, level, oracle):
    scan, render = (artifact["exports"][f"{FRAMING}.{name}"] for name in ("utf8_scan", "render_json"))
    run_native_witness(work, artifact, level, "framing-utf8-json", f"""
fn main() {{
    let mut cases: &[u8] = include_bytes!({json.dumps(str(oracle))});
    while !cases.is_empty() {{
        let size = u16::from_le_bytes([cases[0], cases[1]]) as usize;
        let width = u16::from_le_bytes([cases[2], cases[3]]) as usize;
        let input = &cases[4..4 + size];
        let expected = &cases[4 + size..4 + size + width];
        cases = &cases[4 + size + width..];
        assert_eq!(llmlang_native::{scan}(input).unwrap(), width != 0, "{{input:?}}");
        for prefix in [b"".as_slice(), &[0, 0xff, b'\\\\']] {{
            let expected = if width == 0 {{ Vec::new() }} else {{ [prefix, expected].concat() }};
            assert_eq!(llmlang_native::{render}(input, prefix).unwrap(), expected, "{{input:?}}");
        }}
    }}
}}
""")


def execute_framing_decimal(work, artifact, level):
    symbol = artifact["exports"][f"{FRAMING}.emit_decimal"]
    run_native_witness(work, artifact, level, "framing-decimal-control", f"""
fn main() {{
    for word in [0, 1, 2, 3, 18, 19, 20, 99, 100, u64::MAX/2, u64::MAX-1, u64::MAX] {{
        for signed in [false, true] {{
            let reference = if signed {{
                let half = i128::from(word >> 1);
                if word & 1 != 0 {{ (-half - 1).to_string() }} else {{ half.to_string() }}
            }} else {{ word.to_string() }};
            for prefix in [b"".as_slice(), b"field=", &[0, 255, 34]] {{
                let expected = [prefix, reference.as_bytes()].concat();
                assert_eq!(llmlang_native::{symbol}(word, signed, prefix).unwrap(), expected);
            }}
        }}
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


def projector_windows(source_body):
    """Locate the outer opening and the adjacent mode-four and mode-three statements."""
    token_pattern = r'''b?"(?:\\[\s\S]|[^"\\])*"|b?'(?:\\[\s\S]|[^'\\])*'|//[^\n]*|\w+|==|\S'''
    tokens = [match for match in re.finditer(token_pattern, source_body)
              if not match[0].startswith("//")]
    values = [token[0] for token in tokens]
    assert values[0] == "{" and values[-1] == "}" and not {"'", '"'}.intersection(values)
    mode = ["if", "source_mode", "==", "4", "{"]
    stack = []
    launch = []
    closing = {}
    for position, value in enumerate(values):
        if value == "{":
            stack.append(position)
        elif value == "}":
            assert stack, "unmatched projector closing brace"
            closing[stack.pop()] = position
        elif len(stack) == 1 and values[position - 1] == ";" and values[position:position + 5] == mode:
            launch.append(position)
    assert not stack and closing[0] == len(values) - 1
    assert len(launch) == 1, "expected one top-level launcher statement"
    start, = launch
    resume = closing[start + 4] + 1
    assert values[resume:resume + 5] == ["if", "source_mode", "==", "3", "{"]

    def boundary(position):
        offset = tokens[position].start()
        line = source_body.rfind("\n", 0, offset) + 1
        start = line if not source_body[line:offset].strip() else offset
        return len(source_body[:start].encode())

    return len(source_body[:tokens[0].end()].encode()), boundary(start), boundary(resume)


def command_oracle(work):
    """Build archival row frames and independently scan bytes outside quotes."""
    _, _, leaf = source(COMPILER, COMMAND_ROWS["command_leaf"])
    _, _, multi = source(COMPILER, COMMAND_ROWS["command_multi"])

    def remap(text, source_body, before=""):
        def table(name):
            data = re.search(r"^    let " + name + r" = \[(.*?)\n    \];", source_body, re.DOTALL | re.MULTILINE)[1]
            return [rust_byte_literal(token) for token in re.findall(BYTE_LITERAL, data)]
        tokens, replacements = table(before + "operands"), table(before + "lowered")
        lookup = dict(zip(tokens, replacements, strict=True))
        scanner = re.compile(
            rb'''"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|''' + b"|".join(map(re.escape, tokens)), re.DOTALL,
        )
        return scanner.sub(lambda match: lookup.get(match[0], match[0]), text)

    cases = []
    for key, mode in (
        (FIELD, True), (AUTHENTICATED, True), (PROJECTOR, False),
        (COMMAND_ROWS["command_full"], True), (COMMAND_ROWS["command_leaf"], True),
    ):
        row, signature, body = source(COMPILER, key)
        contract = row["providedContractHash"].encode()
        hash_value = row["functionSignatureHash"].encode()
        body = body.encode()
        if key == FIELD:
            header = b"fn field_end(input: &[u8], start: usize) -> usize "
            result = header + remap(body, leaf, "leaf_")
        else:
            arm = multi[multi.index(f'b"{key}" =>'):]
            header = rust_byte_literal(re.search(r"\(&(" + BYTE_LITERAL + r")\[\.\.\], false\)", arm)[1])
            if key == PROJECTOR:
                helper = b"fn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }\n"
                prologue = b"{ if source_mode > 3 { return Vec::new(); }\n"
                opening, start, resume = projector_windows(body.decode())
                assert (opening, start, resume) == (2, 1634, 2188)
                result = helper + header + prologue + remap(body[opening:start], multi) + remap(body[resume:], multi)
            elif key == COMMAND_ROWS["command_full"]:
                bytes_helper = b"fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }\n"
                append_helper = b"fn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }\n"
                result = bytes_helper + append_helper + header + remap(body, multi)
            else:
                result = header + remap(body, multi)
        frame = field_bytes([key.encode(), body, contract, hash_value, row["arch"].encode(),
                             row["os"].encode(), hash_value, signature.encode()])
        assert len(result) > 100
        frame_path, output_path = work / (key + ".row"), work / (key + ".expected")
        frame_path.write_bytes(frame)
        output_path.write_bytes(result)
        cases.append((frame_path, output_path, key, contract.decode(), hash_value.decode(), mode))
    return cases


def active_projector_cases(work, tables):
    """Frame the selected active row and isolate its implementation and body changes."""
    interface, = (key for key, row in tables["interfaces"].items()
                  if row["name"] == f"{COMPILER}.row_projector")
    pin, = (row["implHash"] for row in tables["bindings"].values()
            if row["interfaceHash"] == interface and (row["arch"], row["os"]) == ("x86_64", "linux"))
    row = tables["functions"][pin]
    archive, signature, archived_body = source(COMPILER, PROJECTOR)
    assert pin == row["implHash"] and pin != PROJECTOR
    body = row["canonicalBody"]
    assert row["canonicalTextVersion"] == 1 and body != archived_body
    opening, start, resume = projector_windows(body)
    encoded = body.encode()
    assert (opening, start, resume) != (2, 1634, 2188)
    assert re.search(rb"let platform_ok = if source_mode == 4\b", encoded[opening:start])
    assert encoded[start:resume].lstrip().startswith(b"if source_mode == 4 {")
    assert encoded[resume:].lstrip().startswith(b"if source_mode == 3 {")
    # An earlier apparent launcher enclosed in a literal shifts both cuts by
    # exactly the inserted byte count. Its braces and semicolons are data.
    decoy = b' let quote = b"; if source_mode == 4 { } if source_mode == 3 {";'
    perturbed = (encoded[:opening] + decoy + encoded[opening:]).decode()
    assert projector_windows(perturbed) == (opening, start + len(decoy), resume + len(decoy))
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    assert pin == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"], "arch": row["arch"], "os": row["os"],
    })
    assert (row["arch"], row["os"]) == ("x86_64", "linux")
    assert (archive["arch"], archive["os"]) == ("", "")
    for field in ("providedContractHash", "functionSignatureHash"):
        assert row[field] == archive[field], field
    contract = row["providedContractHash"]
    signature_hash = row["functionSignatureHash"]
    cases = []
    # The current dispatcher parses the legacy branch in portable mode and
    # its selector requires the exact archived implementation and body.
    for label, implementation, body, target in (
        ("active-projector", pin, body, row),
        ("projector-changed-scope", PROJECTOR, archived_body, row),
        ("projector-changed-pin", pin, archived_body, archive),
        ("projector-changed-body", PROJECTOR, body, archive),
    ):
        fields = (implementation, body, contract, signature_hash, target["arch"], target["os"],
                  signature_hash, signature)
        path = work / f"{label}.row"
        path.write_bytes(field_bytes([value.encode() for value in fields]))
        cases.append((label, path, implementation, contract, signature_hash))
    return cases


def execute_command(work, artifact, level, cases, active_cases, archived_links, active_links, archive):
    entry = artifact["exports"][f"{COMPILER}.command_dispatch"]
    assert len(active_links) == len(archived_links) == 128
    stale_stdlib = active_links[:64] + archived_links[64:]
    swapped_links = active_links[64:] + active_links[:64]
    assert len({active_links, stale_stdlib, swapped_links}) == 3
    fixtures = "\n".join(f'''
    check(include_bytes!({json.dumps(str(frame))}), include_bytes!({json.dumps(str(expected))}),
        b"{pin}", b"{contract}", b"{signature}", {str(full).lower()});
''' for frame, expected, pin, contract, signature, full in cases)
    refusals = "\n".join(f'''
    for full in [false, true] {{
        let output = active(include_bytes!({json.dumps(str(frame))}), b"{pin}", b"{contract}",
                            b"{signature}", active_links, full).unwrap();
        assert!(output.is_empty(), "{label} unexpectedly produced {{}} bytes (full={{full}})", output.len());
    }}
''' for label, frame, pin, contract, signature in active_cases)
    run_native_witness(work, artifact, level, "command-dispatch", f"""
extern crate llmlang_historical as historical;
fn check(row: &[u8], expected: &[u8], pin: &[u8], contract: &[u8], signature: &[u8], full: bool) {{
    let archived_links = &{list(archived_links)};
    let active_links = &{list(active_links)};
    let active = llmlang_native::{entry};
    assert_eq!(historical::command(row, pin, contract, signature, archived_links, full), expected);
    assert_eq!(active(row, pin, contract, signature, active_links, full).unwrap(), expected);
    for (input, implementation, required) in [
        (&row[..row.len()-1], pin, contract),
        (row, &[b'9'; 64], contract),
        (row, pin, &[b'9'; 64]),
    ] {{
        assert!(historical::command(input, implementation, required, signature, archived_links, full).is_empty());
        assert!(active(input, implementation, required, signature, active_links, full).unwrap().is_empty());
    }}
    assert!(historical::command(row, pin, contract, signature, b"wrong links", full).is_empty());
    assert!(active(row, pin, contract, signature, b"wrong links", full).unwrap().is_empty());
    assert!(historical::command(row, pin, contract, signature, active_links, full).is_empty());
    assert!(active(row, pin, contract, signature, archived_links, full).unwrap().is_empty());
    for links in [&{list(stale_stdlib)}[..], &{list(swapped_links)}[..]] {{
        assert!(active(row, pin, contract, signature, links, full).unwrap().is_empty());
    }}
}}
fn main() {{
{fixtures}
    let active = llmlang_native::{entry};
    let active_links = &{list(active_links)};
{refusals}
}}
""", historical=archive)


def import_linux_stdio(client, regenerated):
    """Restore the reviewed Linux publications before adding compiler dependencies."""
    receipt = json.loads((regenerated / "replay.json").read_text(encoding="utf-8"))
    assert receipt["schema"] == "llmlang-linux-io-regeneration/v2", receipt
    assert receipt["target"] == {"arch": "x86_64", "os": "linux"}, receipt["target"]
    publications = {}
    for name in ("builtin", "syscalls", STDLIB):
        archive = regenerated / "packages" / name
        restored = client.call("import_package", {"path": str(archive)})
        expected = receipt["publications"][name]
        assert all(restored[key] == expected[key] for key in ("version_hash", "imports")), restored
        publications[name] = {**restored, "package_name": name, "package_path": archive}
    return publications, receipt["publications"][STDLIB]


def check_stdio_build(built, original, level):
    """Keep the reviewed stdio exports and provider bindings in the combined build."""
    assert all(built["exports"].get(name) == symbol
               for name, symbol in original["exports"].items()), built["exports"]
    previous = original["build_inputs"][f"O{level}"]["bindings"]
    retained = built["build_inputs"]["bindings"]
    assert all(binding in retained for binding in previous), (previous, retained)


def capture_replay(client, packages):
    """Record the authored function tables and target receipts before cold import."""
    versions = {package["package_name"]: package["version_hash"] for package in packages}
    records = {name: package_tables(client, name)["functions"] for name in versions}
    targets = (STDLIB, COMPILER, FRAMING)
    receipts = {(name, level): client.call("build_package", {
        "target": "linux-x86_64", "package_name": name, "optimize": bool(level),
        "expected_version_hash": versions[name],
    })["build_inputs"] for name in targets for level in LEVELS}
    return records, receipts


def command_build_links(artifact, restored_compiler):
    """Read the link tuple from the exact imports and resolved build receipt."""
    inputs = artifact["build_inputs"]
    assert inputs["version_hash"] == restored_compiler["version_hash"]
    assert inputs["imports"] == restored_compiler["imports"]
    stdlib, = (row for row in inputs["resolved_dependencies"]
               if row["importer"] == COMPILER and row["library"] == STDLIB)
    assert stdlib["version_hash"] == inputs["imports"][f"{STDLIB}:native_package"], stdlib
    builtin, = (row for row in inputs["resolved_dependencies"]
                if row["importer"] == STDLIB and row["library"] == "builtin")
    assert builtin["version_hash"] == stdlib["imports"]["builtin:native_package"], builtin
    versions = (builtin["version_hash"], stdlib["version_hash"])
    assert all(re.fullmatch(r"[0-9a-f]{64}", version) for version in versions)
    return "".join(versions).encode()


def replay_first_block(server, stage0, work, packages, records, receipts, io_receipt):
    """Restore Git archives in empty stores and execute the complete native witness matrix."""
    oracle = inputs_and_expected()
    cases, _ = header_cases()
    catalog = "".join(sorted({row["functionSignatureHash"] for row in rows(COMPILER, "function_signatures")}))
    versions = {package["package_name"]: package["version_hash"] for package in packages}
    targets = (STDLIB, COMPILER, FRAMING)
    paths = [clean_git_package(work / package["package_name"], package) for package in packages]
    command_cases = command_oracle(work)
    utf8_oracle = framing_utf8_oracle(work)
    archived_guard = historical(stage0, work, LEVELS, f"""
pub fn command(input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8],
               links: &[u8], full: bool) -> Vec<u8> {{
    llmlang_source_{COMMAND_ROWS["command_dispatch"]}(input, implementation, contract, signature, links, full)
}}
""")
    for backend in ("file", "sqlite"):
        with session(server, work / f"cold-{backend}", backend, shutdown_timeout=60) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            for path in paths[1:]:
                assert client.call("import_package", {"path": str(path)}, succeeds=False)["code"] == "MissingDependency"
            restored_packages = {}
            for package, path in zip(packages, paths, strict=True):
                name = package["package_name"]
                restored = client.call("import_package", {"path": str(path)})
                assert restored["version_hash"] == versions[name]
                assert restored["imports"] == package["imports"], restored
                restored_tables = package_tables(client, name)
                assert restored_tables["functions"] == records[name]
                if name == COMPILER:
                    active_command_cases = active_projector_cases(work, restored_tables)
                restored_packages[name] = restored
            links = selected_links(restored_packages["builtin"], restored_packages[STDLIB])
            assert links != oracle[3]
            for level in LEVELS:
                built = {}
                for name in targets:
                    receipt = receipts[name, level]
                    built[name] = client.call("build_package", {
                        "target": "linux-x86_64", "package_name": name, "optimize": bool(level),
                        "expected_build_inputs": receipt,
                    })
                    assert built[name]["build_inputs"] == receipt
                if io_receipt is not None:
                    check_stdio_build(built[STDLIB], io_receipt, level)
                execute_stdlib(work, built[STDLIB], level)
                execute_framing(work, built[FRAMING], level, cases)
                execute_framing_decimal(work, built[FRAMING], level)
                execute_framing_utf8(work, built[FRAMING], level, utf8_oracle)
                check_search(work, built[FRAMING], level, backend, catalog)
                artifact = built[COMPILER]
                command_links = command_build_links(artifact, restored_packages[COMPILER])
                assert command_links == links
                execute_offset_emitter(work, artifact, level)
                execute_read_emitter(work, artifact, level)
                execute_row_projector(work, artifact, level, active_mode_three_links=command_links)
                execute_authenticated(work, artifact, level)
                execute_command(work, artifact, level, command_cases, active_command_cases,
                                oracle[3], command_links, archived_guard[level])
                binary_witness(work, artifact, level, backend)
                size, refusals = execute_guard(work, artifact, level, oracle, archived_guard[level], links=links)
                print(f"{backend} O{level}: stock vector, value, framing, and compiler oracles passed, "
                      f"including the {size}-byte guarded projection and {refusals} refusals", flush=True)
    for name, version in versions.items():
        print(f"{name}: {len(records[name])} function rows, VersionHash {version}", flush=True)
    exercise_utf8_transfer(server, work / "standalone-utf8")
    return paths


def retain_first_block(output, packages, paths, receipts):
    """Retain the exact Git inputs after both cold execution paths pass."""
    if output.exists():
        raise ValueError(f"output already exists: {output}")
    output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=output.parent, prefix=".first-block-") as directory:
        stored = Path(directory) / "verified"
        publications = {}
        for package, path in zip(packages, paths, strict=True):
            name = package["package_name"]
            archive = stored / "packages" / name / "@unified"
            shutil.copytree(path, archive)
            publications[name] = {
                "version_hash": package["version_hash"],
                "imports": package["imports"],
                "archive_files": {str(file.relative_to(archive)): sha256(file.read_bytes()).hexdigest()
                                  for file in archive.rglob("*") if file.is_file()},
                "build_inputs": {f"O{level}": receipts[name, level]
                                 for level in LEVELS if (name, level) in receipts},
            }
        evidence = {
            "schema": "llmlang-first-block-regeneration/v1",
            "target": {"arch": "x86_64", "os": "linux"},
            "publications": publications,
        }
        (stored / "replay.json").write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n",
                                            encoding="utf-8")
        stored.rename(output)


def exercise(server, stage0, work, *, linux_io=None, output=None):
    """Author the first-block closure and verify it independently in both stores."""
    # The assembled publication can take longer than the default daemon shutdown budget.
    with session(server, work / "author", "file", shutdown_timeout=60) as client:
        base, io_receipt = import_linux_stdio(client, linux_io) if linux_io else ({}, None)
        builtin, _, vector_specs, vector_pins = author_providers(
            client, builtin=base.get("builtin"),
            stdlib_workspace=open_workspace(client, STDLIB) if linux_io else None,
        )
        stdlib = author_stdlib(client)
        if io_receipt is not None:
            assert stdlib["imports"]["syscalls:native_package"] == base["syscalls"]["version_hash"]
        compiler = author_compiler(client, stdlib, vector_specs, selected_links(builtin, stdlib))
        author_callers(client, stdlib, vector_specs, vector_pins)
        author_framing_decimal(client)
        framing = author_framing_utf8(client)
        dependencies = (base["syscalls"],) if linux_io else ()
        packages = (builtin, *dependencies, stdlib, compiler, framing)
        records, receipts = capture_replay(client, packages)
    paths = replay_first_block(server, stage0, work, packages, records, receipts, io_receipt)
    if output is not None:
        retain_first_block(output, packages, paths, receipts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("stage0", type=Path)
    parser.add_argument("--linux-io", type=Path, help="output of the reviewed Linux I/O regeneration")
    parser.add_argument("--output", type=Path, help="retain the verified Git packages and receipts")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-first-block-") as directory:
        exercise(args.server.resolve(strict=True), args.stage0.resolve(strict=True), Path(directory),
                 linux_io=args.linux_io.resolve(strict=True) if args.linux_io else None,
                 output=args.output.resolve() if args.output else None)
