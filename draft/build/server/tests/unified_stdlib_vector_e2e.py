"""Publish, prove and cold-build the shipped generic vector providers."""

import argparse
import ast
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_project_subcommands_e2e import CAPACITY, CAPACITY_LSX, OFFSET as FRAME_OFFSET, emit_compiler
from bootstrap_spg_framing_e2e import field_bytes
from bootstrap_offset_reference import offset_hash
from bootstrap_read_reference import TABLE, quoted_hash, read_hash
from bootstrap_u149_repin_e2e import run_bound_queries
from unified_bootstrap_token_e2e import (
    DECIMAL, DECIMAL_SIGNATURE, GUARD, GUARD_SIGNATURE, ORIGINAL as SCANNER,
    SIGNATURE as SCANNER_SIGNATURE, historical_row,
)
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
    package = historical_package(COMPILER)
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
        (historical_package(COMPILER) / "functions.json").read_bytes())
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


READ = "085319a7ec07a29227c9e628076f0a42bd3e182910a1d9c4c562fb846b3ee7b6"
SIZE_READER = "bootstrap_size_boundary"
SIGNED_READ = "c9a88278ef7f90135613ec97fd04e9b72b4a1e0fa30ca75d4006778351fa150c"
FRAME_SPAN = "5719c493aed854c2dff5b4cdd11f541cdacd00f8639f7f709dac159558f0f274"


def assert_size_row(row, evidence):
    assert row["canonicalTextVersion"] == 1
    assert row["canonicalBody"] == evidence["source"], row
    assert row["functionSignatureHash"] == evidence["signature_hash"]
    assert row["providedContractHash"] == evidence["provided_contract_hash"]
    assert row["bodyHash"] == evidence["body_hash"]
    assert row["implHash"] != evidence["historical_implementation"]


def publish_size_reader(server, work, evidence):
    with session(server, work / "size-author") as client:
        archive = historical_row(evidence["historical_implementation"])
        assert archive["functionSignatureHash"] == evidence["historical_signature_hash"]
        assert archive["providedContractHash"] == evidence["provided_contract_hash"]

        def operations(source):
            return [{"op": "put_contract", "id": "plain", "rules": []},
                    *public_function(SIZE_READER, "read", evidence["signature"], source)]

        workspace = create(client, SIZE_READER)
        refuse = apply(client, workspace, "historical-cast", operations(archive["canonicalBody"]), succeeds=False)
        assert refuse["code"] in ("InvalidArguments", "ValidationFailed"), refuse
        staged = apply(client, workspace, "typed-size-reader", operations(evidence["source"]))
        verify(client, staged)
        publication = publish(client, staged)
        rows = client.call("inspect_spg", {"package_name": SIZE_READER, "mode": "raw"})["tables"]["functions"]
        row = rows[staged["identities"]["read"]]
        assert_size_row(row, evidence)
        assert row["implHash"] == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"],
            "provided_contract_hash": row["providedContractHash"],
            "body_hash": row["bodyHash"],
        })
        receipts = {
            level: client.call("build_package", {
                "package_name": SIZE_READER, "target": "linux-x86_64", "optimize": bool(level),
                "expected_version_hash": publication["version_hash"],
            })["build_inputs"]
            for level in (0, 3)
        }
        return clean_git_package(work / "signed-reader-git", publication), publication, row, receipts


def author_read_emitter(client):
    loaded = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"]
    scanner, = (pin for pin, row in loaded.items() if row.get("bodyHash") ==
                "f3df7643d615f21861c58286608439026da9f776249663bfcfe09af98ca86a63")
    decimal, = (pin for pin, row in loaded.items() if row.get("bodyHash") ==
                "9a51ba91dd5e103949fbdb0342bea2abbe0e679976cd37f8830ba92ca5d67460")
    fixture_path = Path(__file__).with_name("fixtures") / "bootstrap_read_emitter_current.llm"
    contract = historical_row(READ)["providedContractHash"]
    source = fixture_path.read_text()
    assert source.count(f'"{scanner}"') == 2 and source.count(f'"{decimal}"') == 1
    assert source.count(f'"{contract}"') == 3
    workspace = client.call("open_workspace", {"package_name": COMPILER})

    def operations(body):
        group = public_function(COMPILER, "emit_read", "(input: ByteSlice) -> ByteVec", body)
        for operation in (group[0], group[2]):
            operation.update(arch="x86_64", os="linux")
        return [{"op": "put_contract", "id": "plain", "rules": []}, *group]

    for label, changed in (
        ("short-table", source.replace('&b"return"[..], &b"<fallback>"[..]', '&b"return"[..]', 1)),
        ("permuted-table", source.replace('&b"{"[..], &b"if"[..]', '&b"if"[..], &b"{"[..]', 1)),
        ("invalid-window", source.replace('&b"{"[..]', '&b"{"[..2]', 1)),
        ("exclusive-window", source.replace('&b"{"[..]', '&mut b"{"[..]', 1)),
        ("stale-spelling", source.replace('b"USize"', 'b"Usize"')),
        ("historical-reader-pin", source.replace(f'"{decimal}"', f'"{DECIMAL}"', 1)),
        ("misindexed-table", source.replace("tokens[token]", "tokens[token + 1]")),
    ):
        assert changed != source, label
        refused = apply(client, workspace, label, operations(changed), succeeds=False)
        assert refused["code"] in ("InvalidArguments", "MissingDependency", "ValidationFailed"), refused
    staged = apply(client, workspace, "original-read-projector-dependency", operations(source))
    verified = client.call("verify_workspace", scope(staged))
    assert verified["report"]["ok"], verified["report"]
    pin = staged["identities"]["emit_read"]
    checks = [check for check in verified["dependency_upgrade"]["checks"]
              if check["caller_impl_hash"] == pin]
    assert len(checks) == 6 and all(check["status"] == "VERIFIED" for check in checks), checks
    quoted = historical_row("80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465")
    quoted_source = quoted["canonicalBody"].replace(SCANNER, scanner)
    quoted_signature = "(input: ByteSlice, start: USize, expected: ByteSlice) -> USize"

    def quoted_operations(body):
        return [{"op": "put_contract", "id": "plain", "rules": []},
                *public_function(COMPILER, "quoted_pin", quoted_signature, body)]

    for label, changed in (
        ("wrong-quoted-pin", quoted_source.replace(scanner, "f" * 64)),
        ("missing-closing-byte", quoted_source.replace("length - at < 65", "length - at < 64")),
        ("wrong-quoted-window", quoted_source.replace("at..at + 64", "at..at + 63")),
    ):
        assert changed != quoted_source, label
        refused = apply(client, staged, label, quoted_operations(changed), succeeds=False)
        assert refused["code"] in ("InvalidArguments", "MissingDependency", "ValidationFailed"), refused
    staged = apply(client, staged, "original-quoted-pin-reader", quoted_operations(quoted_source))
    verify(client, staged)
    published = publish(client, staged)
    functions = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"]
    quote_pin = staged["identities"]["quoted_pin"]
    quote_row = functions[quote_pin]
    assert quote_row["canonicalTextVersion"] == 1
    assert quote_row["bodyHash"] == quoted_hash(scanner, quote_row["providedContractHash"])
    print(f"Quoted pin reader {quote_pin} with BodyHash {quote_row['bodyHash']}", flush=True)
    row = functions[pin]
    assert row["canonicalTextVersion"] == 1 and "let tokens" in row["canonicalBody"], row
    statements = row["semanticBody"]["body"]["statements"]
    assert statements[0]["ty"] == "[Sequence<U8>; 41]"
    assert len(statements[0]["initializer"]["elements"]) == 41
    assert row["bodyHash"] == read_hash(scanner, decimal, row["providedContractHash"],
                                       row["packageReferences"]), row["bodyHash"]
    print(f"Read emitter {pin} with BodyHash {row['bodyHash']} as {published['version_hash']}", flush=True)
    return published, pin, row, quote_pin, quote_row


FIELD = "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc"
OFFSET = "e9b8e77253a3fb88ad473a107b201143a8002ed17975c9da3c55c677e59ff7de"
PROJECTOR = "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5"
ACTIVE_RENDERER_PROJECTOR = "row_projector_active_renderer"
ARCHIVED_RENDERER_LINKS = (
    b"d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f"
    b"8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c"
)


SOURCE_REWRITES = {
    "rewrite_launcher": "d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26",
    "rewrite_renderer": "abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338",
}
BYTE_LITERAL = r'b"(?:\\[\s\S]|[^"\\])*"'


def rust_byte_literal(source):
    # Rust removes indentation after an escaped line ending.
    return ast.literal_eval(re.sub(r"\\\r?\n[ \t\r\n]*", "", source))


def rewrite_fixture(pin):
    source = historical_row(pin)["canonicalBody"]
    expected = rust_byte_literal(re.search(r"if input != (" + BYTE_LITERAL + ")", source)[1])
    prefix = rust_byte_literal(re.search(r"let mut output = stdlib::to_vec\(\s*(" + BYTE_LITERAL + ")", source)[1])
    def table(name):
        payload = re.search(rf"let {name} = \[(.*?)\n    \];", source, re.DOTALL)[1]
        return [rust_byte_literal(item) for item in re.findall(BYTE_LITERAL, payload)]
    return source, expected, prefix, table("operands"), table("lowered")


def author_source_rewrites(client):
    workspace = client.call("open_workspace", {"package_name": COMPILER})
    def operations(name, source):
        group = public_function(COMPILER, name, "(input: ByteSlice) -> ByteVec", source)
        for operation in (group[0], group[2]):
            operation.update(arch="x86_64", os="linux")
        return [{"op": "put_contract", "id": "plain", "rules": []}, *group]

    results = {}
    for name, original in SOURCE_REWRITES.items():
        source, expected, prefix, operands, lowered = rewrite_fixture(original)
        # Update source type tokens only. The verbatim input, rewrite operands
        # and generated source are separate byte data.
        active = re.sub(BYTE_LITERAL + r"|\bUsize\b",
                        lambda match: "USize" if match[0] == "Usize" else match[0], source)
        for label, corrupted in (
            ("empty-operand", active.replace(f"&{re.search(BYTE_LITERAL, active[active.index('let operands'):])[0]}[..]",
                                              '&b""[..]', 1)),
            ("bad-width", active.replace("width <= limit - cursor", "width < limit - cursor")),
            ("unprotected-progress", active.replace("cursor += width", "cursor += 0")),
        ):
            assert corrupted != active
            refusal = apply(client, workspace, f"{name}-{label}", operations(name, corrupted), succeeds=False)
            assert refusal["code"] in ("InvalidArguments", "ValidationFailed"), refusal
        original_literal = re.search(r"if input != (" + BYTE_LITERAL + ")", active)[1]
        first_width = 2 if original_literal[2] == "\\" else 1
        changed_literal = original_literal[:2] + f"\\x{expected[0] ^ 1:02x}" + original_literal[2 + first_width:]
        assert rust_byte_literal(changed_literal) == bytes([expected[0] ^ 1]) + expected[1:]
        edited = active.replace(original_literal, changed_literal, 1)
        alternate = apply(client, workspace, f"{name}-new-literal", operations(name, edited))
        # Work on the alternate workspace revision so the normal publication
        # contains the exact original body only.
        alternative_pin = alternate["identities"][name]
        current = client.call("open_workspace", {"package_name": COMPILER})
        staged = apply(client, current, f"{name}-original", operations(name, active))
        pin = staged["identities"][name]
        assert pin != alternative_pin
        verify(client, staged)
        published = publish(client, staged)
        raw = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"]
        row = raw[pin]
        assert row["canonicalTextVersion"] == 1 and alternative_pin not in raw
        body = row["semanticBody"]["body"]["statements"]
        assert body[0]["condition"]["right"] == dict(kind="byte_string", length=len(expected), bytes=list(expected))
        assert body[3]["initializer"]["arguments"][0]["bytes"] == list(prefix)
        for parsed, fixtures in ((body[1], operands), (body[2], lowered)):
            assert parsed["initializer"]["length"] == len(fixtures)
            assert [bytes(entry["base"]["bytes"]) for entry in parsed["initializer"]["elements"]] == fixtures
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        print(f"{name} {pin}, BodyHash {row['bodyHash']}, {len(expected)} literal bytes", flush=True)
        results[original] = (pin, row)
        workspace = client.call("open_workspace", {"package_name": COMPILER})
    return published, results


LINK_EMITTERS = {
    "emit_validator": "460809f3182e3456dfe3dacf05f6f75cfd3cdef5c69896a7bf492441d1a4c0db",
    "emit_join": "b4baed718adaec96b3344f867b57e544f51b92098e15b0d15fbf5e314ac0ad06",
}
ORIGINAL_QUOTED = "80565129d28878a071d902b43ad30814d555b3afd30a5b5a74c242e6e23b7465"


def author_link_emitters(client, quoted_pin):
    raw = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"]
    scanner, = (pin for pin, row in raw.items() if row["bodyHash"] ==
                "f3df7643d615f21861c58286608439026da9f776249663bfcfe09af98ca86a63")
    results = {}
    for name, original in LINK_EMITTERS.items():
        active = (historical_row(original)["canonicalBody"].replace("Usize", "USize")
                  .replace(ORIGINAL_QUOTED, quoted_pin).replace(SCANNER, scanner))
        opened = client.call("open_workspace", {"package_name": COMPILER})
        def operations(source):
            group = public_function(COMPILER, name, "(input: ByteSlice, links: ByteSlice) -> ByteVec", source)
            for operation in (group[0], group[2]):
                operation.update(arch="x86_64", os="linux")
            return [{"op": "put_contract", "id": "plain", "rules": []}, *group]
        for label, changed in (
            ("bad-provider", active.replace(quoted_pin, "a" * 64)),
            ("invalid-link-range", active.replace("..128]", "..129]") if name == "emit_join" else
             active.replace("..pin + 128]", "..pin + 129]")),
            ("wrong-borrow", active.replace("for &byte in links", "for byte in links")),
        ):
            assert changed != active
            error = apply(client, opened, f"{name}-{label}", operations(changed), succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed", "MissingDependency"), error
        staged = apply(client, opened, f"{name}-original", operations(active))
        verify(client, staged)
        package = publish(client, staged)
        pin = staged["identities"][name]
        rows = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"]
        assert rows[pin]["canonicalTextVersion"] == 1
        print(f"{name} {pin}, BodyHash {rows[pin]['bodyHash']}", flush=True)
        results[original] = (pin, rows[pin])
    return package, results


def close_available_projector_dependencies(client, offset, read, rewrites, *, size_boundary=None, renderer_links=None):
    workspace = client.call("open_workspace", {"package_name": COMPILER})
    raw = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"]
    scanner, = (pin for pin, row in raw.items() if row.get("bodyHash") ==
                "f3df7643d615f21861c58286608439026da9f776249663bfcfe09af98ca86a63")

    def function(name, signature, source):
        return [{"op": "put_contract", "id": "plain", "rules": []},
                *public_function(COMPILER, name, signature, source)]

    guard_source = historical_row(GUARD)["canonicalBody"].replace(SCANNER, scanner).replace("Usize", "USize")
    guard = apply(client, workspace, "exact-projector-guard", function(
        "operand_guard", GUARD_SIGNATURE, guard_source))
    field_source = (size_boundary["field_end"]["source"] if size_boundary else
                    historical_row(FIELD)["canonicalBody"].replace("Usize", "USize"))
    dependencies = apply(client, guard, "exact-projector-field-reader", function(
        "field_end", "(input: ByteSlice, start: USize) -> USize", field_source))
    field_pin = dependencies["identities"]["field_end"]
    guard_pin = guard["identities"]["operand_guard"]
    assert field_pin == "bbfb4499c22449c9ec2f20b8f6e98608aec26163eb2052c6d04403e51f582c74"
    assert guard_pin == "66c2af40bde20f3b669ee7c82f11f90f7fabaee2858140f66a64a5607354316b"
    resolved = [
        (FIELD, field_pin), (GUARD, guard_pin), (OFFSET, offset), (READ, read),
        *((prior, result[0]) for prior, result in rewrites.items()),
    ]
    if size_boundary:
        projector_evidence = size_boundary["projector"]
        assert dict(projector_evidence["references"]) == dict(resolved)
        source = projector_evidence["source"]
    else:
        source = historical_row(PROJECTOR)["canonicalBody"].replace("Usize", "USize")
        for historical, active in resolved:
            assert source.count(historical) == 1
            source = source.replace(historical, active)
    signature = ("(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, "
                 "source_mode: U8, links: ByteSlice) -> ByteVec")
    def projector(body):
        ops = function("row_projector", signature, body)
        for operation in ops:
            if operation["op"] in ("put_function", "bind"):
                operation.update(arch="x86_64", os="linux")
        return ops

    for label, changed in (
        ("bad-field-provider", source.replace(field_pin, "a" * 64)),
        ("wrong-branch-provider", source.replace(read, offset)),
        ("reversed-field-range", re.sub(r"starts\s*\[7\]\s*\.\.\s*ends\s*\[7\]", "ends[7]..starts[7]", source)),
        ("short-exclusive-window", re.sub(r"&\s*mut operands\s*\[\.\.\]", "&mut operands[..3]", source)),
    ):
        assert changed != source
        error = apply(client, dependencies, label, projector(changed), succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed", "MissingDependency"), error
    if renderer_links is not None:
        assert size_boundary is None
        source = current_renderer_source(source, renderer_links)
        stale = source.replace(renderer_links.decode(), "0" * 128)
        rejected = apply(client, dependencies, "stale-renderer-guard", projector(stale), succeeds=False)
        assert "command guard links differ from the resolved publications" in rejected["message"], rejected
    staged = apply(client, dependencies, "original-row-projector", projector(source))
    verify(client, staged)
    committed = publish(client, staged)
    pin = staged["identities"]["row_projector"]
    raw = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]
    row = raw["functions"][pin]
    assert row["canonicalTextVersion"] == 1
    if size_boundary:
        for key in ("body_hash", "impl_hash", "signature_hash", "provided_contract_hash"):
            field = {"body_hash": "bodyHash", "impl_hash": "implHash",
                     "signature_hash": "functionSignatureHash",
                     "provided_contract_hash": "providedContractHash"}[key]
            assert row[field] == projector_evidence[key], key
        assert row["canonicalBody"] == source
    edges = {edge["calleeImplHash"] for edge in raw["verification_obligations"].values()
             if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == pin}
    assert edges == {field_pin, guard_pin, offset, read, *(record[0] for record in rewrites.values())}
    print(f"row projector {pin}, BodyHash {row['bodyHash']}, version {committed['version_hash']}", flush=True)
    return committed, pin, row


def current_renderer_source(source, links):
    """Replace just the renderer's original 128-byte dependency pair."""
    assert re.fullmatch(rb"[0-9a-f]{128}", links) and links != ARCHIVED_RENDERER_LINKS
    assert source.count(ARCHIVED_RENDERER_LINKS.decode()) == 1
    return source.replace(ARCHIVED_RENDERER_LINKS.decode(), links.decode())


def author_current_renderer_guard(client, builtin, stdlib, projector):
    """Publish the mode-three renderer guard under the exact current dependency pair."""
    assert (builtin["package_name"], stdlib["package_name"]) == ("builtin", "stdlib")
    assert stdlib["imports"]["builtin:native_package"] == builtin["version_hash"]
    links = (builtin["version_hash"] + stdlib["version_hash"]).encode()
    assert re.fullmatch(rb"[0-9a-f]{128}", links) and links != ARCHIVED_RENDERER_LINKS
    body = projector["canonicalBody"]
    original = ARCHIVED_RENDERER_LINKS.decode()
    assert body.count(original) == 1
    signature = ("(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, "
                 "source_mode: U8, links: ByteSlice) -> ByteVec")

    def operations(pair, *, scoped=True):
        changes = public_function(COMPILER, ACTIVE_RENDERER_PROJECTOR, signature, body.replace(original, pair.decode()))
        for change in changes:
            if scoped and change["op"] in ("put_function", "bind"):
                change.update(arch="x86_64", os="linux")
        return [{"op": "put_contract", "id": "plain", "rules": []}, *changes]

    workspace = client.call("open_workspace", {"package_name": COMPILER})
    rejected = apply(client, workspace, "renderer-links-portable", operations(links, scoped=False), succeeds=False)
    assert rejected["code"] == "InvalidArguments", rejected
    assert "the exact bootstrap byte emitter requires Linux x86-64 scope" in rejected["message"], rejected
    for label, changed in (("stale", b"0" * 64 + links[64:]), ("swapped", links[64:] + links[:64])):
        assert changed not in (links, ARCHIVED_RENDERER_LINKS)
        rejected = apply(client, workspace, f"renderer-links-{label}", operations(changed), succeeds=False)
        assert "command guard links differ from the resolved publications" in rejected["message"], rejected
    for label, changed in (("short", links[:-1]), ("invalid-hex", b"g" + links[1:])):
        rejected = apply(client, workspace, f"renderer-links-{label}", operations(changed), succeeds=False)
        assert rejected["code"] in ("InvalidArguments", "ValidationFailed"), rejected

    staged = apply(client, workspace, "renderer-links-exact", operations(links))
    verify(client, staged)
    package = publish(client, staged)
    pin = staged["identities"][ACTIVE_RENDERER_PROJECTOR]
    tables = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]
    row = tables["functions"][pin]
    assert tables["functions"][projector["implHash"]] == projector
    check_current_renderer_guard(tables, row, projector, links)
    return package, row, links


def check_current_renderer_guard(tables, row, projector, links):
    """Check that only the publication-pair literal changed in source and typed identity."""
    expected_body = projector["canonicalBody"].replace(ARCHIVED_RENDERER_LINKS.decode(), links.decode())
    assert row["canonicalTextVersion"] == 1 and row["canonicalBody"] == expected_body
    assert (row["arch"], row["os"]) == ("x86_64", "linux")
    for key in ("functionSignatureHash", "providedContractHash", "packageReferences"):
        assert row[key] == projector[key], key

    def literal(pair):
        return json.dumps({"kind": "byte_string", "length": len(pair), "bytes": list(pair)}, sort_keys=True)

    ast_text = json.dumps(projector["semanticBody"], sort_keys=True)
    old_literal = literal(ARCHIVED_RENDERER_LINKS)
    assert ast_text.count(old_literal) == 1
    expected_ast = json.loads(ast_text.replace(old_literal, literal(links)))
    assert row["semanticBody"] == expected_ast
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected_ast) != projector["bodyHash"]
    pin = row["implHash"]
    assert pin == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"], "arch": row["arch"], "os": row["os"],
    })
    interface, = (key for key, value in tables["interfaces"].items()
                  if value["name"] == f"{COMPILER}.{ACTIVE_RENDERER_PROJECTOR}")
    binding, = (value for value in tables["bindings"].values() if value["interfaceHash"] == interface)
    assert (binding["arch"], binding["os"], binding["implHash"]) == ("x86_64", "linux", pin)

    def callees(implementation):
        return {edge["calleeImplHash"] for edge in tables["verification_obligations"].values()
                if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == implementation}

    expected_callees = callees(projector["implHash"])
    assert len(expected_callees) == 8 and callees(pin) == expected_callees


def prove_projector_windows():
    prelude = """
(set-logic QF_LIA)
(declare-const slot Int)
(declare-const length Int)
(declare-const at Int)
(declare-const count Int)
(assert (<= 0 length 9223372036854775807))
(assert (>= at 0))
(assert (<= 0 count 4294967295))
(define-fun start () Int (+ at 4))
(define-fun end () Int (+ start count))
(define-fun bounded_field () Bool (and (<= at length) (<= 4 (- length at)) (<= count (- length start))))
(define-fun bounded_quote () Bool (and (<= at length) (<= 65 (- length at))))
"""
    checks = [
        ("read-table-slot", f"(<= 0 slot {len(TABLE) - 1})",
         f"(and (< slot {len(TABLE)}) (<= (+ slot 1) {len(TABLE)}))", "unsat"),
        ("short-token-table", f"(<= 0 slot {len(TABLE) - 1})", f"(< slot {len(TABLE) - 1})", "sat"),
        ("validator-link-pair", "(and (<= 0 slot 3) (= length 512))",
         "(<= 0 (* slot 128) (+ (* slot 128) 64) (+ (* slot 128) 128) length)", "unsat"),
        ("validator-short-links", "(and (<= 0 slot 3) (= length 511))",
         "(<= (+ (* slot 128) 128) length)", "sat"),
        ("validator-delimiter-progress", "(and (<= 0 count at) (< at length))",
         "(< count (+ at 1) (+ length 1))", "unsat"),
        ("validator-terminal-token", "(and (<= 0 count at) (= at length))",
         "(and (< count (+ at 1)) (<= (+ at 1) (+ length 1)))", "unsat"),
        ("join-link-windows", "(= length 256)", "(<= 0 64 128 192 length)", "unsat"),
        ("quoted-window", "bounded_quote", "(<= 0 at (+ at 64) length)", "unsat"),
        ("closing-quote-index", "bounded_quote", "(< (+ at 64) length)", "unsat"),
        ("no-room-for-closing-quote", "(<= (+ at 64) length)", "(< (+ at 64) length)", "sat"),
        ("projector-field-range", "bounded_field", "(<= 0 at start end length)", "unsat"),
        ("projector-field-progress", "bounded_field", "(< at end)", "unsat"),
        ("truncated-projector-field", "(and (<= start length) (> count (- length start)))",
         "(<= end length)", "sat"),
    ]
    archived_tables = [
        ("validator-rewrite", "d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26", 13),
        ("renderer-rewrite", "abb97c4ecefe44358fc5f26f6bf903e85df2e6f6b5afb24a6fe967e334e96338", 4),
    ]
    for name, pin, entries in archived_tables:
        body = historical_row(pin)["canonicalBody"]
        table = re.search(r"let operands = \[(.*?)\n    \];", body, re.DOTALL)[1]
        operands = [rust_byte_literal(token) for token in re.findall(r'b"(?:\\.|[^"\\])*"', table)]
        assert len(operands) == entries
        smallest, largest = min(map(len, operands)), max(map(len, operands))
        assert smallest > 0
        # Matched spans advance by a nonzero exact token width. The outer
        # recognizer still has to replay ordered branch/quote semantics.
        checks.extend([
            (f"{name}-progress", f"(and (< at length) (<= {smallest} count {largest}) (<= count (- length at)))",
             "(< at (+ at count) (+ length 1))", "unsat"),
            (f"{name}-empty-prefix", "(and (< at length) (= count 0))", "(< at (+ at count))", "sat"),
        ])
    results = run_bound_queries([(name, f"{prelude}(assert {premise})\n(assert (not {goal}))", expected)
                                 for name, premise, goal, expected in checks])
    print(f"Table and window bounds {results}", flush=True)


def exercise(server, work, stage0=None, size_boundary=None):
    prove_projector_windows()
    if size_boundary is not None:
        signed_path, signed_public, signed_row, signed_receipts = publish_size_reader(
            server, work, size_boundary["signed_read"])
    historical = {}
    if stage0 is not None:
        directory = work / "historical"
        emitted = emit_compiler(stage0, directory)
        historical = {level: compile_historical_routes(directory, emitted, level) for level in (0, 3)}
        for level, archive in historical.items():
            execute_archived_link_validator(directory, archive, level)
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
        _, read_pin, read_record, quote_pin, quote_record = author_read_emitter(client)
        _, rewrite_records = author_source_rewrites(client)
        _, link_records = author_link_emitters(client, quote_pin)
        compiler, projector_pin, projector_row = close_available_projector_dependencies(
            client, offset_pin, read_pin, {**rewrite_records, **link_records}, size_boundary=size_boundary)
        compiler, renderer_projector, renderer_links = author_current_renderer_guard(
            client, provider, package, projector_row)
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
            read_cold = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"][read_pin]
            assert read_cold == read_record
            quote_cold = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"][quote_pin]
            assert quote_cold == quote_record
            compiler_rows = client.call("inspect_spg", {"package_name": COMPILER, "mode": "raw"})["tables"]["functions"]
            assert compiler_rows[projector_pin] == projector_row
            assert compiler_rows[renderer_projector["implHash"]] == renderer_projector
            if size_boundary:
                field = next(row for row in compiler_rows.values()
                             if row["functionSignatureHash"] == size_boundary["field_end"]["signature_hash"]
                             and row["bodyHash"] == size_boundary["field_end"]["body_hash"])
                assert_size_row(field, size_boundary["field_end"])
                restored = client.call("import_package", {"path": str(signed_path)})
                assert restored["version_hash"] == signed_public["version_hash"]
                rows = client.call("inspect_spg", {"package_name": SIZE_READER, "mode": "raw"})["tables"]["functions"]
                assert rows == {signed_row["implHash"]: signed_row}
            assert len(compiler_rows) == 14 and all(row.get("canonicalTextVersion") == 1
                                                   for row in compiler_rows.values())
            for rewrite_pin, row in (rewrite_records | link_records).values():
                assert compiler_rows[rewrite_pin] == row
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
                execute_read_emitter(work, prefix_built, level)
                execute_quoted_pin(work, prefix_built, level)
                execute_source_rewrites(work, prefix_built, level, historical.get(level))
                execute_link_emitters(work, prefix_built, level)
                execute_row_projector(work, prefix_built, level)
                execute_current_renderer_guard(work, prefix_built, level, renderer_links)
                if stage0 is not None:
                    execute_projector_cluster(work, prefix_built, level, historical[level])
                if size_boundary:
                    execute_read_size_boundary(work, prefix_built, level, historical[level], signed_row)
                    signed_build = client.call("build_package", {
                        "package_name": SIZE_READER, "target": "linux-x86_64", "optimize": bool(level),
                        "expected_build_inputs": signed_receipts[level],
                    })
                    assert signed_build["build_inputs"] == signed_receipts[level]
                    execute_signed_reads(work, signed_build, level, historical[level])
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


# Independent byte oracle for the fixed two-argument guarded-read format.
READ_GRAMMAR_ORACLE = r"""
const READ_FALLBACKS: [i32; 7] = [i32::MIN + 1, -258, -1, 0, 1, 0x12345678, i32::MAX];

fn input(first: &str, second: &str, size: &str) -> String {
    format!("{{ if offset < 0_i32 {{ return {first}_i32; }}
        let index = offset as {size};
        if index >= slice::len(input) {{ return {second}_i32; }}
        return input[index] as I32; }}")
}

fn lsr(fallback: i32) -> Vec<u8> {
    let mut frame = b"LSR\x02p\0\0\0\0p\x01\0\0\0c".to_vec();
    frame.extend_from_slice(&fallback.to_be_bytes());
    frame.extend_from_slice(b"G\0\x01\x02\0");
    frame
}
"""


def execute_read_emitter(work, artifact, level):
    symbol = artifact["exports"][f"{COMPILER}.emit_read"]
    source = work / f"read_{level}.rs"
    source.write_text(READ_GRAMMAR_ORACLE + r"""
fn main() {
    for number in READ_FALLBACKS {
        let text = input(&number.to_string(), &number.to_string(), "USize");
        let expected = lsr(number);
        let mut output = llmlang_native::EMIT(text.as_bytes()).unwrap();
        assert_eq!(output.len(), 24);
        assert_eq!(output, expected);
        output[0] ^= 255;
        assert_eq!(llmlang_native::EMIT(text.as_bytes()).unwrap(), expected);
    }
    let good = input("127", "127", "USize");
    for bad in [
        input("127", "128", "USize"), input("127", "127", "Usize"), input("127", "127", "ISize"),
        input("0127", "0127", "USize"), input("-2147483648", "-2147483648", "USize"),
        good.replace("index >=", "index >"), good[..good.len() - 1].to_owned(),
        format!("{good}!"), String::new(),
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


def execute_quoted_pin(work, artifact, level):
    symbol = artifact["exports"][f"{COMPILER}.quoted_pin"]
    source = work / f"quote_{level}.rs"
    source.write_text(r"""
fn reference(input: &[u8], start: u64, expected: &[u8]) -> u64 {
    let sentinel = input.len() as u64 + 1;
    let Some(tail) = usize::try_from(start).ok().and_then(|i| input.get(i..)) else { return sentinel };
    let skip = tail.iter().take_while(|byte| b" \t\n\r".contains(byte)).count();
    let Some(pin) = tail[skip..].strip_prefix(b"\"") else { return sentinel };
    let Some(quoted) = pin.get(..65) else { return sentinel };
    if quoted[64] == b'"' && &quoted[..64] == expected {
        start + (skip + 66) as u64
    } else {
        sentinel
    }
}

fn main() {
    let mut data = [b'a'; 70];
    data[..3].copy_from_slice(b" \t\"");
    data[67] = b'"';
    let expected = [b'a'; 64];
    for expanded in [0, 1, 2, 3, 63, 64, 65, 66, 67, 68, 69, 70] {
        for start in [0, 1, 2, 3, expanded as u64, u64::MAX] {
            let sample = &data[..expanded];
            for token in [&expected[..], &expected[..63], &[b'a'; 65], &[]] {
                let result = llmlang_native::EMIT(sample, start, token).unwrap();
                assert_eq!(result, reference(sample, start, token));
            }
        }
    }
    for byte in 0..=u8::MAX {
        for slot in [2, 3, 66, 67, 68] {
            let mut mutated = data;
            mutated[slot] = byte;
            let result = llmlang_native::EMIT(&mutated, 1, &expected).unwrap();
            assert_eq!(result, reference(&mutated, 1, &expected));
        }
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


def compile_historical_routes(work, emitted, level):
    source = work / "historical.rs"
    wrappers = "".join(
        f"pub fn {name}(input: &[u8]) -> Vec<u8> {{ llmlang_source_{pin}(input) }}\n"
        for name, pin in SOURCE_REWRITES.items()
    )
    wrappers += f"""
pub fn emit_read(input: &[u8]) -> Vec<u8> {{ llmlang_source_{READ}(input) }}
pub fn emit_validator(input: &[u8], links: &[u8]) -> Vec<u8> {{
    llmlang_source_{LINK_EMITTERS["emit_validator"]}(input, links)
}}
pub fn signed_read(input: &[u8], offset: i32) -> i32 {{ llmlang_source_{SIGNED_READ}(input, offset) }}
pub fn frame_offset(index: i32) -> Option<i32> {{ llmlang_source_{FRAME_OFFSET}(index).ok() }}
pub fn project_row(input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8], mode: u8, links: &[u8]) -> Vec<u8> {{
    llmlang_source_{PROJECTOR}(input, implementation, contract, signature, mode, links)
}}
pub fn row_projector(input: &[u8], implementation: &[u8], contract: &[u8], signature: &[u8]) -> Vec<u8> {{
    project_row(input, implementation, contract, signature, 0, b"")
}}
"""
    source.write_bytes(emitted + b"\n" + wrappers.encode())
    artifact = work / f"libllmlang_historical_o{level}.rlib"
    compilation = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--crate-type=rlib",
        "--crate-name=llmlang_historical", "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
        str(source), "-o", str(artifact),
    ], capture_output=True, timeout=120)
    assert compilation.returncode == 0, compilation.stderr.decode()
    return artifact


def rewrite_reference(input_bytes, operands, replacements, quote_sensitive):
    data = bytearray()
    at = 0
    while at < len(input_bytes):
        if quote_sensitive and input_bytes[at] in (34, 39):
            bound = at
            quote = input_bytes[at]
            bound += 1
            while input_bytes[bound] != quote:
                bound += 2 if input_bytes[bound] == 92 else 1
            data.extend(input_bytes[at:bound + 1])
            at = bound + 1
            continue
        for search, replacement in zip(operands, replacements):
            if input_bytes.startswith(search, at):
                data.extend(replacement)
                at += len(search)
                break
        else:
            data.append(input_bytes[at])
            at += 1
    return data


def execute_source_rewrites(work, artifact, level, historical=None):
    cases = []
    for name, pin in SOURCE_REWRITES.items():
        _, original, prefix, operands, replacements = rewrite_fixture(pin)
        output = prefix + rewrite_reference(original, operands, replacements, name == "rewrite_renderer")
        if name == "rewrite_launcher":
            assert len(output) == 2343
        else:
            assert len(output) == 10698
        compare_old = f"assert_eq!(llmlang_historical::{name}(input), expected);" if historical else ""
        cases.append(f"""
    let original: &[u8] = &{list(original)};
    let expected: &[u8] = &{list(output)};
    let call = llmlang_native::{artifact['exports'][f'{COMPILER}.{name}']};
    let compare = |input: &[u8], expected: &[u8]| {{
        let result = call(input).unwrap();
        {compare_old}
        assert_eq!(result, expected);
        result
    }};
    let mut output = compare(original, expected);
    output[0] ^= 255;
    compare(original, expected);
    let mut modified = original.to_vec();
    for index in 0..original.len() {{
        modified[index] ^= 1;
        compare(&modified, &[]);
        modified[index] ^= 1;
    }}
    compare(&original[..original.len() - 1], &[]);
    modified.push(0);
    compare(&modified, &[]);
    compare(&[], &[]);
""")
    run_native_witness(work, artifact, level, "rewrite", "fn main() {\n" + "".join(cases) + "\n}",
                       historical=historical)
    print(f"Source rewrite oracles passed at O{level}, historical replay={historical is not None}", flush=True)


def link_fixtures(size_token=b"USize"):
    claims = [bytes([value]) * 64 for value in b"abcd"]
    links = b"".join(claims)
    join_source = historical_row(LINK_EMITTERS["emit_join"])["canonicalBody"]
    token_data = re.search(r"let tokens = \[(.*?)\n    \];", join_source, re.DOTALL)[1]
    tokens = [rust_byte_literal(token) for token in re.findall(BYTE_LITERAL, token_data)]
    markers = [b"<offset implementation>", b"<offset contract>", b"<read implementation>", b"<read contract>"]
    values = {marker: b'"' + claim + b'"' for marker, claim in zip(markers, claims)}
    expected_source = b" ".join(values.get(token, token) for token in tokens)
    chunks = [rust_byte_literal(token) for token in re.findall(
        BYTE_LITERAL, join_source[join_source.index("let mut output ="):])]
    offset_name = b"pinned_" + claims[0] + b"_" + claims[1]
    read_name = b"pinned_" + claims[2] + b"_" + claims[3]
    expected_join = chunks[0] + offset_name + chunks[1] + read_name + chunks[2] + read_name + chunks[3]

    validation_source = historical_row(LINK_EMITTERS["emit_validator"])["canonicalBody"]
    shape = rust_byte_literal(re.search(r"let shape = (" + BYTE_LITERAL + ")", validation_source)[1])
    assert shape
    validator_claims = [bytes([value]) * 64 for value in b"01234567"]
    modes = [b"@capacity", b"@span", b"@offset", b"@read"]
    input_parts = []
    cargo_parts = []
    for word in (shape[:-1] if shape.endswith(b" ") else shape).split(b" "):
        word = size_token if word == b"Usize" else word
        if word in modes:
            slot = modes.index(word)
            a, b = validator_claims[2 * slot:2 * slot + 2]
            input_parts.append(b'call ( "' + a + b'" , "' + b + b'" ,')
            cargo_parts.append(word[1:] + b"(")
        else:
            input_parts.append(word)
            cargo_parts.append({size_token: b"usize", b"U8": b"u8", b"I32": b"i32"}.get(word, word))
        cargo_parts.append(b"\n" if word in (b";", b"{", b"}", b",") else b" ")
    tables = []
    for name in ("heads", "tails"):
        table = re.search(rf"let {name} = \[(.*?)\n    \];", validation_source, re.DOTALL)[1]
        tables.append([rust_byte_literal(token) for token in re.findall(BYTE_LITERAL, table)])
    headers = b"mod slice { pub fn len(input: &[u8]) -> usize { input.len() } }\n"
    for slot, (head, tail) in enumerate(zip(*tables)):
        headers += head + b"pinned_" + validator_claims[2 * slot] + b"_" + validator_claims[2 * slot + 1] + tail
    expected_validator = headers + b"pub fn validate(input: &[u8], callee_arity: u8) -> bool " + b"".join(cargo_parts)


    return [
        ("emit_join", expected_source, links, expected_join),
        ("emit_validator", b" ".join(input_parts), b"".join(validator_claims), expected_validator),
    ]


def execute_archived_link_validator(work, archive, level):
    """Compare the archived Rust output against the independent token rewrite."""
    _, source, links, expected = link_fixtures(b"Usize")[1]
    _, current, _, current_expected = link_fixtures()[1]
    assert source != current and expected == current_expected
    run_native_witness(work, {"artifact": archive}, level, "archived-validator", f"""
use llmlang_native::emit_validator;

fn main() {{
    let source = &{list(source)};
    let links = &{list(links)};
    let expected = &{list(expected)};
    assert_eq!(emit_validator(source, links).as_slice(), expected);
    assert!(emit_validator(&{list(current)}, links).is_empty());
    assert!(emit_validator(&source[..source.len()/2], links).is_empty());
    assert!(emit_validator(source, &links[..links.len()-1]).is_empty());
    for replacement in [b'g', b'f'] {{
        let mut changed = links.to_vec();
        changed[0] = replacement;
        assert!(emit_validator(source, &changed).is_empty());
    }}
}}
""")
    print(f"Archived validator O{level}: {len(expected)} exact output bytes and five refusals", flush=True)


def execute_link_emitters(work, artifact, level):
    blocks = []
    for name, input_bytes, link_bytes, output in link_fixtures():
        symbol = artifact["exports"][f"{COMPILER}.{name}"]
        blocks.append(f"""
    let source = &{list(input_bytes)};
    let links = &{list(link_bytes)};
    let output = llmlang_native::{symbol}(source, links).unwrap();
    assert_eq!(output.as_slice(), &{list(output)});
    for offset in [0, links.len() / 2, links.len() - 1] {{
        let mut altered = links.to_vec();
        altered[offset] = b'g';
        assert!(llmlang_native::{symbol}(source, &altered).unwrap().is_empty());
    }}
    assert!(llmlang_native::{symbol}(&source[..source.len() / 2], links).unwrap().is_empty());
    assert!(llmlang_native::{symbol}(source, &links[..links.len() - 1]).unwrap().is_empty());
""")
    run_native_witness(work, artifact, level, "link_emitters", "fn main() {\n" + "\n".join(blocks) + "\n}")


def execute_row_projector(work, artifact, level, *, active_mode_three_links=None):
    symbol = artifact["exports"][f"{COMPILER}.row_projector"]
    capacity = historical_row(CAPACITY)
    signatures = json.loads((historical_package(COMPILER) / "function_signatures.json").read_bytes())
    capacity_signature, = (row["functionSignatureContent"] for row in signatures
                           if row["functionSignatureHash"] == capacity["functionSignatureHash"])
    assert (capacity["arch"], capacity["os"]) == ("", "")
    assert capacity_signature == "(length: I32, capacity: I32) -> I32"
    routes = []
    for mode, (name, body, links, _) in enumerate(link_fixtures(), 1):
        subject = (b"(input: ByteSlice, count: I32) -> I32" if mode == 1 else
                   b"(input: ByteSlice, callee_arity: U8) -> Bool")
        leaf = artifact["exports"][f"{COMPILER}.{name}"]
        routes.append(f"""
    let implementation = [b'e'; 64];
    let body = &{list(body)};
    let links = &{list(links)};
    let fields = [implementation.as_slice(), body, &contract, &signature, b"", b"", &signature,
        &{list(subject)}];
    let exact = project(&frame(&fields), &implementation, &contract, &signature, {mode}, links).unwrap();
    assert!(!exact.is_empty());
    assert_eq!(exact, llmlang_native::{leaf}(body, links).unwrap());
    assert!(project(&frame(&fields), &implementation, &contract, &signature, {mode}, &links[..63]).unwrap().is_empty());
""")
    for mode, name, implementation, signature, links, subject in (
        (3, "rewrite_renderer", b"bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3",
         b"92cc8408632a0ca1e8854bdc7a9a0fc230e49f614542ad8cd54c40e4dab9bef8",
         ARCHIVED_RENDERER_LINKS,
         b"(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec"),
        (4, "rewrite_launcher", b"55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
         b"c" * 64, b"8467d0fcc441b3e7a60b61736a57c534afb80b3106d6abaeaa74947af2cd668f", b"() -> U8"),
    ):
        _, body, _, _, _ = rewrite_fixture(SOURCE_REWRITES[name])
        leaf = artifact["exports"][f"{COMPILER}.{name}"]
        arch, os_name = ('b"x86_64"', 'b"linux"') if mode == 4 else ('b""', 'b""')
        active_guard = ""
        if mode == 3 and active_mode_three_links is not None:
            assert len(active_mode_three_links) == len(links) == 128 and active_mode_three_links != links
            active_guard = f"""
    let selected_links = &{list(active_mode_three_links)};
    assert!(project(&frame(&fields), imp, contract, sig, 3, selected_links).unwrap().is_empty());
"""
        routes.append(f"""
    let imp = &{list(implementation)};
    let sig = &{list(signature)};
    let body = &{list(body)};
    let links = &{list(links)};
    let contract = b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509";
    let fields = [imp.as_slice(), body, contract, sig, {arch}, {os_name}, sig, &{list(subject)}];
    let exact = project(&frame(&fields), imp, contract, sig, {mode}, links).unwrap();
    assert!(!exact.is_empty());
    assert_eq!(exact, llmlang_native::{leaf}(body).unwrap());
    assert!(project(&frame(&fields), imp, contract, sig, {mode}, &links[..63]).unwrap().is_empty());
    {active_guard}
""")
    function = r"""
fn frame(fields: &[&[u8]]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in fields {
        bytes.extend_from_slice(&(field.len() as u32).to_le_bytes());
        bytes.extend_from_slice(field);
    }
    bytes
}
fn main() {
    let implementation = IMPLEMENTATION;
    let contract = CONTRACT;
    let signature = SIGNATURE;
    let source = SOURCE;
    let expected: &[u8] = &EXPECTED;
    let fields = [implementation.as_slice(), source, &contract, &signature, b"", b"", &signature,
        SUBJECT];
    let full = frame(&fields);
    let project = llmlang_native::PROJECT;
    let observed = project(&full, &implementation, &contract, &signature, 0, b"").unwrap();
    assert_eq!(observed, expected);
    for end in 0..full.len() {
        assert!(project(&full[..end], &implementation, &contract, &signature, 0, b"").unwrap().is_empty());
    }
    assert!(project(&full, &contract, &contract, &signature, 0, b"").unwrap().is_empty());
    assert!(project(&full, &implementation, &contract, &signature, 4, b"").unwrap().is_empty());
    let mut with_tail = full.clone();
    with_tail.push(0);
    assert!(project(&with_tail, &implementation, &contract, &signature, 0, b"").unwrap().is_empty());
    for slot in [0, 2, 3, 6] {
        let mut corrupted = fields;
        corrupted[slot] = &[b'g'; 64];
        assert!(project(&frame(&corrupted), &implementation, &contract, &signature, 0, b"").unwrap().is_empty());
    }
    ROUTES
}
"""
    replacements = {
        "PROJECT": symbol, "EXPECTED": str(list(CAPACITY_LSX)), "ROUTES": "\n".join(routes),
        "IMPLEMENTATION": f'*b"{CAPACITY}"', "CONTRACT": f'*b"{capacity["providedContractHash"]}"',
        "SIGNATURE": f'*b"{capacity["functionSignatureHash"]}"',
        "SOURCE": f'&{list(capacity["canonicalBody"].encode())}', "SUBJECT": f'b"{capacity_signature}"',
    }
    function = re.sub(r"\b[A-Z_]+\b", lambda match: replacements.get(match[0], match[0]), function)
    run_native_witness(work, artifact, level, "projector", function)


def execute_current_renderer_guard(work, artifact, level, links):
    """Exercise the scoped current and historical guards with distinct link pairs."""
    _, body, _, _, _ = rewrite_fixture(SOURCE_REWRITES["rewrite_renderer"])
    implementation = b"bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
    contract = b"64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
    signature = b"92cc8408632a0ca1e8854bdc7a9a0fc230e49f614542ad8cd54c40e4dab9bef8"
    frame = field_bytes([implementation, body, contract, signature, b"", b"", signature,
                         b"(input: ByteSlice, helper: Bool, callee_arity: U8) -> ByteVec"])
    active, archived, renderer = [artifact["exports"][f"{COMPILER}.{name}"] for name in
                                  (ACTIVE_RENDERER_PROJECTOR, "row_projector", "rewrite_renderer")]
    run_native_witness(work, artifact, level, "current-renderer-projector", f"""
fn main() {{
    let input = &{list(frame)};
    let (pin, contract, signature) = (b"{implementation.decode()}", b"{contract.decode()}", b"{signature.decode()}");
    let selected = &{list(links)};
    let archived = &{list(ARCHIVED_RENDERER_LINKS)};
    let expected = llmlang_native::{renderer}(&{list(body)}).unwrap();
    assert_eq!(expected.len(), 10698);
    let current = |pair: &[u8]| llmlang_native::{active}(input, pin, contract, signature, 3, pair).unwrap();
    assert_eq!(current(selected), expected);
    assert_eq!(llmlang_native::{archived}(input, pin, contract, signature, 3, archived).unwrap(), expected);
    assert!(llmlang_native::{archived}(input, pin, contract, signature, 3, selected).unwrap().is_empty());
    let swapped = [&selected[64..], &selected[..64]].concat();
    for pair in [archived.as_slice(), swapped.as_slice(), &selected[..127]] {{
        assert!(current(pair).is_empty());
    }}
}}
""")


def execute_projector_cluster(work, artifact, level, historical):
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"] for row in json.loads(
        (historical_package(COMPILER) / "function_signatures.json").read_bytes()
    )}
    def row_frame(row):
        pin, contract, signature = (row[k].encode() for k in ("implHash", "providedContractHash", "functionSignatureHash"))
        assert (row["arch"], row["os"]) == ("", "")
        return field_bytes([pin, row["canonicalBody"].encode(), contract, signature, b"", b"", signature,
                            signatures[row["functionSignatureHash"]].encode()])

    stride, read, span = (historical_row(pin) for pin in (FRAME_OFFSET, SIGNED_READ, FRAME_SPAN))
    contract = span["providedContractHash"]
    assert stride["providedContractHash"] == read["providedContractHash"] == contract
    assert span["canonicalBody"].count(FRAME_OFFSET) == 1
    assert span["canonicalBody"].count(SIGNED_READ) == 2
    assert span["canonicalBody"].count(contract) == 3
    links = (FRAME_OFFSET + contract + SIGNED_READ + contract).encode()
    offset_name = f"pinned_{FRAME_OFFSET}_{contract}"
    read_name = f"pinned_{SIGNED_READ}_{contract}"
    # The stride's two guards, three constants and final checked operations.
    expected_offset = bytes.fromhex(
        "4c535801 7000000000 6300000000 3c00010000 6202060000 63ffffffff "
        "7204000000 63000000ff 3c06000000 62070b0000 63ffffffff 7209000000 "
        "6300000004 6300000005 2a000c0000 2b0b0d0000"
    )
    join_source = work / f"projected_span_{level}.rs"
    project = artifact["exports"][f"{COMPILER}.row_projector"]
    run_native_witness(work, artifact, level, "projector-cluster", f"""
fn main() {{
    let contract = &{list(contract.encode())};
    let offset = &{list(row_frame(stride))};
    let stride = &{list(FRAME_OFFSET.encode())};
    let stride_signature = &{list(stride["functionSignatureHash"].encode())};
    let expected = &{list(expected_offset)};
    let active = |row: &[u8], pin: &[u8], signature: &[u8], mode, links: &[u8]| {{
        llmlang_native::{project}(row, pin, contract, signature, mode, links).unwrap()
    }};
    let archived = |row: &[u8], pin: &[u8], signature: &[u8], mode, links: &[u8]| {{
        llmlang_historical::project_row(row, pin, contract, signature, mode, links)
    }};
    assert_eq!(archived(offset, stride, stride_signature, 0, b""), *expected);
    assert_eq!(active(offset, stride, stride_signature, 0, b""), *expected);
    assert!(active(&offset[..offset.len() - 1], stride, stride_signature, 0, b"").is_empty());

    let source = &{list(row_frame(span))};
    let span = &{list(FRAME_SPAN.encode())};
    let span_signature = &{list(span["functionSignatureHash"].encode())};
    let links = &{list(links)};
    let new = active(source, span, span_signature, 1, links);
    assert!(!new.is_empty());
    assert_eq!(archived(source, span, span_signature, 1, links), new);
    for index in [0, 64, 128, 192] {{
        let mut wrong = *links;
        wrong[index] = if wrong[index] == b'0' {{ b'1' }} else {{ b'0' }};
        assert!(archived(source, span, span_signature, 1, &wrong).is_empty());
        assert!(active(source, span, span_signature, 1, &wrong).is_empty());
    }}
    assert!(active(source, stride, span_signature, 1, links).is_empty());
    std::fs::write({json.dumps(str(join_source))}, new).unwrap();
}}
""", historical=historical)
    # Execute the actual generated span body with the two archived providers
    # named by its shipped source. They are payload pins, not active imports.
    run_native_witness(work, artifact, level, "projected-span", join_source.read_text() + f"""
fn {offset_name}(index: i32) -> Option<i32> {{ llmlang_historical::frame_offset(index) }}
fn {read_name}(input: &[u8], offset: i32) -> Option<i32> {{ Some(llmlang_historical::signed_read(input, offset)) }}
fn main() {{
    let bytes = [0; 1285];
    for count in 1..=256 {{
        let expected_end = 4 + 5 * count as usize;
        for length in [0, expected_end - 1, expected_end, expected_end + 1] {{
            let expected = i32::from(length == expected_end);
            assert_eq!(scalar(&bytes[..length], count), Some(expected));
        }}
    }}
    for count in [i32::MIN, -1, 0, 257, i32::MAX] {{
        assert_eq!(scalar(&bytes, count), Some(0));
    }}
}}
""", historical=historical)
    print(f"Exact offset and span ran through both projectors at O{level}, 1029 linked span cases", flush=True)


def execute_read_size_boundary(work, artifact, level, historical, signed_row):
    original = historical_row(SIGNED_READ)
    assert original["functionSignatureHash"] == signed_row["functionSignatureHash"]
    assert original["providedContractHash"] == signed_row["providedContractHash"]
    signature = b"(input: ByteSlice, offset: I32) -> I32"
    contract = original["providedContractHash"].encode()
    signature_hash = original["functionSignatureHash"].encode()
    old_impl, active_impl = (row["implHash"].encode() for row in (original, signed_row))
    old_source, active_source = (row["canonicalBody"].encode() for row in (original, signed_row))
    assert b"as Usize" in old_source and b"as USize" in active_source
    project = artifact["exports"][f"{COMPILER}.row_projector"]
    emit_read = artifact["exports"][f"{COMPILER}.emit_read"]
    run_native_witness(work, artifact, level, "read-size", READ_GRAMMAR_ORACLE + f"""
fn frame(implementation: &[u8], body: &[u8], contract: &[u8], signature_hash: &[u8]) -> Vec<u8> {{
    let fields = [implementation, body, contract, signature_hash, b"", b"", signature_hash, &{list(signature)}];
    let mut framed = Vec::new();
    for field in fields {{
        framed.extend_from_slice(&(field.len() as u32).to_le_bytes());
        framed.extend_from_slice(field);
    }}
    framed
}}
fn main() {{
    let old = &{list(old_source)};
    let active = &{list(active_source)};
    let old_impl = &{list(old_impl)};
    let active_impl = &{list(active_impl)};
    let contract = &{list(contract)};
    let signature_hash = &{list(signature_hash)};
    let expected = lsr(-1);
    let historical_emit = llmlang_historical::emit_read;
    let unified_emit = |source: &[u8]| llmlang_native::{emit_read}(source).unwrap();
    assert_eq!(historical_emit(old), expected);
    assert_eq!(unified_emit(active), expected);
    assert!(historical_emit(active).is_empty());
    assert!(unified_emit(old).is_empty());

    // Grammar-only samples go to the emitters without claiming a published row
    // identity for a body with a different fallback.
    for number in READ_FALLBACKS {{
        let fallback = number.to_string();
        let old = input(&fallback, &fallback, "Usize");
        let current = input(&fallback, &fallback, "USize");
        let expected = lsr(number);
        assert_eq!(historical_emit(old.as_bytes()), expected);
        assert_eq!(unified_emit(current.as_bytes()), expected);
        assert!(historical_emit(current.as_bytes()).is_empty());
        assert!(unified_emit(old.as_bytes()).is_empty());
        for spelling in ["usize", "Isize", "ISize", "IWord", "UWord"] {{
            let wrong = input(&fallback, &fallback, spelling);
            assert!(historical_emit(wrong.as_bytes()).is_empty());
            assert!(unified_emit(wrong.as_bytes()).is_empty());
        }}
    }}

    let original = frame(old_impl, old, contract, signature_hash);
    let current = frame(active_impl, active, contract, signature_hash);
    let historical = llmlang_historical::row_projector;
    let unified = |row: &[u8], implementation: &[u8], contract: &[u8]| {{
        llmlang_native::{project}(row, implementation, contract, signature_hash, 0, b"").unwrap()
    }};
    assert_eq!(historical(&original, old_impl, contract, signature_hash), expected);
    assert_eq!(unified(&current, active_impl, contract), expected);
    assert!(historical(&frame(old_impl, active, contract, signature_hash), old_impl, contract, signature_hash).is_empty());
    assert!(unified(&frame(active_impl, old, contract, signature_hash), active_impl, contract).is_empty());
    assert!(historical(&original[..original.len() - 1], old_impl, contract, signature_hash).is_empty());
    assert!(unified(&current[..current.len() - 1], active_impl, contract).is_empty());
    assert!(unified(&current, old_impl, contract).is_empty());
    assert!(unified(&current, active_impl, old_impl).is_empty());
}}
""", historical=historical)
    print(f"Seven fallback encodings and the exact projector passed at O{level}", flush=True)


def execute_signed_reads(work, artifact, level, historical):
    read = artifact["exports"][f"{SIZE_READER}.read"]
    run_native_witness(work, artifact, level, "signed-read", f"""
fn main() {{
    let compare = |bytes: &[u8], offset: i32, expected: i32| {{
        assert_eq!(llmlang_historical::signed_read(bytes, offset), expected);
        assert_eq!(llmlang_native::{read}(bytes, offset).unwrap(), expected);
    }};
    for byte in 0..=255u8 {{
        compare(&[byte], 0, i32::from(byte));
    }}
    let bytes = [0u8, 127, 128, 255];
    for (offset, byte) in bytes.iter().enumerate() {{
        compare(&bytes, offset as i32, i32::from(*byte));
    }}
    for offset in [i32::MIN, -1, 4, 5, i32::MAX] {{
        compare(&bytes, offset, -1);
    }}
    for offset in [-1, 0, 1] {{
        compare(&[], offset, -1);
    }}
}}
""", historical=historical)
    print(f"268 exact signed-reader observations passed at O{level}", flush=True)


def run_native_witness(work, artifact, level, name, program, *, historical=None, expected_error=None):
    source = work / f"{name}_{level}.rs"
    source.write_text(program, encoding="utf-8")
    executable = source.with_suffix("")
    externs = ["--extern", f"llmlang_native={artifact['artifact']}"]
    if historical is not None:
        externs += ["--extern", f"llmlang_historical={historical}"]
    compilation = subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
        str(source), *externs, "-o", str(executable),
    ], capture_output=True, timeout=60)
    if expected_error is not None:
        assert compilation.returncode != 0 and expected_error in compilation.stderr.decode(), compilation.stderr.decode()
        return
    assert compilation.returncode == 0, compilation.stderr.decode()
    subprocess.run([executable], check=True, timeout=15)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--stage0", type=Path)
    parser.add_argument("--size-boundary", type=Path, help="reader evidence from shipped_reader_size_spelling_boundary")
    args = parser.parse_args()
    if args.size_boundary and not args.stage0:
        parser.error("--size-boundary requires --stage0")
    with TemporaryDirectory(prefix="llmlang-generic-vector-append-") as directory:
        stage0 = args.stage0.resolve(strict=True) if args.stage0 else None
        boundary = json.loads(args.size_boundary.read_bytes()) if args.size_boundary else None
        exercise(args.server.resolve(strict=True), Path(directory), stage0, boundary)
