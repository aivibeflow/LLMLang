"""Publish, prove and cold-build the shipped generic vector providers."""

import argparse
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_offset_reference import offset_hash
from unified_bootstrap_token_e2e import DECIMAL, DECIMAL_SIGNATURE, ORIGINAL as SCANNER, SIGNATURE as SCANNER_SIGNATURE, historical_row
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from mcp_e2e import DRAFT, local, scope
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import BUILD, STDLIB_0942, clean_git_package, fixture, operations


ORIGINAL = "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1"
CLONE = "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832"
CONTRACT = "appends_clones_in_order(output, source)"
CLONE_RULE = "clones_sequence(value)"
TRAP_SIGNATURE = "() -> Never"
EXPECTED_AST = {
    "encoding_version": 1,
    "body": {"kind": "generic_vector_extend",
             "type_parameter": 0, "exclusive_vector": 0, "shared_clone_sequence": 1},
}


def clone_operations(signature, body):
    changes = operations("to_vec", signature, body, CLONE_RULE)
    for operation in changes:
        if operation["op"] in ("put_function", "bind"):
            operation.update(arch="x86_64", os="linux")
    return changes


COMPILER = "bootstrap_rust_compiller"
PREFIX = "747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868"
PREFIX_BODY_HASH = "874765e44454c4511e4cc4dfcc4caf51add974e4ff66a35830c25eec2bfa7f34"
BUILD_PREFIX = {**BUILD, "package_name": COMPILER}


def author_prefix(client, provider, vector_signatures):
    package = DRAFT / "packages" / COMPILER
    row, = (row for row in json.loads((package / "functions.json").read_bytes()) if row["implHash"] == PREFIX)
    signature, = (prototype["functionSignatureContent"]
                  for prototype in json.loads((package / "function_signatures.json").read_bytes())
                  if prototype["functionSignatureHash"] == row["functionSignatureHash"])
    workspace = create(client, COMPILER)
    slot = {"op": "put_import", "library": "stdlib", "type": "native_package", "version": provider["version_hash"]}
    contracts = []
    for name, prototype, predicate in vector_signatures:
        contracts.extend([
            {"op": "put_contract", "id": name, "rules": [{"kind": "ensures", "predicate": predicate}]},
            {"op": "put_interface", "id": name + "_required", "name": f"stdlib.{name}",
             "signature": prototype, "public_contract": local(name)},
        ])
    missing = apply(client, workspace, "wrong-stdlib-version", [{**slot, "version": "f" * 64}], succeeds=False)
    assert missing["code"] == "MissingDependency", missing
    workspace = apply(client, workspace, "exact-vector-requirements", [slot, *contracts])
    def functions(body):
        ops = public_function(COMPILER, "rewrite_prefix", signature, body)
        for op in (ops[0], ops[2]):
            op.update(arch="x86_64", os="linux")
        return [{"op": "put_contract", "id": "plain", "rules": []}, *ops]

    source = row["canonicalBody"]
    for key, changed in (
        ("wrong-source", source.replace("output, implementation", "output, contract")),
        ("wrong-bound", source.replace("slice::len(source) <= width", "slice::len(source) < width")),
        ("wrong-suffix", source.replace("&source[width..]", "&source[0..]")),
    ):
        error = apply(client, workspace, key, functions(changed), succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    staged = apply(client, workspace, "original-prefix-body", functions(source))
    verified = verify(client, staged)
    checks = verified["dependency_upgrade"]["checks"]
    assert {check["qualified_interface"] for check in checks} >= {"stdlib.to_vec", "stdlib.extend_from_slice"}, checks
    published = publish(client, staged)
    pin = staged["identities"]["rewrite_prefix"]
    stored = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"][pin]
    assert stored["bodyHash"] == PREFIX_BODY_HASH, stored
    assert stored["canonicalTextVersion"] == 1 and "let mut output" in stored["canonicalBody"], stored
    assert [ref["qualified_interface"] for ref in stored["packageReferences"]] == [
        "stdlib.to_vec", "stdlib.extend_from_slice",
    ], stored
    return published, pin



def author_offset_emitter(client, prefix_pin):
    emitter, = (row for row in json.loads(
        (DRAFT / "packages" / COMPILER / "functions.json").read_bytes())
        if row["implHash"].startswith("e9b8e772"))
    def operations(name, signature, body):
        function = public_function(COMPILER, name, signature, body)
        if name == "emit_offset":
            for operation in (function[0], function[2]):
                operation.update(arch="x86_64", os="linux")
        return [{"op": "put_contract", "id": "plain", "rules": []}, *function]

    opened = client.call("open_workspace", {"package_name": COMPILER})
    scanner = apply(client, opened, "projector-scanner",
                    operations("scan", SCANNER_SIGNATURE, historical_row(SCANNER)["canonicalBody"]))
    scanner_pin = scanner["identities"]["scan"]
    decimal = apply(client, scanner, "projector-decimal", operations(
        "read_decimal", DECIMAL_SIGNATURE, historical_row(DECIMAL)["canonicalBody"].replace(SCANNER, scanner_pin)))
    decimal_pin = decimal["identities"]["read_decimal"]
    source = emitter["canonicalBody"].replace(SCANNER, scanner_pin).replace(DECIMAL, decimal_pin)
    signature = "(input: ByteSlice) -> ByteVec"
    for label, mutated in (
        ("wrong-offset-decimal", source.replace(decimal_pin, "f" * 64)),
        ("short-offset-array", source.replace("&mut limit[..]", "&mut limit[..3]")),
        ("wrong-offset-output", source.replace("limit[0]", "limit[1]")),
    ):
        assert mutated != source, label
        refused = apply(client, decimal, label, operations("emit_offset", signature, mutated), succeeds=False)
        assert refused["code"] in ("DependencyMismatch", "InvalidArguments", "MissingDependency", "ValidationFailed"), refused
    invalid_claim = operations("emit_offset", signature, source)
    invalid_claim[0]["rules"] = [{"kind": "ensures", "predicate": False}]
    error = apply(client, decimal, "false-offset-contract", invalid_claim, succeeds=False)
    assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    staged = apply(client, decimal, "projector-offset", operations("emit_offset", signature, source))
    report = client.call("verify_workspace", scope(staged))
    assert report["report"]["ok"], report["report"]
    checks = [check for check in report["dependency_upgrade"]["checks"]
              if check["caller_impl_hash"] == staged["identities"]["emit_offset"]]
    assert len(checks) == 10 and all(check["status"] == "VERIFIED" for check in checks), checks
    published = publish(client, staged)
    pin = staged["identities"]["emit_offset"]
    raw = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"]
    row = raw[pin]
    assert row["canonicalTextVersion"] == 1 and row["canonicalBody"].count(decimal_pin) == 3
    assert row["bodyHash"] == offset_hash(scanner_pin, decimal_pin, row["providedContractHash"],
                                         row["packageReferences"]), row["bodyHash"]
    assert set(raw) == {pin, scanner_pin, decimal_pin, prefix_pin}
    assert all(item.get("canonicalTextVersion") == 1 for item in raw.values())
    print(f"Offset emitter {pin} with BodyHash {row['bodyHash']} as {published['version_hash']}", flush=True)
    return published, pin, row


def exercise(server, work):
    original, signature, body = fixture("extend_from_slice", ORIGINAL)
    assert signature == "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit"
    clone_original, clone_signature, clone_body = fixture("to_vec", CLONE)
    assert clone_signature == "<T>(value: CloneSequence<T>) -> Vector<T>"
    with session(server, work / "author", "file") as client:
        builtin = create(client, "builtin")
        provider = publish(client, apply(client, builtin, "abort-provider", [
            {"op": "put_contract", "id": "plain", "rules": []},
            *public_function("builtin", "trap", TRAP_SIGNATURE, "{ builtin__trap() }"),
        ]))
        workspace = create(client, "stdlib")
        for label, candidate, text, rule in (
            ("shared-output", signature.replace("MutVector", "CloneSequence"), body, CONTRACT),
            ("wrong-reservation", signature, body.replace("slice::len(source)", "0"), CONTRACT),
            ("repeated-first", signature, body.replace("value::clone(element)", "value::clone(&source[0])"), CONTRACT),
            ("wrong-contract", signature, body, "false"),
        ):
            error = apply(client, workspace, label, operations("extend_from_slice", candidate, text, rule), succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error

        requirements = [
            {"op": "put_import", "library": "builtin", "type": "native_package", "version": provider["version_hash"]},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_interface", "id": "trap", "name": "builtin.trap", "signature": TRAP_SIGNATURE,
             "public_contract": local("plain")},
        ]
        workspace = apply(client, workspace, "exact-trap-requirement", requirements)
        for label, source, pin in (
            ("stale-trap", clone_body, "f" * 64),
            ("wrong-clone", clone_body.replace("value::clone(element)", "value::clone(&value[0])"), provider["version_hash"]),
            ("missing-trap", clone_body.replace("builtin::trap();", ""), provider["version_hash"]),
        ):
            error = apply(client, workspace, label, [
                {**requirements[0], "version": pin},
                *clone_operations(clone_signature, source),
            ], succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed", "MissingDependency"), error

        staged = apply(client, workspace, "exact", [
            *operations("extend_from_slice", signature, body, CONTRACT),
            *clone_operations(clone_signature, clone_body),
        ])
        proof = verify(client, staged)["report"]["report"]["sequence_checks"]
        assert len(proof) == 4, proof
        assert {entry["kind"] for entry in proof} == {"body_conformance", "public_refinement"}, proof
        package = publish(client, staged)
        pin = staged["identities"]["extend_from_slice"]
        clone_pin = staged["identities"]["to_vec"]
        data = client.call("inspect_spg", {"package_name": "stdlib", "mode": "raw"})["tables"]["functions"]
        record, clone_record = data[pin], data[clone_pin]
        trap = clone_record["vectorCloneTrap"]
        expected_clone = {
            "encoding_version": 1,
            "body": {"kind": "generic_vector_clone", "type_parameter": 0, "shared_clone_sequence": 0,
                     "on_push_failure": {"kind": "package_call", "reference": trap}},
        }
        assert trap["qualified_interface"] == "builtin.trap"
        assert clone_record["canonicalBody"] == clone_body and clone_record["canonicalTextVersion"] == 1
        assert clone_record["functionSignatureHash"] == clone_original["functionSignatureHash"]
        assert clone_record["providedContractHash"] == clone_original["providedContractHash"]
        assert clone_record["semanticBody"] == expected_clone
        assert clone_record["bodyHash"] == digest("llmlang-semantic-ast/v1", expected_clone)
        assert record["canonicalBody"] == body and record["canonicalTextVersion"] == 1, record
        assert record["functionSignatureHash"] == original["functionSignatureHash"], record
        assert record["providedContractHash"] == original["providedContractHash"], record
        assert record["semanticBody"] == EXPECTED_AST, record
        assert record["bodyHash"] == digest("llmlang-semantic-ast/v1", EXPECTED_AST), record
        receipts = {
            level: client.call("build_package", {**BUILD, "optimize": bool(level),
                "expected_version_hash": package["version_hash"]})["build_inputs"]
            for level in (0, 3)
        }
        compiler, prefix_pin = author_prefix(client, package, [
            ("extend_from_slice", signature, CONTRACT), ("to_vec", clone_signature, CLONE_RULE),
        ])
        compiler, offset_pin, offset_record = author_offset_emitter(client, prefix_pin)
        prefix_receipts = {
            level: client.call("build_package", {**BUILD_PREFIX, "optimize": bool(level),
                "expected_version_hash": compiler["version_hash"]})["build_inputs"]
            for level in (0, 3)
        }

    provider_path = clean_git_package(work / "builtin_git", provider)
    path = clean_git_package(work, package)
    compiler_path = clean_git_package(work / "compiler_git", compiler)
    for backend in ("file", "sqlite"):
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            absent = client.call("import_package", {"path": str(path)}, succeeds=False)
            assert absent["code"] == "MissingDependency", absent
            client.call("import_package", {"path": str(provider_path)})
            restored = client.call("import_package", {"path": str(path)})
            assert restored["version_hash"] == package["version_hash"]
            cold = client.call("inspect_spg", {"package_name": "stdlib", "mode": "raw"})["tables"]["functions"]
            assert cold[pin] == record and cold[clone_pin] == clone_record
            restored_compiler = client.call("import_package", {"path": str(compiler_path)})
            assert restored_compiler["version_hash"] == compiler["version_hash"]
            prefix_record = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"][prefix_pin]
            assert prefix_record["bodyHash"] == PREFIX_BODY_HASH
            offset_cold = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"][offset_pin]
            assert offset_cold == offset_record
            old = client.call("build_package", {**BUILD, "expected_version_hash": STDLIB_0942}, succeeds=False)
            assert old["code"] == "MissingDependency", old
            for level, receipt in receipts.items():
                built = client.call("build_package", {**BUILD, "optimize": bool(level), "expected_build_inputs": receipt})
                assert built["build_inputs"] == receipt
                execute(work, built, level)
                prefix_built = client.call("build_package", {
                    **BUILD_PREFIX, "optimize": bool(level), "expected_build_inputs": prefix_receipts[level],
                })
                assert prefix_built["build_inputs"] == prefix_receipts[level]
                execute_prefix(work, prefix_built, level)
                execute_offset_emitter(work, prefix_built, level)
    print(f"Restored {pin} and {clone_pin} as {package['version_hash']}")
    print(f"Restored {prefix_pin} as {compiler['version_hash']} and executed the original prefix rewrite at O0/O3")


def execute(work, artifact, level):
    symbol = artifact["exports"]["stdlib.extend_from_slice"]
    clone = artifact["exports"]["stdlib.to_vec"]
    source = work / f"append_{level}.rs"
    source.write_text(f"""
use std::cell::RefCell;
use std::rc::Rc;

struct Observed(u8, Rc<RefCell<Vec<u8>>>);
impl Clone for Observed {{
    fn clone(&self) -> Self {{
        self.1.borrow_mut().push(self.0);
        Self(self.0, Rc::clone(&self.1))
    }}
}}

fn main() {{
    let all: Vec<_> = (0..=255).rev().collect::<Vec<u8>>();
    for length in [0, 1, 7, 8, 63, 64, 255, 256] {{
        let input = &all[..length];
        let copied = llmlang_native::{clone}::<u8>(input);
        assert_eq!(copied, input);
        if !input.is_empty() {{ assert_ne!(copied.as_ptr(), input.as_ptr()); }}
        let mut output = vec![17, 0, 255];
        llmlang_native::{symbol}::<u8>(&mut output, input);
        assert_eq!(&output[..3], &[17, 0, 255]);
        assert_eq!(&output[3..], input);
    }}
    let trace = Rc::new(RefCell::new(Vec::new()));
    let mut output = vec![Observed(17, Rc::clone(&trace))];
    let input = [255, 0, 19].map(|b| Observed(b, Rc::clone(&trace)));
    let cloned = llmlang_native::{clone}(&input);
    assert_eq!(cloned.iter().map(|x| x.0).collect::<Vec<_>>(), &[255, 0, 19]);
    assert_eq!(&*trace.borrow(), &[255, 0, 19]);
    trace.borrow_mut().clear();
    llmlang_native::{symbol}(&mut output, &input);
    assert_eq!(&*trace.borrow(), &[255, 0, 19]);
    assert_eq!(output.iter().map(|x| x.0).collect::<Vec<_>>(), &[17, 255, 0, 19]);
}}
""", encoding="utf-8")
    executable = source.with_suffix("")
    compilation = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
        str(source), "--extern", f"llmlang_native={artifact['artifact']}", "-o", str(executable),
    ], capture_output=True, timeout=60)
    assert compilation.returncode == 0, compilation.stderr.decode()
    subprocess.run([executable], check=True, timeout=10)


def execute_prefix(work, artifact, level):
    symbol = artifact["exports"][f"{COMPILER}.rewrite_prefix"]
    source = work / f"prefix_{level}.rs"
    source.write_text(fr"""
fn main() {{
    let empty: &[u8] = b"";
    for input in [empty, b"pub fn scala", b"pub fn scalar", b"pub fn Scalar tail"] {{
        assert_eq!(llmlang_native::{symbol}(input, b"I", b"C"), b"");
    }}
    let source_prefix = b"pub fn scalar";
    for byte in 0..=255u8 {{
        let input = [source_prefix.as_slice(), &[byte, 0xff]].concat();
        for (implementation, contract) in [(empty, empty), (b"I".as_slice(), b"C".as_slice())] {{
            let expected = [b"fn pinned_".as_slice(), implementation, b"_", contract, &[byte, 0xff]].concat();
            assert_eq!(llmlang_native::{symbol}(&input, implementation, contract), expected);
        }}
    }}
}}
""", encoding="utf-8")
    executable = source.with_suffix("")
    compilation = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
        str(source), "--extern", f"llmlang_native={artifact['artifact']}", "-o", str(executable),
    ], capture_output=True, timeout=60)
    assert compilation.returncode == 0, compilation.stderr.decode()
    subprocess.run([executable], check=True, timeout=10)


def execute_offset_emitter(work, artifact, level):
    symbol = artifact["exports"][f"{COMPILER}.emit_offset"]
    source = work / f"offset_{level}.rs"
    source.write_text(r"""
fn source(limit: i32, base: i32, stride: i32) -> String {
    format!("{{ if index < 0_i32 {{ return - 1_i32; }}
       if {limit}_i32 < index {{ return - 1_i32; }}
       return {base}_i32 + index * {stride}_i32; }}")
}

fn expected(limit: i32, base: i32, stride: i32) -> Vec<u8> {
    let mut output = b"LSX\x01".to_vec();
    let ops = [
        (b'p', 0, 0), (b'c', 0, 0), (b'<', 0x0100, 0), (b'b', 0x0602, 0),
        (b'c', 65535, 65535), (b'r', 4, 0), (b'c', 0, 0), (b'<', 6, 0),
        (b'b', 0x0B07, 0), (b'c', 65535, 65535), (b'r', 9, 0), (b'c', 0, 0),
        (b'c', 0, 0), (b'*', 0x0C00, 0), (b'+', 0x0D0B, 0),
    ];
    for (slot, &(op, a, b)) in ops.iter().enumerate() {
        output.push(op);
        match slot {
            6 => output.extend_from_slice(&limit.to_be_bytes()),
            11 => output.extend_from_slice(&base.to_be_bytes()),
            12 => output.extend_from_slice(&stride.to_be_bytes()),
            _ => {
                output.extend_from_slice(&(a as u16).to_le_bytes());
                output.extend_from_slice(&(b as u16).to_le_bytes());
            }
        }
    }
    output
}

fn main() {
    for limit in [0, 7, i32::MAX] {
        for base in [0, 24, 305419896] {
            for stride in [0, 36, i32::MAX] {
                let source = source(limit, base, stride);
                let mut result = llmlang_native::EMIT(source.as_bytes()).unwrap();
                assert_eq!(result.len(), 79);
                assert_eq!(result, expected(limit, base, stride));
                result[0] ^= 255;
                assert_eq!(llmlang_native::EMIT(source.as_bytes()).unwrap(), expected(limit, base, stride));
            }
        }
    }
    let valid = source(12, 24, 36);
    for bad in [
        String::new(), valid[..valid.len() - 1].to_owned(), format!("{valid} !"),
        valid.replace("24_i32", "2147483648_i32"), valid.replace("12_i32", "012_i32"),
        valid.replace("36_i32", "36_i32x"), valid.replace("< index", "> index"),
        valid.replace("index *", "index +"),
    ] {
        assert!(llmlang_native::EMIT(bad.as_bytes()).unwrap().is_empty(), "{bad}");
    }
}
""".replace("EMIT", symbol), encoding="utf-8")
    executable = source.with_suffix("")
    compilation = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
        str(source), "--extern", f"llmlang_native={artifact['artifact']}", "-o", str(executable),
    ], capture_output=True, timeout=60)
    assert compilation.returncode == 0, compilation.stderr.decode()
    subprocess.run([executable], check=True, timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-generic-vector-append-") as directory:
        exercise(args.server.resolve(strict=True), Path(directory))
