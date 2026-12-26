"""Replay the current projector publications and bounded stock-launcher proposal."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from bootstrap_current_cold_boundary_e2e import call_projection_cases
from bootstrap_current_frame_preflight_e2e import COMPILER, EMPTY, TARGET, stock_launcher
from bootstrap_first_block_validator_leaves_e2e import restore
from bootstrap_ordinary_validator_boundary_e2e import refuse_edit
from bootstrap_stock_launcher_e2e import operations as launcher
from unified_bootstrap_binary_e2e import (
    BINARY, CALLER, CALLER_SIGNATURE, OPERATOR, ORIGINAL, PROJECT_CALL, PROJECTOR_SIGNATURE,
    QUOTED, projector_witness,
)
from unified_bootstrap_guard_projector_e2e import DISPATCH, REWRITE, current_spelling
from unified_bootstrap_token_e2e import GUARD
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_first_block_e2e import COMMAND_ROWS, open_workspace, package_tables
from unified_framing_vector_e2e import PLAIN, source
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import FIELD, LINK_EMITTERS, OFFSET, PREFIX, PROJECTOR, READ, SOURCE_REWRITES

HELPER = "71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0"
PROJECTORS = {
    "command_dispatch": COMMAND_ROWS["command_dispatch"], "guard_dispatch": DISPATCH,
    "row_projector": PROJECTOR, "rewrite_prefix": PREFIX, "project_helper": HELPER,
    "project_call": PROJECT_CALL,
}
REFERENCES = {
    **COMMAND_ROWS, **LINK_EMITTERS, **SOURCE_REWRITES,
    "field_end": FIELD, "operand_guard": GUARD, "guard_rewrite": REWRITE, "emit_offset": OFFSET,
    "emit_read": READ, "scan": ORIGINAL, "operator": OPERATOR, "binary": BINARY, "quoted_pin": QUOTED,
}
DEPENDENCIES = re.compile(r'(?<=call\(")[a-f0-9]{64}(?=",)')


def selected(tables, name):
    interface, = (key for key, row in tables["interfaces"].items() if row["name"] == f"{COMPILER}.{name}")
    binding, = (row for row in tables["bindings"].values() if row["interfaceHash"] == interface)
    return binding["implHash"]


def named_body(pin, references):
    row, signature, body = source(COMPILER, pin)
    return row, current_spelling(signature), DEPENDENCIES.sub(lambda m: references[m[0]], current_spelling(body))


def function(name, signature, body, *, target=None):
    definition, interface, binding = public_function(COMPILER, name, signature, body)
    scope = target or {}
    return [{**definition, **scope}, interface, {**binding, **scope}]


def author(client, *, renderer_links=None):
    original = package_tables(client, COMPILER)
    references = {old: selected(original, name) for name, old in REFERENCES.items()}
    workspace = open_workspace(client, COMPILER)
    retained = {}
    edits = [PLAIN]
    for name in ("command_dispatch", "guard_dispatch", "row_projector", "rewrite_prefix"):
        _, signature, body = named_body(PROJECTORS[name], references)
        if name == "row_projector" and renderer_links is not None:
            from unified_stdlib_vector_e2e import current_renderer_source
            body = current_renderer_source(body, renderer_links)
        retained[name] = selected(original, name)
        edits.append(function(name, signature, body, target=TARGET)[0])
    _, _, body = named_body(CALLER, references)
    writer = apply(client, workspace, "recover-named-command-subjects", [
        *edits, *function("call_operands", CALLER_SIGNATURE, body),
    ])
    assert all(writer["identities"][name] == pin for name, pin in retained.items())
    references[CALLER] = writer["identities"]["call_operands"]
    _, _, body = named_body(PROJECT_CALL, references)
    staged = apply(client, writer, "publish-exact-call-projector", [
        PLAIN, *function("project_call", PROJECTOR_SIGNATURE, body, target=TARGET),
    ])
    verify(client, staged)
    publication = publish(client, staged)
    tables = package_tables(client, COMPILER)
    retained["project_call"] = staged["identities"]["project_call"]
    rows = {}
    for name, pin in retained.items():
        row = tables["functions"][pin]
        assert pin == selected(tables, name) and pin != PROJECTORS[name]
        assert row["canonicalTextVersion"] == 1
        archived, _, _ = source(COMPILER, PROJECTORS[name])
        for field in ("functionSignatureHash", "providedContractHash"):
            assert row[field] == archived[field]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert pin == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"], **TARGET,
        })
        rows[name] = row
    expected = {references[old] for old in (FIELD, BINARY, CALLER)}
    edges = {edge["calleeImplHash"] for edge in tables["verification_obligations"].values()
             if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == retained["project_call"]}
    assert expected <= edges
    return publication, rows


def bounded_launcher(source):
    for name, pin in PROJECTORS.items():
        pattern = rf'\bcall\s*\(\s*"{pin}"\s*,\s*"{EMPTY}"\s*,\s*'
        source, count = re.subn(pattern, f"{COMPILER}::{name}(", source)
        assert count == (2 if name == "row_projector" else 1)
    source, count = re.subn(r'let mut links = stdlib::to_vec\(b""\);',
                            'let mut links = [0_u8; 512]; let mut written: USize = 0;', source)
    assert count == 1
    old = "stdlib::extend_from_slice(links, pin);"
    assert source.count(old) == 1
    source = source.replace(old, """
        let mut offset: USize = 0;
        while offset < 64 {
            links[written + offset] = pin[offset];
            offset += 1;
        }
        written += 64;
    """).replace("&links[..]", "&links[..written]")
    source, count = re.subn(rf"{COMPILER}::project_helper\([^)]*\)", lambda m:
                           f"match {m[0]} {{ Ok(owner) => allocation::into_values(owner), "
                           "Err(status) => return status as I32, }", source)
    assert count == 1
    return source


def check_helper_boundary(client, opened):
    _, signature, _ = source(COMPILER, HELPER)
    assert signature == "(frame: ByteSlice, implementation: ByteSlice, contract: ByteSlice) -> ByteVec"
    # Preserve the old validator, scalar rendering and prefix semantics. The
    # current caller must distinguish a malformed frame from reserve failure.
    signature = signature.replace("-> ByteVec", '-> {"result":["Allocation<U8>","U8"]}')
    candidate = '''
{
    let no_callee = 255_u8;
    if !bootstrap_rust_compiller::validator(frame, no_callee) {
        return Err(1_u8);
    }
    let reservation: Option<Allocation<U8>> = allocation::try_values(164931);
    let destination = match reservation { Some(owner) => owner, None => return Err(2_u8) };
    let rendered = match bootstrap_rust_compiller::render_reserved(frame, false, no_callee, destination) {
        Ok(owner) => owner, Err(status) => return Err(status),
    };
    let source = allocation::into_values(rendered);
    let prefix = b"pub fn scalar";
    let width = slice::len(prefix);
    if slice::len(&source[..]) <= width || &source[..width] != prefix {
        return Err(1_u8);
    }
    let suffix = &source[width..];
    let limit: USize = 9223372036854775807;
    let mut needed: USize = 11;
    if slice::len(implementation) > limit - needed { return Err(2_u8); }
    needed += slice::len(implementation);
    if slice::len(contract) > limit - needed { return Err(2_u8); }
    needed += slice::len(contract);
    if slice::len(suffix) > limit - needed { return Err(2_u8); }
    needed += slice::len(suffix);
    let reservation: Option<Allocation<U8>> = allocation::try_values(needed);
    let mut output = match reservation { Some(owner) => owner, None => return Err(2_u8) };
    if !stdlib::append_bytes(&mut output, b"fn pinned_") { return Err(2_u8); }
    if !stdlib::append_bytes(&mut output, implementation) { return Err(2_u8); }
    if !stdlib::append_bytes(&mut output, b"_") { return Err(2_u8); }
    if !stdlib::append_bytes(&mut output, contract) { return Err(2_u8); }
    if !stdlib::append_bytes(&mut output, suffix) { return Err(2_u8); }
    Ok(output)
}
'''
    refused = refuse_edit(client, opened, "owned-project-helper", [
        PLAIN, *function("project_helper", signature, candidate, target=TARGET),
    ], "unsupported structural Result payload")
    assert refused["code"] == "ValidationFailed"


def check_main(client, rows):
    opened = open_workspace(client, COMPILER)
    check_helper_boundary(client, opened)
    _, signature, stock = stock_launcher()
    source = bounded_launcher(stock)
    controls = (
        ("short-link-store", "[0_u8; 512]", "[0_u8; 511]"),
        ("copy-past-pin", "offset < 64", "offset <= 64"),
        ("expose-unwritten-links", "&links[..written]", "&links[..]"),
        ("lost-helper-error", "Err(status) => return status as I32", "Err(status) => return 0"),
        ("unwidened-helper-error", "Err(status) => return status as I32", "Err(status) => return status"),
        ("substituted-projector", f"{COMPILER}::project_call", f"{COMPILER}::rewrite_prefix"),
    )
    for name, before, after in controls:
        assert before in source
        refuse_edit(client, opened, name, launcher(signature, source.replace(before, after, 1)),
                    "changed ordered command dispatch, ownership or exits")
    stale = refuse_edit(client, opened, "stale-projector-binding", [{
        "op": "unbind", "name": f"{COMPILER}.project_call", "expected_implementation": PROJECT_CALL, **TARGET,
    }], "export binding: expected")
    assert stale["code"] == "Conflict" and rows["project_call"]["implHash"] in stale["message"]
    refused = refuse_edit(client, opened, "bounded-stock-main", launcher(signature, source),
                          "compiler launcher requires verified command continuation and run_frame")
    command = refused["verification"]["compiler_launcher_receive"]["command_continuation"]
    assert command["frame_publication"]["status"] == "CHECKED_LINKED_RUST"
    assert command["link_storage"]["status"] == "CHECKED_BOUNDED_SOURCE"
    assert command["link_storage"]["capacity"] == max(mode["link_bytes_on_success"] for mode in command["modes"]) == 512
    assert command["vector_providers"] == []
    assert command["file_scope"]["helper_error"] == ["input"]
    for row in command["projectors"]:
        short = row["name"].split(".")[-1]
        if short == "project_helper":
            assert row["status"] == "UNRESOLVED"
        else:
            assert row["status"] == "CHECKED_NAMED_PUBLICATION", row
            assert row["implementation_hash"] == rows[short]["implHash"]
    assert command["first_unresolved_command_path"] == {
        "obligation": "exact ordinary projector publication", "provider": f"{COMPILER}.project_helper",
    }
    return command["query_hash"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("first_block", type=Path)
    parser.add_argument("frame_capture", type=Path)
    parser.add_argument("--capture-dir", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    server, catalog, capture = (path.resolve(strict=True) for path in
                                (args.server, args.first_block, args.frame_capture))
    captured = json.loads((capture / "frame.json").read_text())
    base = json.loads((catalog / "replay.json").read_text())
    with TemporaryDirectory(prefix="stock-launcher-closure-") as directory:
        work = Path(directory)
        with session(server, work / "author", shutdown_timeout=60) as client:
            restore(client, catalog, base, owner=(capture / "archive" / "checkout" / COMPILER,
                                                  captured["publication"]))
            publication, rows = author(client)
            capture_dir = args.capture_dir or work / "publication"
            archive = clean_git_package(capture_dir / "archive", publication)
            (capture_dir / "receipt.json").write_text(json.dumps({
                "publication": publication, "projectors": rows,
            }, sort_keys=True))
        print(f"Published {publication['version_hash']} with project_call {rows['project_call']['implHash']}", flush=True)

        cases = work / "projector-cases.bin"
        cases.write_bytes(b"".join(len(field).to_bytes(4, "little") + field
                                   for _, data, expected in call_projection_cases()
                                   for field in (data, expected)))

        def replay(backend):
            with session(server, work / backend, backend, shutdown_timeout=60) as client:
                assert client.call("inspect_spg", {})["packages"] == []
                restore(client, catalog, base, owner=(archive, publication))
                actual = package_tables(client, COMPILER)
                assert all(actual["functions"][row["implHash"]] == row for row in rows.values())
                query = check_main(client, rows)
                hashes = []
                for level in (0, 3):
                    built = client.call("build_package", {
                        "package_name": COMPILER, "target": "linux-x86_64", "optimize": level == 3,
                        "expected_version_hash": publication["version_hash"], "expected_imports": publication["imports"],
                    })
                    assert f"{COMPILER}.main" not in built["exports"]
                    hashes.append(built["build_inputs"]["generated_source_sha256"])
                    projector_witness(work, built, level, backend, cases)
            print(f"{backend}: bounded stock-main refusal and native projector at O0/O3", flush=True)
            return query, hashes

        with ThreadPoolExecutor(max_workers=2) as pool:
            file, sqlite = pool.map(replay, ("file", "sqlite"))
        assert file == sqlite
        print(json.dumps({"publication": publication["version_hash"], "query": file[0],
                          "projectors": {name: row["implHash"] for name, row in rows.items()}}, sort_keys=True))


if __name__ == "__main__":
    main()
