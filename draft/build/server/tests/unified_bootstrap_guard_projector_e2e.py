"""Publish the shipped guarded rewrite and its mode-three row consumer."""

import argparse
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_project_subcommands_e2e import emit_compiler
from bootstrap_spg_framing_e2e import field_bytes
from mcp_e2e import local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_framing_vector_e2e import PLAIN, author_providers, source
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import BUILD, clean_git_package
from unified_stdlib_vector_e2e import BYTE_LITERAL, FIELD, PROJECTOR, rust_byte_literal, run_native_witness

COMPILER = "bootstrap_rust_compiller"
REWRITE = "b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af"
DISPATCH = "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0"
TARGET = {**BUILD, "package_name": COMPILER}


def selected_links(builtin, stdlib):
    """Read the exact builtin and stdlib identities for the native guard."""
    assert (builtin["package_name"], stdlib["package_name"]) == ("builtin", "stdlib")
    versions = (builtin["version_hash"], stdlib["version_hash"])
    assert all(re.fullmatch(r"[0-9a-f]{64}", version) for version in versions)
    return "".join(versions).encode()


def regenerate_link_guard(source, links):
    """Regenerate the outer dependency guard and preserve embedded source literals."""
    recorded = re.search(r"(?m)^[ \t]*if (?:!supported \|\| )?links != (" + BYTE_LITERAL + r")", source)[1]
    assert len(rust_byte_literal(recorded)) == len(links) == 128
    assert source.count(recorded) == 1
    return source.replace(recorded, 'b"' + links.decode() + '"', 1)


def current_spelling(text):
    tokens = BYTE_LITERAL + r"""|b?'(?:\\.|[^'\\])*'|"(?:\\[\s\S]|[^"\\])*"|//[^\n]*|\bUsize\b"""
    return re.sub(tokens, lambda match: "USize" if match[0] == "Usize" else match[0], text)


def function(name, signature, body, scoped=True):
    ops = public_function(COMPILER, name, signature, body)
    if scoped:
        for operation in ops:
            if operation["op"] in ("put_function", "bind"):
                operation.update(arch="x86_64", os="linux")
    return ops


def tables(client):
    return client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]


def author(client):
    trap, stdlib, specs, _ = author_providers(client)
    imports = [{"op": "put_import", "library": "stdlib", "type": "native_package", "version": stdlib["version_hash"]}]
    for name, _, sig, _, rule in specs:
        imports.extend([
            {"op": "put_contract", "id": name, "rules": [{"kind": "ensures", "predicate": rule}]},
            {"op": "put_interface", "id": name + "_required", "name": f"stdlib.{name}", "signature": sig, "public_contract": local(name)},
        ])
    workspace = apply(client, create(client, COMPILER), "guard-projector-requirements", [PLAIN, *imports])
    _, field_signature, field_source = source(COMPILER, FIELD)
    field = apply(client, workspace, "shipped-field-reader", [PLAIN, *function(
        "field_end", current_spelling(field_signature), current_spelling(field_source), scoped=False)])
    field_pin = field["identities"]["field_end"]
    assert field_pin == "bbfb4499c22449c9ec2f20b8f6e98608aec26163eb2052c6d04403e51f582c74"

    package, records = author_guard_component(client, field, field_pin, links=selected_links(trap, stdlib))
    return (trap, stdlib, package), records


def author_guard_component(client, field, field_pin, *, links=None):
    original_rewrite, rewrite_sig, rewrite = source(COMPILER, REWRITE)
    rewrite = current_spelling(rewrite)
    if links is not None:
        rewrite = regenerate_link_guard(rewrite, links)
    for label, candidate in (
        ("mixed-tuple-types", rewrite.replace(", true)", ", 0_u8)", 1)),
        ("duplicate-tuple-binding", rewrite.replace("(header, is_guard)", "(header, header)", 1)),
    ):
        assert candidate != rewrite
        error = apply(client, field, label, [PLAIN, *function("guard_rewrite", rewrite_sig, candidate)], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    staged = apply(client, field, "shipped-guard-rewrite", [PLAIN, *function("guard_rewrite", rewrite_sig, rewrite)])
    rewrite_pin = staged["identities"]["guard_rewrite"]

    original_dispatch, dispatch_sig, dispatch = source(COMPILER, DISPATCH)
    dispatch = current_spelling(dispatch)
    assert dispatch.count(FIELD) == dispatch.count(REWRITE) == 1
    dispatch = dispatch.replace(FIELD, field_pin)
    error = apply(client, staged, "archived-rewrite-pin", [PLAIN, *function("guard_dispatch", dispatch_sig, dispatch)], succeeds=False)
    assert error["code"] in ("MissingDependency", "ValidationFailed"), error
    dispatch = dispatch.replace(REWRITE, rewrite_pin)
    final = apply(client, staged, "shipped-guard-dispatch", [PLAIN, *function("guard_dispatch", dispatch_sig, dispatch)])
    verify(client, final)
    package = publish(client, final)
    dispatch_pin = final["identities"]["guard_dispatch"]
    records = tables(client)
    for original, pin, name in ((original_rewrite, rewrite_pin, "is_guard"), (original_dispatch, dispatch_pin, "source_signature")):
        row = records["functions"][pin]
        assert row["canonicalTextVersion"] == 1 and name in row["canonicalBody"], row
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"]), row
        assert pin == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"],
            "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"],
            "arch": row["arch"], "os": row["os"],
        })
        for key in ("functionSignatureHash", "providedContractHash"):
            assert row[key] == original[key], (key, row, original)
        print(f"{original['implHash']} -> {pin}, BodyHash {row['bodyHash']}", flush=True)
    edges = {edge["calleeImplHash"] for edge in records["verification_obligations"].values()
             if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == dispatch_pin}
    assert edges == {field_pin, rewrite_pin}, edges
    return package, records["functions"]


def inputs_and_expected():
    _, _, body = source(COMPILER, REWRITE)
    literals = [rust_byte_literal(item) for item in re.findall(BYTE_LITERAL, body)]
    links, _, implementation, signature, source_signature, input_bytes, _, header = literals[:8]
    projector, actual_signature, actual_source = source(COMPILER, PROJECTOR)
    assert (implementation, signature, source_signature, input_bytes) == (
        PROJECTOR.encode(), projector["functionSignatureHash"].encode(),
        actual_signature.encode(), actual_source.encode(),
    )
    def table(name):
        contents = re.search(r"let " + name + r" = \[(.*?)\n    \];", body, re.DOTALL)[1]
        return [rust_byte_literal(item) for item in re.findall(BYTE_LITERAL, contents)]
    operands, replacements = table("operands"), table("lowered")
    lookup = dict(zip(operands, replacements, strict=True))
    scanner = re.compile(rb'''"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|''' + b"|".join(map(re.escape, operands)), re.DOTALL)
    prologue = rust_byte_literal(re.search(r"if is_guard \{.*?extend_from_slice\(output, (" + BYTE_LITERAL + ")", body, re.DOTALL)[1])
    epilogue = literals[-1]
    expected = header + prologue + b"".join(
        scanner.sub(lambda token: lookup.get(token[0], token[0]), input_bytes[start:end])
        for start, end in ((2, 1634), (2188, 2979))
    ) + epilogue
    contract = projector["providedContractHash"].encode()
    fields = [implementation, input_bytes, contract, signature, b"", b"", signature, source_signature]
    good = field_bytes(fields)
    invalid = [good[:-1], good + b"x"]
    for index, value in ((0, b"g" + implementation[1:]), (1, input_bytes[:-1] + b"!"),
                         (3, bytes([ord("1") if signature[0] == ord("0") else ord("0")]) + signature[1:]), (4, b"x86_64"), (7, b"other")):
        changed = fields.copy()
        assert value != changed[index]
        changed[index] = value
        invalid.append(field_bytes(changed))
    unmatched_implementation = b"a" * 64
    wildcard = field_bytes([unmatched_implementation, *fields[1:]])
    unmatched_signature = b"b" * 64
    wrong_arm_metadata = field_bytes([*fields[:3], unmatched_signature, b"", b"", unmatched_signature, source_signature])
    return implementation, contract, signature, links, good, invalid, expected, wildcard, wrong_arm_metadata


def historical(stage0, work, levels, extra_wrapper=""):
    emitted = emit_compiler(stage0, work)
    wrapper = f"""
pub fn dispatch(input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8], links: &[u8]) -> Vec<u8> {{
    llmlang_source_{DISPATCH}(input, implementation, contract, signature, links)
}}
"""
    rust = work / "historical_guard.rs"
    rust.write_bytes(emitted + b"\n" + (wrapper + extra_wrapper).encode())
    result = {}
    for level in levels:
        artifact = work / f"libllmlang_historical_o{level}.rlib"
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--crate-type=rlib",
                        "--crate-name=llmlang_historical", "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
                        str(rust), "-o", str(artifact)], check=True, timeout=120, capture_output=True)
        result[level] = artifact
    return result


def execute_guard(work, built, level, oracle, archive, *, links=None):
    implementation, contract, signature, archived_links, frame, invalid, expected, wildcard, wrong_arm_metadata = oracle
    active_links = archived_links if links is None else links
    bad_frames = ",".join(f"&{list(item)}" for item in invalid)
    entry = built["exports"][f"{COMPILER}.guard_dispatch"]
    run_native_witness(work, built, level, "guard-projector", f"""
extern crate llmlang_historical as historical;
fn main() {{
    let input = &{list(frame)};
    let implementation = &{list(implementation)};
    let contract = &{list(contract)};
    let signature = &{list(signature)};
    let archived_links = &{list(archived_links)};
    let active_links = &{list(active_links)};
    let expected = &{list(expected)};
    let active = llmlang_native::{entry};
    assert_eq!(historical::dispatch(input, implementation, contract, signature, archived_links), expected);
    assert_eq!(active(input, implementation, contract, signature, active_links).unwrap(), expected);
    if active_links != archived_links {{
        assert!(historical::dispatch(input, implementation, contract, signature, active_links).is_empty());
        assert!(active(input, implementation, contract, signature, archived_links).unwrap().is_empty());
    }}
    let bad: &[&[u8]] = &[{bad_frames}];
    for frame in bad {{
        assert!(historical::dispatch(frame, implementation, contract, signature, archived_links).is_empty());
        assert!(active(frame, implementation, contract, signature, active_links).unwrap().is_empty());
    }}
    assert!(historical::dispatch(input, implementation, contract, signature, b"wrong").is_empty());
    assert!(active(input, implementation, contract, signature, b"wrong").unwrap().is_empty());
    let bad_arms: [(&[u8], &[u8], &[u8]); 2] = [
        (&{list(wildcard)}, &[b'a'; 64], signature),
        (&{list(wrong_arm_metadata)}, implementation, &[b'b'; 64]),
    ];
    for (frame, pin, sig) in bad_arms {{
        assert!(historical::dispatch(frame, pin, contract, sig, archived_links).is_empty());
        assert!(active(frame, pin, contract, sig, active_links).unwrap().is_empty());
    }}
}}
""", historical=archive)
    return len(expected), len(invalid) + 3 + 2 * (active_links != archived_links)


def exercise(server, stage0, work):
    oracle = inputs_and_expected()
    with session(server, work / "author", "file") as client:
        packages, records = author(client)
        version = packages[-1]["version_hash"]
        receipts = {level: client.call("build_package", {**TARGET, "optimize": bool(level),
                    "expected_version_hash": version})["build_inputs"] for level in (0, 3)}
    paths = [clean_git_package(work / package["package_name"], package) for package in packages]
    archives = historical(stage0, work, receipts)
    for backend in ("file", "sqlite"):
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            refused = client.call("import_package", {"path": str(paths[-1])}, succeeds=False)
            assert refused["code"] == "MissingDependency", refused
            restored = [client.call("import_package", {"path": str(path)}) for path in paths]
            assert [package["version_hash"] for package in restored] == [package["version_hash"] for package in packages]
            links = selected_links(*restored[:2])
            assert links != oracle[3]
            assert tables(client)["functions"] == records
            for level, receipt in receipts.items():
                built = client.call("build_package", {**TARGET, "optimize": bool(level), "expected_build_inputs": receipt})
                assert built["build_inputs"] == receipt
                size, refusals = execute_guard(work, built, level, oracle, archives[level], links=links)
                print(f"{backend} O{level}: {size} expected bytes and {refusals} refusals", flush=True)
    print(f"Compiler closure VersionHash {version}")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("server", type=Path)
    cli.add_argument("stage0", type=Path)
    args = cli.parse_args()
    with TemporaryDirectory(prefix="llmlang-guard-projector-") as directory:
        exercise(args.server.resolve(strict=True), args.stage0.resolve(strict=True), Path(directory))
