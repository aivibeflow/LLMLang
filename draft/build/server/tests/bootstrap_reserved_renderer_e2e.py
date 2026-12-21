"""Exercise the actual reserved renderer source and proof gates through cold MCP."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from bootstrap_current_frame_preflight_e2e import (
    COMPILER, EMPTY, RENDERER, TARGET, VALIDATOR, archived_source,
    expect_refusal, retain_interfaces, retain_types, stock_launcher,
)
from bootstrap_first_block_validator_leaves_e2e import STDLIB, restore
from bootstrap_ordinary_validator_boundary_e2e import refuse_edit
from mcp_e2e import local
from unified_duplicates_e2e import session
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import apply

SIGNATURE = ('(input: ByteSlice, helper: Bool, callee_arity: U8, output: Allocation<U8>)'
             ' -> {"result":["Allocation<U8>","U8"]}')
CAPACITY_CHECK = "if allocation::capacity(&output) - allocation::len(&output) < 164931 { return Err(2_u8); }"
PROVIDERS = ("stdlib.to_vec", "stdlib.extend_from_slice", "stdlib.append_bytes")
TOKEN = re.compile(r'''b?"(?:[^"\\]|\\.)*"|b?'(?:[^'\\]|\\.)*'|[()]''', re.S)


def candidate(guarded):
    """Restate the test input independently of the Rust inverse projection."""
    def checked(operand):
        return f"if !stdlib::append_bytes(&mut output, {operand}) {{ return Err(2_u8); }}"

    assert guarded.count("let mut output: Vec<u8> = stdlib::to_vec(header);") == 1
    source = guarded.replace("let mut output: Vec<u8> = stdlib::to_vec(header);", checked("header"))
    assert source.count('return stdlib::to_vec(b"")') == 6
    source = source.replace('return stdlib::to_vec(b"")', "return Err(1_u8)")
    assert source.endswith("\n    output\n}")
    source = source.removesuffix("\n    output\n}") + "\n    Ok(output)\n}"
    append = "stdlib::extend_from_slice(output, "
    start = 0
    pieces = []
    calls = 0
    while (position := source.find(append, start)) >= 0:
        operand = position + len(append)
        depth = 1
        for token in TOKEN.finditer(source, operand):
            depth += (token[0] == "(") - (token[0] == ")")
            if depth == 0:
                break
        assert depth == 0 and source[token.end()] == ";"
        pieces.extend((source[start:position], checked(source[operand:token.start()])))
        start = token.end() + 1
        calls += 1
    assert calls == 96 and source.startswith("{\n")
    pieces.append(source[start:])
    return "{\n    " + CAPACITY_CHECK + "\n" + "".join(pieces)[2:]


def retain(client, workspace, tables):
    edits, interfaces = [], {}
    for index, name in enumerate(PROVIDERS):
        row, = (row for row in tables["interfaces"].values() if row["name"] == name)
        interfaces[name] = row
        contract = row["publicContractHash"]
        rules = [{"kind": rule["kind"], "predicate": rule["predicate"]["expression"]}
                 for rule in tables["contract_rules"].values() if rule["contractHash"] == contract]
        signature = tables["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
        edits.extend([
            {"op": "put_contract", "id": f"contract_{index}", "rules": rules},
            {"op": "put_interface", "id": f"provider_{index}", "name": name,
             "signature": signature, "public_contract": local(f"contract_{index}")},
        ])
    return apply(client, workspace, "exact-reserved-renderer-providers", edits), interfaces


def frame_candidate():
    source = archived_source()
    source, count = re.subn(rf'\bcall\s*\(\s*"{VALIDATOR}"\s*,\s*"{EMPTY}"\s*,',
                            f"{COMPILER}::validator(", source)
    assert count == 3

    def continuation(size, sites):
        statements = [
            f"let reservation: Option<Allocation<U8>> = allocation::try_values({size});",
            "let destination = match reservation { Some(owner) => owner, None => return 2 };",
        ]
        for operands in sites:
            statements.append(
                f"let destination = match {COMPILER}::render_reserved({operands}, destination)"
                " { Ok(owner) => owner, Err(error) => return error, };"
            )
        return "\n".join([*statements, "allocation::into_values(destination)"])

    source, paired = re.subn(r'let mut module\s*=.*?;\s*module(?=\s*\}\s*else\s*\{)',
                            lambda _: continuation(329_862, ("helper_body, true, no_callee",
                                                             "caller_body, false, callee_arity")),
                            source, flags=re.S)
    source, single = re.subn(rf'call\s*\(\s*"{RENDERER}"\s*,\s*"{EMPTY}"\s*,\s*bytes\s*,\s*false\s*,\s*no_callee\s*\)',
                             lambda _: continuation(164_931, ("bytes, false, no_callee",)), source)
    assert (paired, single) == (1, 1)
    return source


def check_frame_and_launcher(client, workspace, tables, owner):
    workspace, _ = retain_types(client, workspace, tables)
    workspace, _, write = retain_interfaces(client, workspace, tables)
    workspace = apply(client, workspace, "retained-frame-write", [write])
    frame = frame_candidate()
    report = expect_refusal(
        client, workspace, "frame-with-reserved-renderer", frame,
        "requires verified resource transfer, cleanup and validator/renderer providers",
        functions=owner["functions"],
    )
    dispatch = report["dispatch"]["reserved_storage"]
    assert dispatch["status"] == "CHECKED_CALLER_SOURCE"
    assert (dispatch["single_reservation_bytes"], dispatch["paired_reservation_bytes"]) == (164_931, 329_862)
    assert dispatch["renderer"] == f"{COMPILER}.render_reserved"
    assert dispatch["renderer_error"] == "forwarded before conversion or output"
    assert report["provider_evidence"]["status"] == "CHECKED_CONDITIONAL"
    assert report["ownership"]["status"] == "CHECKED_CONDITIONAL"
    for label, original, replacement in (
        ("short-pair", "try_values(329862)", "try_values(164931)"),
        ("lost-renderer-error", "Err(error) => return error", "Err(error) => return 0"),
    ):
        mutated = frame.replace(original, replacement, 1)
        assert mutated != frame
        assert expect_refusal(client, workspace, label, mutated,
                              "reserved frame must preserve capacities, ordered owner moves and both failure outcomes",
                              functions=owner["functions"]) is None
    _, signature, launcher = stock_launcher()
    refuse_edit(client, workspace, "launcher-still-needs-ordinary-frame", [{
        "op": "put_function", "id": "main", "signature": signature, "canonical_body": launcher,
        "provided_contract": EMPTY, **TARGET,
    }], "missing exact unified Linux binding")


def replay(client, root, receipt, source):
    assert client.call("inspect_spg", {})["packages"] == []
    restore(client, root, receipt)
    owner = package_tables(client, COMPILER)
    tables = package_tables(client, "stdlib")
    workspace, interfaces = retain(client, open_workspace(client, COMPILER), tables)
    edit = {"op": "put_function", "id": "render_reserved", "signature": SIGNATURE,
            "canonical_body": source, "provided_contract": EMPTY, **TARGET}
    binding = [
        {"op": "put_interface", "id": "renderer_api", "name": f"{COMPILER}.render_reserved",
         "signature": SIGNATURE, "public_contract": EMPTY},
        {"op": "bind", "interface": local("renderer_api"), "implementation": local("render_reserved"),
         "expected_implementation": None, **TARGET},
    ]
    refusal = refuse_edit(client, workspace, "reserved-renderer", [edit, *binding],
                          "reserved renderer requires checked ordinary emission")
    report = refusal["verification"]["reserved_renderer"]
    assert report["status"] == "REQUIRES_ORDINARY_EMISSION"
    evidence = report["source_evidence"]
    assert evidence["status"] == "CHECKED_SOURCE_CAPACITY", evidence
    assert evidence["body_hash"] == report["body_hash"]
    assert evidence["required_spare_bytes"] == 164_931
    assert evidence["paired_reservation_bytes_from_empty"] == 329_862
    assert evidence["terminator_bytes"] == 0
    assert evidence["errors"] == {"invalid_frame": 1, "insufficient_capacity": 2}
    paths = evidence["append_query_paths"]
    assert len(paths) == len(set(paths)) == 97
    lengths = evidence["reference_lengths"]
    appended = sum(site["maximum_executions"] * site["maximum_slice_bytes"]
                   for site in lengths["append_contributions"])
    assert appended + lengths["initial_clone_maximum_bytes"] == 164_931
    append = evidence["append"]
    selected = interfaces["stdlib.append_bytes"]
    assert append["reference"]["required_interface_hash"] == selected["interfaceHash"]
    assert append["reference"]["required_contract_hash"] == selected["publicContractHash"]
    assert append["binding"]["interface"]["version_hash"] == STDLIB
    assert any(row["interfaceHash"] == selected["interfaceHash"] and row["implHash"] == append["implementation"]
               for row in tables["bindings"].values())
    checks = append["proof"]["implementation_proof"]["checks"]
    assert {check["kind"] for check in checks} == {"body_conformance", "public_refinement"}
    assert all(check["status"] == "VERIFIED" and check["implementation_hash"] == append["implementation"]
               for check in checks)

    for label, original, replacement, diagnostic in (
        ("smaller-capacity", "< 164931", "< 164930", "expected the reserved renderer capacity check"),
        ("changed-owner", "append_bytes(&mut output", "append_bytes(&mut input", "unsupported expression in frame renderer"),
        ("allocating-provider", "stdlib::append_bytes", "stdlib::extend_from_slice", "unsupported expression in frame renderer"),
        ("ignored-append-error", "if !stdlib::append_bytes(&mut output, header) { return Err(2_u8); }",
         "stdlib::append_bytes(&mut output, header);", "missing requirement stdlib.append_bytes"),
        ("partial-success", "return Err(1_u8);", "return Ok(output);", "invalid qualified call"),
        ("changed-byte", 'b"    let "', 'b"    lex "', "differs from the exact guarded control"),
    ):
        mutated = source.replace(original, replacement, 1)
        assert mutated != source
        refuse_edit(client, workspace, label, [{**edit, "canonical_body": mutated}], diagnostic)
    check_frame_and_launcher(client, workspace, tables, owner)
    assert package_tables(client, COMPILER) == owner
    return {"body_hash": report["body_hash"], "implementation": report["implementation_hash"],
            "proof": evidence["query_hash"], "append": append["implementation"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("first_block", type=Path)
    parser.add_argument("guarded_source", type=Path, help="named source exported by the guarded renderer test")
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    source = candidate(args.guarded_source.read_text())
    root = args.first_block.resolve(strict=True)
    receipt = json.loads((root / "replay.json").read_text())
    with TemporaryDirectory(prefix="reserved-renderer-") as directory:
        def check(backend):
            with session(args.server.resolve(strict=True), Path(directory) / backend, backend,
                         shutdown_timeout=60) as client:
                result = replay(client, root, receipt, source)
            return backend, result

        with ThreadPoolExecutor(max_workers=2) as pool:
            results = dict(pool.map(check, ("file", "sqlite")))
        assert results["file"] == results["sqlite"], results
        print(json.dumps(results, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
