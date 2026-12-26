"""Publish the shipped decimal writer and replay its proof and native output."""

import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

from bootstrap_decimal_reference import arithmetic, binding, integer, return_value
from mcp_e2e import local, scope
from unified_compound_text_e2e import archived, stock_body, TARGET
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness


def exercise(server, work):
    declaration = next(row for row in archived("structures")
                       if row["canonicalDeclaration"]["name"] == "stdlib.DecimalDigits")
    digits = declaration["canonicalDeclaration"]
    fields = [field["name"] for field in digits["fields"]]
    signature, source, contract = stock_body("45e131cf")
    constructor_signature, constructor_source, constructor_contract = stock_body("9d5c2d55")
    wrapper_signature, wrapper_source, wrapper_contract = stock_body("7ecf5a08")
    wrapper_signature = wrapper_signature.replace("Usize", "USize")
    constructor_rule, = (row for row in archived("contract_rules")
                         if row["contractHash"] == constructor_contract)
    constructor_predicate = constructor_rule["predicate"]["expression"]
    source = source.replace("Usize", "USize")
    predicate = "writes_trimmed_record_suffix(dst, digits, 48)"
    name = "stdlib"
    function = "write_decimal_digits"

    def constructor(pin, text, id_="decimal_digits", *, candidate=None, claim=constructor_predicate,
                    contract_id="record_result"):
        changes = public_function(
            name, id_, candidate or constructor_signature.replace(declaration["structImplHash"], pin), text,
        )
        for change in changes:
            if change["op"] in ("put_function", "bind"):
                change.update(arch="x86_64", os="linux")
            if change["op"] == "put_function":
                change["provided_contract"] = local(contract_id)
            if change["op"] == "put_interface":
                change["public_contract"] = local(contract_id)
        return [{"op": "put_contract", "id": contract_id, "rules": [
            {"kind": "ensures", "predicate": claim},
        ]}, *changes]

    def author_layout(client):
        workspace = create(client, name)
        workspace = apply(client, workspace, "declaration", [{
            "op": "put_structure", "id": "digits", "name": digits["name"], "parents": [],
            "fields": [{"name": field, "type": "U8"} for field in fields],
            "copy_policy": digits["copyPolicy"],
        }])
        pin = workspace["identities"]["digits"]
        abi = {"abi": "linux-x86_64-sysv", "version": 1}
        workspace = apply(client, workspace, "exact-layout", [
            {"op": "put_structure_layout", "id": "layout", "structure": pin,
             "target_abi_profile": abi, "fields": []},
            {"op": "put_structure_type", "id": "type", "layout": local("layout")},
        ])
        type_hash = workspace["identities"]["type"]
        layout_hash = workspace["identities"]["layout"]
        return workspace, pin, type_hash, layout_hash

    def wrapper(text):
        changes = public_function(name, "write_decimal", wrapper_signature, text)
        for change in changes:
            if change["op"] in ("put_function", "bind"):
                change.update(arch="x86_64", os="linux")
        return [{"op": "put_contract", "id": "plain", "rules": []}, *changes]

    with session(server, work / "author") as client:
        workspace, pin, type_hash, layout_hash = author_layout(client)
        missing = apply(client, workspace, "unselected-writer", wrapper(wrapper_source), succeeds=False)
        assert "missing exact stdlib.write_decimal_digits binding" in missing["message"], missing
        for label, archive_pin, expected in (
            ("owned-c-string-unbound", "b4199476", "missing exact stdlib.first_byte binding"),
            ("owned-decimal-text-unbound", "12fb5c46", "missing exact stdlib.write_decimal binding"),
        ):
            blocked_signature, blocked_body, blocked_contract = stock_body(archive_pin)
            rules = [{"kind": rule["kind"], "predicate": rule["predicate"]["expression"]}
                     for rule in archived("contract_rules") if rule["contractHash"] == blocked_contract]
            operations = public_function(name, "owned_boundary", blocked_signature, blocked_body)
            for operation in operations:
                if operation["op"] in ("put_function", "bind"):
                    operation.update(arch="x86_64", os="linux")
            probe = workspace
            if archive_pin == "b4199476":
                # The current wrapper resolves append and trap before scan.
                # Keep both prerequisites in a separate unpublished workspace.
                from current_framing_catalog_e2e import PROVIDERS
                from unified_stdlib_bounded_append_e2e import RULE, shipped_append

                builtin = client.call("import_package", {"path": str(PROVIDERS / "builtin")})
                sig, body, _ = shipped_append()
                append = public_function(name, "append_bytes", sig, body)
                append[0]["provided_contract"] = append[1]["public_contract"] = local("append_rule")
                for change in (append[0], append[2]):
                    change.update(arch="x86_64", os="linux")
                probe = apply(client, create(client, name), "append-only", [
                    dict(op="put_import", type="native_package", library="builtin", version=builtin["version_hash"]),
                    dict(op="put_contract", id="trap_rule", rules=[]),
                    dict(op="put_interface", id="trap", name="builtin.trap", signature="() -> Never",
                         public_contract=local("trap_rule")),
                    dict(op="put_contract", id="append_rule", rules=[dict(kind="ensures", predicate=RULE)]),
                    *append,
                ])
            error = apply(client, probe, label, [
                {"op": "put_contract", "id": "plain", "rules": rules}, *operations,
            ], succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed", "UnsupportedProfile"), error
            assert error["message"] == expected, error
            assert client.call("inspect_workspace", {"workspace_id": probe["workspace_id"]})["revision"] == probe["revision"]
            print(f"{archive_pin} ({label}) refuses: {error['message']}", flush=True)
        state = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert state["revision"] == workspace["revision"], state
        workspace = apply(client, workspace, "noncopyable-control", [{
            "op": "put_structure", "id": "pair", "name": "stdlib.ConstructorMoveControl",
            "parents": [], "copy_policy": "forbidden",
            "fields": [{"name": "left", "type": "U64"}, {"name": "right", "type": "U64"}],
        }, {
            "op": "put_structure_layout", "id": "pair_layout", "structure": local("pair"),
            "target_abi_profile": {"abi": "linux-x86_64-sysv", "version": 1}, "fields": [],
        }, {"op": "put_structure_type", "id": "pair_type", "layout": local("pair_layout")}])
        pair_pin = workspace["identities"]["pair"]
        pair_type = workspace["identities"]["pair_type"]
        pair_signature = f'(a: U64, b: U64) -> {{"struct_impl_hash":"{pair_pin}"}}'
        pair_source = f"{{ let packet = Record_{pair_pin} {{ left: a, right: b }}; return packet; }}"
        pair_changes = constructor(
            pair_pin, pair_source, "move_pair", candidate=pair_signature,
            claim="record_result(left = a, right = b)", contract_id="pair_result",
        )
        repeated_owner = pair_source.replace("return packet;", "let second = packet; return packet;")
        refusal = apply(client, workspace, "reused-moved-record", constructor(
            pair_pin, repeated_owner, "move_pair", candidate=pair_signature,
            claim="record_result(left = a, right = b)", contract_id="pair_result",
        ), succeeds=False)
        assert refusal["code"] == "ValidationFailed" and refusal["message"] == "record expressions require a copyable layout", refusal
        assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == workspace["revision"]
        signature = signature.replace(declaration["structImplHash"], pin).replace("Usize", "USize")

        def operations(text, candidate=signature, claim=predicate):
            changes = public_function(name, function, candidate, text)
            for change in changes:
                if change["op"] in ("put_function", "bind"):
                    change.update(arch="x86_64", os="linux")
            return [{"op": "put_contract", "id": "plain", "rules": [
                {"kind": "ensures", "predicate": claim},
            ]}, *changes]

        for key, text, candidate, claim, diagnostic in (
            ("wrong-pin", source, signature.replace(pin, "a" * 64), predicate, "missing structure pin"),
            ("wrong-loan", source, signature.replace("&mut", "&"), predicate, "does not admit"),
            ("old-spelling", source.replace("USize", "Usize"), signature, predicate, "bounded record suffix"),
            ("unrelated-contract", source, signature, "true", "exact suffix contract"),
        ):
            error = apply(client, workspace, key, operations(text, candidate, claim), succeeds=False)
            assert diagnostic in error["message"], error
            assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == workspace["revision"]

        literal = constructor_source.replace(declaration["structImplHash"], pin)
        moved = public_function(name, "moved_first_digit",
                                f'(digits: {{"struct_impl_hash":"{pin}"}}) -> U8',
                                "{ let owned = digits; return owned.digit_19; }")
        for change in moved:
            if change["op"] in ("put_function", "bind"):
                change.update(arch="x86_64", os="linux")
            if change["op"] == "put_function":
                change["provided_contract"] = local("field_read")
            if change["op"] == "put_interface":
                change["public_contract"] = local("field_read")
        moved.insert(0, {"op": "put_contract", "id": "field_read", "rules": []})
        constructor_changes = constructor(pin, literal)
        before_field, first_field_and_tail = literal.split("digit_19 :", 1)
        _, after_field = first_field_and_tail.split(",", 1)
        invalid_literals = (
            ("wrong-record-pin", literal.replace(pin, "a" * 64), "exact result pin"),
            ("missing-field", before_field + after_field, "every declared field"),
            ("wrong-member-type", literal.replace("as U8", "as U16", 1), "type mismatch"),
        )
        for label, invalid_text, diagnostic in invalid_literals:
            error = apply(client, workspace, label, constructor(pin, invalid_text), succeeds=False)
            assert diagnostic in error["message"], error
            assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == workspace["revision"]

        staged = apply(client, workspace, "shipped-decimal-functions",
                       [*operations(source), *constructor_changes, *moved, *pair_changes])
        implementations = staged["identities"]
        implementation = implementations[function]
        for label, text in (
            ("wrong-callee", wrapper_source.replace("stdlib::decimal_digits", "stdlib::write_decimal_digits")),
            ("changed-value", wrapper_source.replace("decimal_digits(value)", "decimal_digits(0u64)")),
        ):
            assert text != wrapper_source
            rejected = apply(client, staged, label, wrapper(text), succeeds=False)
            assert rejected["code"] in ("InvalidArguments", "ValidationFailed"), rejected
        staged = apply(client, staged, "shipped-decimal-composition", wrapper(wrapper_source))
        wrapper_pin = staged["identities"]["write_decimal"]
        verification = verify(client, staged)["report"]["report"]
        proofs = verification["sequence_checks"]
        assert {(row["kind"], row["status"]) for row in proofs} == {
            ("body_conformance", "VERIFIED"), ("public_refinement", "VERIFIED"),
            ("call_refinement", "VERIFIED"),
        }, [(row["kind"], row["status"]) for row in proofs]
        assert all(row["implementation_hash"] == implementation for row in proofs)
        assert [row["caller_impl_hash"] for row in proofs if row["kind"] == "call_refinement"] == [wrapper_pin]
        constructor_impl = implementations["decimal_digits"]
        pair_impl = implementations["move_pair"]
        record_proofs = verification["record_result_checks"]
        assert {check["implementation_hash"] for check in record_proofs} == {
            constructor_impl, pair_impl,
        }, record_proofs
        assert len(record_proofs) == 5, [(check["kind"], check["status"]) for check in record_proofs]
        assert {(check["kind"], check["status"]) for check in record_proofs} == {
            ("body_conformance", "VERIFIED"), ("public_refinement", "VERIFIED"),
            ("call_refinement", "VERIFIED"),
        }
        assert [(check["caller_impl_hash"], check["implementation_hash"])
                for check in record_proofs if check["kind"] == "call_refinement"] == [
                    (wrapper_pin, constructor_impl),
                ]
        package = publish(client, staged)
        tables = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]
        row = tables["functions"][implementation]
        wrapper_row = tables["functions"][wrapper_pin]
        assert wrapper_row["providedContractHash"] == wrapper_contract and wrapper_row["canonicalTextVersion"] == 1
        assert wrapper_row["canonicalBody"] == "{\n    stdlib::write_decimal_digits(dst, stdlib::decimal_digits(value))\n}", wrapper_row
        record_ty = f"Record_{type_hash}"
        def call(pin, contract, params, result, args):
            return {"kind": "interface_call", "reference": {"impl_hash": pin, "required_contract_hash": contract},
                    "signature": {"parameters": params, "result": result}, "arguments": args}
        record = call(constructor_impl, constructor_contract, ["u64"], record_ty, [binding(1)])
        tail = call(implementation, contract, ["MutSequence<U8>", record_ty], "usize", [binding(0), record])
        tail["argument_roles"] = ["exclusive", "value"]
        expected_wrapper = {"encoding_version": 1, "body": {
            "parameters": ["MutSequence<U8>", "u64"], "result": "usize", "statements": [return_value(tail)],
        }}
        assert wrapper_row["semanticBody"] == expected_wrapper, wrapper_row
        assert wrapper_row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected_wrapper)
        assert row["providedContractHash"] == contract
        assert row["canonicalTextVersion"] == 1
        assert "let mut first: USize = 0;" in row["canonicalBody"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert row["bodyHash"] == "f12cd3c7eece096593aa7419dbf73d7b914622d65cf1559284cf62f3fac26bf6"
        body = row["semanticBody"]["body"]
        assert body["parameters"] == ["MutSequence<U8>", f"Record_{type_hash}"]
        assert body["result"] == "usize"
        stored_fields = body["statements"][2]["initializer"]["elements"]
        assert [field["field"] for field in stored_fields] == fields
        layout = tables["structure_layouts"][layout_hash]["layoutDescriptor"]
        assert [int(offset) for offset in layout["fieldOffsets"]] == list(range(20))
        assert (int(layout["size"]), int(layout["alignment"])) == (20, 1)
        digits_row = tables["functions"][constructor_impl]
        assert digits_row["providedContractHash"] == constructor_contract
        assert digits_row["canonicalTextVersion"] == 1 and f"Record_{pin}" in digits_row["canonicalBody"]
        record_type = f"Record_{type_hash}"

        def quotient(power):
            return arithmetic("divide", binding(0), integer(10**power, "u64")) if power else binding(0)

        expected_fields = []
        for power in reversed(range(20)):
            digit = quotient(power)
            if power < 19:
                digit = arithmetic("subtract", digit,
                                   arithmetic("multiply", quotient(power + 1), integer(10, "u64")))
            expected_fields.append({
                "name": f"digit_{power:02}", "ty": "u8",
                "value": {"kind": "integer_conversion", "source": "u64", "target": "u8",
                          "mode": "proof", "operand": arithmetic("add", digit, integer(48, "u64"))},
            })
        expected_ast = {"encoding_version": 1, "body": {
            "parameters": ["u64"], "result": record_type, "statements": [
                return_value({"kind": "record_literal", "type_hash": type_hash, "fields": expected_fields}),
            ],
        }}
        assert digits_row["semanticBody"] == expected_ast, digits_row["semanticBody"]
        assert digits_row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected_ast)
        assert constructor_impl == digest("llmlang-implementation/v2", {
            "function_signature_hash": digits_row["functionSignatureHash"],
            "body_hash": digits_row["bodyHash"], "provided_contract_hash": constructor_contract,
            "arch": "x86_64", "os": "linux",
        })
        pair_row = tables["functions"][pair_impl]
        assert pair_row["canonicalTextVersion"] == 1 and "let packet =" in pair_row["canonicalBody"]
        assert pair_row["semanticBody"]["body"]["statements"] == [
            {"kind": "let", "id": 2, "ty": f"Record_{pair_type}", "initializer": {
                "kind": "record_literal", "type_hash": pair_type, "fields": [
                    {"name": "left", "ty": "u64", "value": binding(0)},
                    {"name": "right", "ty": "u64", "value": binding(1)},
                ],
            }},
            return_value(binding(2)),
        ]

        head, initializers = literal.split("{", 2)[1:]
        initializers = initializers.split("}", 1)[0].split(",")
        initializers[0], initializers[1] = initializers[1], initializers[0]
        reversed_fields = "{" + head + "{" + ",".join(initializers) + "} }"
        reordered = apply(client, client.call("open_workspace", {"package_name": name}), "reordered-fields",
                          constructor(pin, reversed_fields, "reordered"))
        reordered_pin = reordered["identities"]["reordered"]
        order_row = client.call("inspect_spg", {"workspace_id": reordered["workspace_id"], "mode": "raw"})[
            "tables"]["functions"][reordered_pin]
        expected_ast["body"]["statements"][0]["value"]["fields"] = [
            expected_fields[1], expected_fields[0], *expected_fields[2:],
        ]
        assert order_row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected_ast)
        assert order_row["bodyHash"] != digits_row["bodyHash"]
        verify(client, reordered)

        dump = Path(package["package_path"]) / "functions.dump"
        original = dump.read_bytes()
        reopened = client.call("open_workspace", {"package_name": name})
        rewritten = source.replace("let capacity", "let /* trivia */ capacity")
        spaced = apply(client, reopened, "trivia", [
            *operations(rewritten)[:2], *constructor(pin, literal.replace("digit_19 :", "digit_19 /* trivia */ :"))[:2],
        ])
        assert spaced["identities"][function] == implementation
        assert spaced["identities"]["decimal_digits"] == constructor_impl
        assert publish(client, spaced)["version_hash"] == package["version_hash"]
        assert dump.read_bytes() == original
        arguments = {"target": TARGET, "package_name": name}
        receipts = {level: client.call("build_package", {**arguments, "optimize": bool(level)})["build_inputs"]
                    for level in (0, 3)}

    off_by_one = source.replace("capacity < 20", "capacity < 19")
    reordered = source.replace("digits.digit_19, digits.digit_18", "digits.digit_18, digits.digit_19")
    for key, rejected in (("short-guard", off_by_one), ("field-order", reordered), ("wrong-padding", source)):
        with session(server, work / key) as client:
            workspace, _, _, _ = author_layout(client)
            claim = predicate if key != "wrong-padding" else predicate.replace("48", "49")
            staged = apply(client, workspace, key, operations(rejected, claim=claim))
            report = client.call("verify_workspace", scope(staged))["report"]
            assert not report["ok"], report
            assert any(check["kind"] == "body_conformance"
                       and check.get("reason") == "a verification condition has a countermodel"
                       for check in report["report"]["sequence_checks"]), report
            result = client.call("commit_workspace", scope(staged), succeeds=False)
            assert result["code"] == "VerificationFailed", result
            assert not client.call("inspect_spg", {})["packages"]
            print(f"{key}: publication refused with {result['code']}", flush=True)

    with session(server, work / "swapped-field-values") as client:
        workspace, found, _, _ = author_layout(client)
        assert found == pin
        swapped = literal.replace("digit_19", "digit_swap").replace("digit_18", "digit_19").replace("digit_swap", "digit_18")
        staged = apply(client, workspace, "swapped-field-values", constructor(pin, swapped))
        report = client.call("verify_workspace", scope(staged))["report"]
        assert not report["ok"] and any(check["status"] == "REJECTED"
                                       for check in report["report"]["record_result_checks"]), report
        assert client.call("commit_workspace", scope(staged), succeeds=False)["code"] == "VerificationFailed"
        assert client.call("inspect_spg", {})["packages"] == []

    for backend in ("file", "sqlite"):
        restored = clean_git_package(work / backend, package)
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(restored)})["version_hash"] == package["version_hash"]
            loaded = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]
            assert loaded["functions"][implementation] == row
            assert loaded["functions"][constructor_impl] == digits_row
            assert loaded["functions"][pair_impl] == pair_row
            assert loaded["functions"][wrapper_pin] == wrapper_row
            assert loaded["structure_types"][type_hash] == tables["structure_types"][type_hash]
            for level, receipt in receipts.items():
                artifact = client.call("build_package", {**arguments, "optimize": bool(level),
                                       "expected_build_inputs": receipt})
                assert artifact["build_inputs"] == receipt
                symbol = artifact["exports"][f"{name}.{function}"]
                construct = artifact["exports"][f"{name}.decimal_digits"]
                consume = artifact["exports"][f"{name}.moved_first_digit"]
                move_pair = artifact["exports"][f"{name}.move_pair"]
                combined = artifact["exports"][f"{name}.write_decimal"]
                checks = "\n        ".join(
                    f"assert_eq!(digits.{field}, padded[{i}]);" for i, field in enumerate(fields)
                )
                run_native_witness(work, artifact, level, backend, f"""
use llmlang_native::Record_{pin} as Digits;
fn main() {{
    assert_eq!(std::mem::size_of::<Digits>(), 20);
    assert_eq!(std::mem::align_of::<Digits>(), 1);
    let packet = llmlang_native::{move_pair}(u64::MAX, 7);
    assert_eq!((packet.left, packet.right), (u64::MAX, 7));
    for number in [0, 1, 9, 10, 42_987, i64::MAX as u64, (i64::MAX as u64) + 1, u64::MAX] {{
        let padded = format!("{{number:020}}").into_bytes();
        let digits = llmlang_native::{construct}(number);
        {checks}
        // Consume the original result through the named local move.
        assert_eq!(llmlang_native::{consume}(digits), padded[0]);
        let expected = number.to_string().into_bytes();
        for length in [0, 1, 18, 19, 20, 21, 39, 64] {{
            let mut destination: Vec<u8> = (0..length).map(|i| 127 + i as u8).collect();
            let mut reference = destination.clone();
            let mut combined = destination.clone();
            let output = llmlang_native::{symbol}(&mut destination, llmlang_native::{construct}(number));
            let offset = if length < 20 {{ length }} else {{ length - expected.len() }};
            if length >= 20 {{ reference[offset..].copy_from_slice(&expected); }}
            assert_eq!((output, &destination), (offset as u64, &reference));
            let wrapped = llmlang_native::{combined}(&mut combined, number).unwrap();
            assert_eq!((wrapped, &combined), (offset as u64, &reference));
            // Mutate after the call to observe that the exclusive loan ended.
            if let Some(first) = destination.first_mut() {{ *first = 0; }}
        }}
    }}
}}
""")
    print(f"Shipped {function}: {implementation}, BodyHash {row['bodyHash']}, VersionHash {package['version_hash']}")
    print(f"Shipped decimal_digits: {constructor_impl}, BodyHash {digits_row['bodyHash']}, TypeHash {type_hash}, LayoutHash {layout_hash}")
    print(f"Shipped write_decimal: {wrapper_pin}, BodyHash {wrapper_row['bodyHash']}")
    print("File and SQLite O0/O3 verified 64 independent inputs per build, including full prefix comparison.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-decimal-suffix-") as work:
        exercise(args.server.resolve(strict=True), Path(work))
