"""Publish the compiler's scalar call projector and its bounded providers."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_current_cold_boundary_e2e import call_projection_cases
from bootstrap_decimal_reference import binding, integer, local as let, return_value
from bootstrap_length_reference import fingerprint
from mcp_e2e import local
from stage0_kernel_e2e import link_kernel
from unified_bootstrap_token_e2e import ORIGINAL, PLAIN, QUOTED, QUOTED_SIGNATURE, SIGNATURE, historical_row
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package, fixture, operations as vector_operations
from unified_stdlib_vector_e2e import (
    CLONE, CLONE_RULE, CONTRACT, FIELD, ORIGINAL as EXTEND, TRAP_SIGNATURE,
    clone_operations, run_native_witness,
)

PACKAGE = "bootstrap_rust_compiller"
OPERATOR = "8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4"
BINARY = "a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9"
OPERATOR_SIGNATURE = "(input: ByteSlice, start: USize) -> U8"
BINARY_SIGNATURE = "(input: ByteSlice) -> U8"
CALLER = "407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690"
PROJECT_CALL = "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0"
CALLER_SIGNATURE = '(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, result: "&mut [U8]") -> Bool'
PROJECTOR_SIGNATURE = "(input: ByteSlice) -> ByteVec"
SLICE = "Sequence<U8>"
TARGET = {"target": "linux-x86_64", "package_name": PACKAGE}


def body_hashes(scanner, operator, contract):
    def call(pin, params, roles, result, operands):
        return {
            "kind": "direct_call",
            "reference": {"impl_hash": pin, "required_contract_hash": contract},
            "signature": {"parameters": params, "argument_roles": roles, "result": result},
            "arguments": operands,
        }

    def literal(value):
        return {"kind": "byte_string", "bytes": list(value), "length": len(value)}

    def scan(at, token):
        return call(scanner, [SLICE, "usize", SLICE], ["shared", "value", "shared"],
                    "usize", [binding(0), at, token])

    def length():
        return {"kind": "slice_len", "operand": binding(0)}

    def branch(order, left, right, yes, no):
        return {"kind": "if", "condition": {"kind": "compare", "operator": order, "left": left, "right": right},
                "then_branch": [yes], "else_branch": [no]}

    selection = return_value(integer(0, "u8"))
    for symbol in reversed(b"+-*"):
        selection = branch("less_or_equal", scan(binding(1), literal(bytes([symbol]))), binding(2),
                           return_value(integer(symbol, "u8")), selection)
    operator_hash = fingerprint([SLICE, "usize"], "u8", let(2, "usize", length()), selection)

    def advance(token):
        return {"kind": "assign", "place": {"kind": "local", "id": 1}, "value": scan(binding(1), token)}

    binary_hash = fingerprint([SLICE], "u8",
        let(1, "usize", scan(integer(0), literal(b"{"))),
        advance(literal(b"return")), advance(literal(b"left")),
        let(2, "u8", call(operator, [SLICE, "usize"], ["shared", "value"], "u8", [binding(0), binding(1)])),
        advance({"kind": "array_literal", "length": 1, "elements": [binding(2)]}),
        *(advance(literal(token)) for token in (b"right", b";", b"}", b"")),
        branch("equal", binding(1), length(), return_value(binding(2)), return_value(integer(0, "u8"))),
    )
    return operator_hash, binary_hash


def binary_cases(built):
    """Build the shared operator and binary parsing checks."""
    choose, body = (built["exports"][f"{PACKAGE}.{name}"] for name in ("operator", "binary"))
    return rf"""
    for value in 0..=255u8 {{
        let input = [b'x', b'\t', value];
        let expected = if b"+-*".contains(&value) {{ value }} else {{ 0 }};
        assert_eq!(llmlang_native::{choose}(&input, 1).unwrap(), expected);
        assert_eq!(llmlang_native::{choose}(&input, 3).unwrap(), 0);
        assert_eq!(llmlang_native::{choose}(&input, u64::MAX).unwrap(), 0);
        let mut body = b"{{ return left ".to_vec();
        body.push(value);
        body.extend_from_slice(b" right; }}");
        assert_eq!(llmlang_native::{body}(&body).unwrap(), expected);
    }}
    for op in b"+-*" {{
        let exact = format!("{{{{ return left {{}} right; }}}}", char::from(*op));
        for n in 0..exact.len() {{
            assert_eq!(llmlang_native::{body}(&exact.as_bytes()[..n]).unwrap(), 0);
        }}
        for suffix in 0..=255u8 {{
            let mut full = exact.as_bytes().to_vec();
            full.push(suffix);
            let expected = if b" \t\r\n".contains(&suffix) {{ *op }} else {{ 0 }};
            assert_eq!(llmlang_native::{body}(&full).unwrap(), expected);
        }}
        for bad in ["returnX", "leftX", "rightX"] {{
            let changed = exact.replace(&bad[..bad.len()-1], bad);
            assert_eq!(llmlang_native::{body}(changed.as_bytes()).unwrap(), 0);
        }}
        let escaped = format!(" \r\n{{{{\treturn\tleft\t{{}}\tright\t;\t}}}} \t\r\n", char::from(*op));
        assert_eq!(llmlang_native::{body}(escaped.as_bytes()).unwrap(), *op);
    }}
"""


def binary_witness(work, built, level, backend):
    """Exercise the binary pair in the first-block publication."""
    run_native_witness(work, built, level, backend, f"fn main() {{{binary_cases(built)}}}")


def witness(work, built, level, backend, *, seed=None):
    """Exercise all three exports of the specialized scalar call publication."""
    operands = built["exports"][f"{PACKAGE}.call_operands"]
    program = rf"""
fn main() {{
    {binary_cases(built)}
    let key = "a".repeat(64);
    let contract = "b".repeat(64);
    for (left, first) in [("left", 0), ("right", 1)] {{
        for (right, second) in [("left", 0), ("right", 1)] {{
            for op in b"+-*" {{
                let source = format!("{{{{ let delta = call(\"{{key}}\", \"{{contract}}\", {{left}}, {{right}}); return delta {{}} 1_i32; }}}}", char::from(*op));
                let run = |input: &str, output: &mut [u8]| llmlang_native::{operands}(
                    input.as_bytes(), key.as_bytes(), contract.as_bytes(), output).unwrap();
                let mut output = [255; 3];
                assert!(run(&source, &mut output));
                assert_eq!(output, [first, second, *op]);
                for width in [0, 1, 2, 4, 7] {{
                    let mut output = vec![255; width];
                    assert!(!run(&source, &mut output));
                    assert_eq!(output, vec![255; width]);
                }}
                for end in 0..source.len() {{
                    assert!(!run(&source[..end], &mut output));
                }}
                assert!(!run(&source.replace(&key, &"c".repeat(64)), &mut output));
                assert!(!run(&source.replace(&contract, &"c".repeat(64)), &mut output));
                assert!(!run(&format!("{{source}} x"), &mut output));
            }}
        }}
    }}
}}
"""
    if seed is None:
        run_native_witness(work, built, level, backend, program)
    else:
        directory = work / f"seed-o{level}"
        directory.mkdir()
        rust = seed + program.replace("llmlang_native::", "").encode()
        subprocess.run([link_kernel(directory, rust, level=level)], check=True, timeout=15)


def vector_providers(client):
    builtin = publish(client, apply(client, create(client, "builtin"), "projector-trap", [
        PLAIN, *public_function("builtin", "trap", TRAP_SIGNATURE, "{ builtin__trap() }"),
    ]))
    _, extend_signature, extend = fixture("extend_from_slice", EXTEND)
    _, clone_signature, clone = fixture("to_vec", CLONE)
    workspace = apply(client, create(client, "stdlib"), "projector-trap-requirement", [
        {"op": "put_import", "library": "builtin", "type": "native_package", "version": builtin["version_hash"]},
        PLAIN,
        {"op": "put_interface", "id": "trap", "name": "builtin.trap", "signature": TRAP_SIGNATURE,
         "public_contract": local("plain")},
    ])
    stdlib = publish(client, apply(client, workspace, "projector-vectors", [
        *vector_operations("extend_from_slice", extend_signature, extend, CONTRACT),
        *clone_operations(clone_signature, clone),
    ]))
    return builtin, stdlib, [
        {"op": "put_import", "library": "stdlib", "type": "native_package", "version": stdlib["version_hash"]},
        *({"op": "put_contract", "id": name, "rules": [{"kind": "ensures", "predicate": rule}]}
          for name, rule in (("to_vec", CLONE_RULE), ("extend_from_slice", CONTRACT))),
        *({"op": "put_interface", "id": name + "_required", "name": f"stdlib.{name}",
           "signature": prototype, "public_contract": local(name)}
          for name, prototype in (("to_vec", clone_signature), ("extend_from_slice", extend_signature))),
    ]


def projector_witness(work, built, level, backend, cases):
    symbol = built["exports"][f"{PACKAGE}.project_call"]
    program = f"""
fn main() {{
    let mut cases = include_bytes!({json.dumps(str(cases))}).as_slice();
    let get = |bytes: &mut &[u8]| {{
        let len = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        let (field, rest) = bytes[4..].split_at(len);
        *bytes = rest;
        field.to_vec()
    }};
    while !cases.is_empty() {{
        let input = get(&mut cases);
        let expected = get(&mut cases);
        assert_eq!(llmlang_native::{symbol}(&input).unwrap(), expected);
    }}
}}
"""
    run_native_witness(work, built, level, "projector-" + backend, program)


def exercise(server, work, stage0=None):
    def operations(name, signature, body):
        function = public_function(PACKAGE, name, signature, body)
        if name == "project_call":
            for op in (function[0], function[2]):
                op.update(arch="x86_64", os="linux")
        return [PLAIN, *function]

    def refuse(client, workspace, name, label, signature, body):
        result = apply(client, workspace, label, operations(name, signature, body), succeeds=False)
        assert result["code"] in ("InvalidArguments", "ValidationFailed"), result
        state = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert state["revision"] == workspace["revision"], state
        return result

    def read(client):
        return client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]

    with session(server, work / "author") as client:
        scanner = historical_row(ORIGINAL)
        operator = historical_row(OPERATOR)
        binary = historical_row(BINARY)
        caller_source = historical_row(CALLER)["canonicalBody"]
        projector = historical_row(PROJECT_CALL)["canonicalBody"]
        assert projector.count(BINARY) == 2 and projector.count(CALLER) == 1
        assert all(pin in caller_source for pin in (ORIGINAL, OPERATOR, QUOTED))
        workspace = create(client, PACKAGE)
        staged = apply(client, workspace, "scanner", operations("scan", SIGNATURE, scanner["canonicalBody"]))
        verify(client, staged)
        publish(client, staged)
        scan_pin = staged["identities"]["scan"]
        contract = scanner["providedContractHash"]

        workspace = client.call("open_workspace", {"package_name": PACKAGE})
        source = operator["canonicalBody"].replace(ORIGINAL, scan_pin)
        for label, signature, changed in (
            ("old-scanner", OPERATOR_SIGNATURE, operator["canonicalBody"]),
            ("wrong-scanner-contract", OPERATOR_SIGNATURE, source.replace(contract, "9" * 64)),
            ("wrong-attempt-order", OPERATOR_SIGNATURE, source.replace('b"+"', 'b"/"', 1)),
            ("wrong-offset-type", OPERATOR_SIGNATURE.replace("USize", "U64"), source),
        ):
            refuse(client, workspace, "operator", label, signature, changed)
        staged = apply(client, workspace, "stock-operator", operations("operator", OPERATOR_SIGNATURE, source))
        verify(client, staged)
        publish(client, staged)
        op_pin = staged["identities"]["operator"]

        workspace = client.call("open_workspace", {"package_name": PACKAGE})
        body = binary["canonicalBody"].replace(ORIGINAL, scan_pin).replace(OPERATOR, op_pin)
        for label, changed in (
            ("old-operator", body.replace(op_pin, OPERATOR)),
            ("scanner-as-operator", body.replace(op_pin, scan_pin)),
            ("wrong-token-role", body.replace("&[op][..]", 'b"+"')),
            ("wrong-token-order", body.replace('b"return"', 'b"left"', 1)),
            ("missing-final-scan", body.replace('b"");', 'b"}");')),
        ):
            assert changed != body
            refuse(client, workspace, "binary", label, BINARY_SIGNATURE, changed)

        quoted = historical_row(QUOTED)["canonicalBody"].replace(ORIGINAL, scan_pin)
        staged = apply(client, workspace, "stock-consumer", [
            *operations("binary", BINARY_SIGNATURE, body),
            *public_function(PACKAGE, "quoted", QUOTED_SIGNATURE, quoted),
        ])
        verify(client, staged)
        publication = publish(client, staged)
        binary_pin = staged["identities"]["binary"]
        quoted_pin = staged["identities"]["quoted"]
        workspace = client.call("open_workspace", {"package_name": PACKAGE})
        caller = caller_source.replace("Usize", "USize")
        for old, active in ((ORIGINAL, scan_pin), (OPERATOR, op_pin), (QUOTED, quoted_pin)):
            assert old in caller
            caller = caller.replace(old, active)
        for label, changed in (
            ("old-quoted-provider", caller.replace(quoted_pin, QUOTED)),
            ("operator-as-quote", caller.replace(quoted_pin, op_pin)),
            ("three-byte-guard", caller.replace("slice::len(result) != 3", "slice::len(result) != 4")),
            ("write-outside-buffer", caller.replace("result[2] = op", "result[3] = op")),
            ("loop-without-progress", caller.replace("argument += 1", "argument += 0")),
        ):
            assert changed != caller
            refuse(client, workspace, "call_operands", label, CALLER_SIGNATURE, changed)
        staged = apply(client, workspace, "stock-call-operands", operations("call_operands", CALLER_SIGNATURE, caller))
        verify(client, staged)
        publication = publish(client, staged)
        caller_pin = staged["identities"]["call_operands"]
        tables = read(client)
        expected = body_hashes(scan_pin, op_pin, contract)
        assert body_hashes(ORIGINAL, OPERATOR, contract) == (
            "aa3aa53a9d4c7bd7d56bc90d8f9607c43d3148308adc4a6fb9ec2b0143335c65",
            "2635bdd106da5b73f0c18f7d7dab11e250cebba864e8266460211fec15de59c5",
        )
        for pin, hash_, source_name in ((op_pin, expected[0], "let length"), (binary_pin, expected[1], "let mut at")):
            row = tables["functions"][pin]
            assert row["canonicalTextVersion"] == 1 and source_name in row["canonicalBody"]
            assert row["bodyHash"] == hash_, row
            assert row["implHash"] == digest("llmlang-implementation/v2", {
                "body_hash": hash_, "function_signature_hash": row["functionSignatureHash"],
                "provided_contract_hash": contract,
            })
        actual_edges = {(edge["callerImplHash"], edge["calleeImplHash"], edge["callerRequiredContractHash"])
                        for edge in tables["verification_obligations"].values()
                        if edge["kind"] == "call_compatibility" and edge["callerImplHash"] in (op_pin, binary_pin)}
        assert actual_edges == {(op_pin, scan_pin, contract), (binary_pin, scan_pin, contract),
                                (binary_pin, op_pin, contract)}, actual_edges
        caller_row = tables["functions"][caller_pin]
        archive = historical_row(CALLER)
        assert caller_row["canonicalTextVersion"] == 1 and "let mut argument" in caller_row["canonicalBody"]
        assert caller_row["functionSignatureHash"] == archive["functionSignatureHash"]
        assert caller_row["providedContractHash"] == archive["providedContractHash"]
        assert caller_row["bodyHash"] == digest("llmlang-semantic-ast/v1", caller_row["semanticBody"])
        archived_ast = json.dumps(caller_row["semanticBody"])
        for active, historical in ((scan_pin, ORIGINAL), (op_pin, OPERATOR), (quoted_pin, QUOTED)):
            archived_ast = archived_ast.replace(active, historical)
        comparison = Path(__file__).with_name("fixtures") / "package_equivalence_snapshot.json"
        original, = (row for row in json.loads(comparison.read_bytes())["rows"] if row["impl_hash"] == CALLER)
        assert original["status"] == "EQUIVALENT"
        assert digest("llmlang-semantic-ast/v1", json.loads(archived_ast)) == original["body_hash"]
        assert {(edge["calleeImplHash"], edge["callerRequiredContractHash"])
                for edge in tables["verification_obligations"].values()
                if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == caller_pin
                } == {(pin, contract) for pin in (scan_pin, quoted_pin, op_pin)}
        dump = Path(publication["package_path"]) / "functions.dump"
        initial_bytes = dump.read_bytes()
        workspace = client.call("open_workspace", {"package_name": PACKAGE})
        trivia = apply(client, workspace, "trivia-only", [
            PLAIN,
            {**public_function(PACKAGE, "operator", OPERATOR_SIGNATURE, source)[0],
             "canonical_body": source.replace("let length", "let /* trivia */   length")},
            {**public_function(PACKAGE, "binary", BINARY_SIGNATURE, body)[0],
             "canonical_body": body.replace("let mut at", "let mut /* trivia */   at")},
        ])
        assert (trivia["identities"]["operator"], trivia["identities"]["binary"]) == (op_pin, binary_pin)
        assert publish(client, trivia)["version_hash"] == publication["version_hash"]
        assert dump.read_bytes() == initial_bytes
        helper_checkout = clean_git_package(work / "helpers", publication)
        builtin, stdlib, requirements = vector_providers(client)
        workspace = client.call("open_workspace", {"package_name": PACKAGE})
        field = historical_row(FIELD)["canonicalBody"].replace("Usize", "USize")
        providers = apply(client, workspace, "field-reader-and-vectors", [
            *requirements,
            *operations("field_end", "(input: ByteSlice, start: USize) -> USize", field),
        ])
        field_pin = providers["identities"]["field_end"]
        source = projector.replace("Usize", "USize")
        for old, active in ((FIELD, field_pin), (BINARY, binary_pin), (CALLER, caller_pin)):
            source = source.replace(old, active)
        for label, changed in (
            ("old-field-reader", source.replace(field_pin, FIELD)),
            ("old-writer", source.replace(caller_pin, CALLER)),
            ("helper-as-writer", source.replace(caller_pin, binary_pin)),
            ("short-table", source.replace("USize; 14", "USize; 13")),
            ("changed-roles", source.replace("(6, 0, op)", "(0, 6, op)")),
            ("changed-window", source.replace("starts[helper + 2]", "starts[helper + 3]")),
            ("shared-output", source.replace("&mut operands[..]", "&operands[..]")),
        ):
            assert changed != source
            refuse(client, providers, "project_call", label, PROJECTOR_SIGNATURE, changed)
        staged = apply(client, providers, "stock-projector", operations("project_call", PROJECTOR_SIGNATURE, source))
        proof = verify(client, staged)
        projector_pin = staged["identities"]["project_call"]
        report = proof["report"]["report"]
        assert report["status"] == "NO_OBLIGATIONS" and projector_pin in report["no_behavioral_obligations"], report
        vector_checks = [check for check in proof["dependency_upgrade"]["checks"]
                         if check["caller_impl_hash"] == projector_pin]
        assert {check["qualified_interface"] for check in vector_checks} == {
            "stdlib.to_vec", "stdlib.extend_from_slice",
        }
        assert all(check["status"] == "VERIFIED" for check in vector_checks), vector_checks
        publication = publish(client, staged)
        tables = read(client)
        projector_row = tables["functions"][projector_pin]
        assert projector_row["canonicalTextVersion"] == 1
        assert projector_row["bodyHash"] == digest("llmlang-semantic-ast/v1", projector_row["semanticBody"])
        assert [(row["qualified_interface"], row["package_slot"]) for row in projector_row["packageReferences"]] == [
            ("stdlib.to_vec", "stdlib"), ("stdlib.extend_from_slice", "stdlib"),
        ]
        edges = {edge["calleeImplHash"] for edge in tables["verification_obligations"].values()
                 if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == projector_pin}
        assert {field_pin, binary_pin, caller_pin} <= edges, edges
        builtin_checkout = clean_git_package(work / "builtin", builtin)
        stdlib_checkout = clean_git_package(work / "stdlib", stdlib)
        checkout = clean_git_package(work / "git", publication)
        receipts = {level: client.call("build_package", {**TARGET, "optimize": bool(level)})["build_inputs"]
                    for level in (0, 3)}

    stage0_exports = None
    cases = work / "projector-cases.bin"
    cases.write_bytes(b"".join(len(field).to_bytes(4, "little") + field
                              for _, data, expected in call_projection_cases() for field in (data, expected)))
    for backend in ("file", "sqlite"):
        with session(server, work / backend, backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            client.call("import_package", {"path": str(builtin_checkout)})
            client.call("import_package", {"path": str(stdlib_checkout)})
            loaded = client.call("import_package", {"path": str(checkout)})
            assert loaded["version_hash"] == publication["version_hash"]
            assert read(client)["functions"] == tables["functions"]
            wrong = client.call("build_package", {**TARGET, "expected_version_hash": "0" * 64},
                                succeeds=False)
            assert wrong["code"] == "MissingDependency", wrong
            workspace = client.call("open_workspace", {"package_name": PACKAGE})
            error = refuse(client, workspace, "binary", "cold-old-operator", BINARY_SIGNATURE,
                           body.replace(op_pin, OPERATOR))
            assert "missing exact bootstrap operator" in error["message"], error
            refuse(client, workspace, "call_operands", "cold-old-quoted", CALLER_SIGNATURE,
                   caller.replace(quoted_pin, QUOTED))
            print(f"Restored {CALLER[:8]} as {caller_pin} on {backend}.")
            for level, receipt in receipts.items():
                built = client.call("build_package", {**TARGET, "optimize": bool(level),
                                    "expected_build_inputs": receipt})
                assert built["build_inputs"] == receipt
                witness(work, built, level, backend)
                projector_witness(work, built, level, backend, cases)
                stage0_exports = built["exports"]
    if stage0 is not None:
        seed = subprocess.check_output([stage0, helper_checkout], timeout=60)
        seed_build = {"exports": stage0_exports}
        for level in (0, 3):
            witness(work, seed_build, level, "seed", seed=seed)
        print("Cold Stage 0 Rust seed replay passed at O0/O3.")
    print(f"Operator: {op_pin} / {expected[0]}; consumer: {binary_pin} / {expected[1]}")
    print(f"Call operands: {caller_pin} / {caller_row['bodyHash']}")
    print(f"Project call: {projector_pin} / {projector_row['bodyHash']}")
    print(f"Cold call projector publication {publication['version_hash']} verified on File/SQLite O0/O3.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--stage0", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-binary-helpers-") as work:
        exercise(args.server.resolve(strict=True), Path(work), args.stage0)
