"""Publish the shipped decimal writer and replay its proof and native output."""

import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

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
    source = source.replace("Usize", "USize")
    predicate = "writes_trimmed_record_suffix(dst, digits, 48)"
    name = "stdlib"
    function = "write_decimal_digits"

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

    with session(server, work / "author") as client:
        workspace, pin, type_hash, layout_hash = author_layout(client)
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

        staged = apply(client, workspace, "shipped-writer", operations(source))
        implementation = staged["identities"][function]
        proofs = verify(client, staged)["report"]["report"]["sequence_checks"]
        assert {(row["kind"], row["status"]) for row in proofs} == {
            ("body_conformance", "VERIFIED"), ("public_refinement", "VERIFIED"),
        }, proofs
        assert all(row["implementation_hash"] == implementation for row in proofs), proofs
        package = publish(client, staged)
        tables = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]
        row = tables["functions"][implementation]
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

        dump = Path(package["package_path"]) / "functions.dump"
        original = dump.read_bytes()
        reopened = client.call("open_workspace", {"package_name": name})
        rewritten = source.replace("let capacity", "let /* trivia */ capacity")
        spaced = apply(client, reopened, "trivia", operations(rewritten)[:2])
        assert spaced["identities"][function] == implementation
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

    for backend in ("file", "sqlite"):
        restored = clean_git_package(work / backend, package)
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            assert client.call("import_package", {"path": str(restored)})["version_hash"] == package["version_hash"]
            loaded = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]
            assert loaded["functions"][implementation] == row
            assert loaded["structure_types"][type_hash] == tables["structure_types"][type_hash]
            for level, receipt in receipts.items():
                artifact = client.call("build_package", {**arguments, "optimize": bool(level),
                                       "expected_build_inputs": receipt})
                assert artifact["build_inputs"] == receipt
                symbol = artifact["exports"][f"{name}.{function}"]
                fields_init = ", ".join(f"{field}: padded[{i}]" for i, field in enumerate(fields))
                run_native_witness(work, artifact, level, backend, f"""
use llmlang_native::Record_{pin} as Digits;
fn main() {{
    assert_eq!(std::mem::size_of::<Digits>(), 20);
    assert_eq!(std::mem::align_of::<Digits>(), 1);
    for number in [0, 1, 9, 10, 42_987, i64::MAX as u64, (i64::MAX as u64) + 1, u64::MAX] {{
        let padded = format!("{{number:020}}").into_bytes();
        let expected = number.to_string().into_bytes();
        for length in [0, 1, 18, 19, 20, 21, 39, 64] {{
            let mut destination: Vec<u8> = (0..length).map(|i| 127 + i as u8).collect();
            let mut reference = destination.clone();
            let output = llmlang_native::{symbol}(&mut destination, Digits {{ {fields_init} }});
            let offset = if length < 20 {{ length }} else {{ length - expected.len() }};
            if length >= 20 {{ reference[offset..].copy_from_slice(&expected); }}
            assert_eq!((output, &destination), (offset as u64, &reference));
            // Mutate after the call to observe that the exclusive loan ended.
            if let Some(first) = destination.first_mut() {{ *first = 0; }}
        }}
    }}
}}
""")
    print(f"Shipped {function}: {implementation}, BodyHash {row['bodyHash']}, VersionHash {package['version_hash']}")
    print("File and SQLite O0/O3 verified 64 independent inputs per build, including full prefix comparison.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-decimal-suffix-") as work:
        exercise(args.server.resolve(strict=True), Path(work))
