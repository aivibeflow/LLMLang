"""Publish the reserved renderer through MCP and exercise its cold Linux exports."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import re
import shutil
import struct
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from bootstrap_current_frame_preflight_e2e import (
    COMPILER, EMPTY, RENDERER, TARGET, VALIDATOR, archived_source,
    expect_refusal, retain_interfaces, retain_types, stock_launcher,
)
from bootstrap_first_block_validator_leaves_e2e import STDLIB, restore
from bootstrap_current_launcher_receive_e2e import COMPILER_VERSION
from bootstrap_fallible_output_e2e import SIGNATURE as RESERVE, SOURCE as RESERVE_SOURCE
from bootstrap_guarded_renderer_cases import explicit_cases
from bootstrap_ordinary_validator_boundary_e2e import author as author_validator, refuse_edit
from bootstrap_renderer_reference import cases as reference_cases, render
from mcp_e2e import local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

SIGNATURE = ('(input: ByteSlice, helper: Bool, callee_arity: U8, output: Allocation<U8>)'
             ' -> {"result":["Allocation<U8>","U8"]}')
CAPACITY_CHECK = "if allocation::capacity(&output) - allocation::len(&output) < 164931 { return Err(2_u8); }"
CONVERT = "(owner: Allocation<U8>) -> ByteVec"
CONVERT_SOURCE = "{ allocation::into_values(owner) }"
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


def retain(client, workspace, tables, providers=PROVIDERS, *, change_bounded_contract=False):
    edits, interfaces = [], {}
    for index, name in enumerate(providers):
        row, = (row for row in tables["interfaces"].values() if row["name"] == name)
        interfaces[name] = row
        contract = row["publicContractHash"]
        rules = [{"kind": rule["kind"], "predicate": rule["predicate"]["expression"]}
                 for rule in tables["contract_rules"].values() if rule["contractHash"] == contract]
        if name == "stdlib.append_bytes" and change_bounded_contract:
            rules = [{"kind": "ensures", "predicate": "true"}]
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


def check_frame_file_paths(ownership):
    paths = {(path["terminal"], path["status"]): path for path in ownership["paths"]}
    expected = {
        ("stdin_failure", 2): [],
        ("write_success", 0): ["output", "input"],
        ("write_error", 2): ["output", "input"],
    }
    for status, names in (
        (1, ("read_full", "paired_header_refusal", "paired_window_refusal", "paired_tag_refusal",
             "paired_helper_refusal", "paired_caller_refusal", "single_validator_refusal", "empty_output")),
        (2, ("read_error", "stdout_failure", "single_reservation_denial", "paired_reservation_denial")),
    ):
        expected.update({(name, status): ["input"] for name in names})
    for site in ("single", "paired_helper", "paired_caller"):
        for status in (1, 2):
            expected[(f"{site}_renderer_failure", status)] = ["input"]
    assert len(paths) == len(ownership["paths"]) == 21
    assert {case: path["observed"]["release_attempts"] for case, path in paths.items()} == expected
    return paths


def check_frame_rejections(client, workspace, owner, frame):
    dispatch_refusal = "reserved frame must preserve capacities, ordered owner moves and both failure outcomes"
    for label, original, replacement, refusal in (
        ("short-pair", "try_values(329862)", "try_values(164931)", dispatch_refusal),
        ("lost-renderer-error", "Err(error) => return error", "Err(error) => return 0", dispatch_refusal),
        ("stdout-on-denial", "None => return 2",
         "None => { let _ = stdlib::io::stdout(); return 2; }", dispatch_refusal),
        ("lost-interrupt-retry", "Interrupted) => continue", "Interrupted) => return 0",
         "frame read must preserve exclusive bounds, progress and outcome order"),
        ("shared-read-loan", "(& mut input ,", "(& input ,",
         "frame read must preserve exclusive bounds, progress and outcome order"),
        ("early-output-cleanup", "match stdlib :: io :: write_all", "drop(stdout); match stdlib :: io :: write_all",
         "incomplete frame window dispatch"),
        ("lost-write-error", "Ok (()) => 0 , Err (_) => 2", "Ok (()) => 0 , Err (_) => 0",
         "frame write must preserve its exclusive file and both exit outcomes"),
    ):
        mutated = frame.replace(original, replacement, 1)
        assert mutated != frame
        assert expect_refusal(client, workspace, label, mutated, refusal,
                              functions=owner["functions"]) is None
    _, signature, launcher = stock_launcher()
    refuse_edit(client, workspace, "launcher-still-needs-ordinary-frame", [{
        "op": "put_function", "id": "main", "signature": signature, "canonical_body": launcher,
        "provided_contract": EMPTY, **TARGET,
    }], "missing exact unified Linux binding")


def stage_frame(client, workspace, tables, owner, evidence):
    workspace, _ = retain_types(client, workspace, tables)
    workspace, _, write = retain_interfaces(client, workspace, tables)
    workspace = apply(client, workspace, "retained-frame-write", [write])
    frame = frame_candidate()
    check_frame_rejections(client, workspace, owner, frame)
    definition, interface, binding = public_function(COMPILER, "run_frame", "() -> U8", frame)
    staged = apply(client, workspace, "frame-with-reserved-renderer", [
        {**definition, "provided_contract": EMPTY, **TARGET},
        {**interface, "public_contract": EMPTY},
        {**binding, **TARGET},
    ])
    implementation = staged["identities"]["run_frame"]
    verification = verify(client, staged)["report"]["report"]
    report = verification["ordinary_run_frame"][implementation]
    assert report["status"] == "CHECKED_LINKED_RUST"
    subject = report["subject"]
    assert subject["implementation_hash"] == implementation
    providers = subject["providers"]
    assert providers["status"] == "CHECKED_CONDITIONAL"
    outcomes = providers["transfer_outcomes"]
    assert outcomes["read"]["eof"] == "unchanged"
    assert outcomes["write_all"] == {"interrupted": "retain_transferred",
                                    "error": "return_cause_and_transferred",
                                    "normal_exit": "transferred = length", "termination": "unproved"}
    ownership = subject["ownership"]
    assert ownership["status"] == "CHECKED_CONDITIONAL"
    paths = check_frame_file_paths(ownership)
    assert paths["read_full", 1]["observed"]["reads"] == ["progress"]
    assert paths["read_full", 1]["steps"][-2] == {"event": "cursor_full"}
    assert paths["read_error", 2]["observed"]["release_attempts"] == ["input"]
    assert paths["write_error", 2]["observed"]["release_attempts"] == ["output", "input"]
    assert paths["write_success", 0]["observed"]["writes"] == ["success"]
    checked = ownership["reserved_dispatch"]
    assert checked["rust_sha256"] == subject["rust_sha256"]
    renderer_pin = evidence["subject"]["implementation_hash"]
    linked_renderer = verification["ordinary_reserved_renderer"][renderer_pin]
    assert linked_renderer["subject"]["source_capacity"] == evidence["subject"]["source_capacity"]
    assert checked["renderer_receipt"] == linked_renderer["digest"]
    append_inputs = evidence["subject"]["source_capacity"]["append"]["binding"]["provider_inputs_hash"]
    assert checked["stdlib_provider_inputs_hash"] == append_inputs
    assert all(call["binding"]["provider_inputs_hash"] == append_inputs
               for call in providers["calls"])
    for branch, bytes_, sites, failures in (
        ("single", 164_931, ["single"], ["single_renderer_failure"]),
        ("paired", 329_862, ["helper", "caller"], ["paired_helper_renderer_failure",
                                                "paired_caller_renderer_failure"]),
    ):
        denial, *errors, success = checked[branch]
        assert denial["actions"] == [{"operation": "reserve", "bytes": bytes_, "granted": False}]
        assert denial["frame_error"] == 2 and denial["file_exit"] == f"{branch}_reservation_denial"
        assert [(path["file_exit"], path["frame_error"]) for path in errors] == [
            (name, status) for name in failures for status in (1, 2)
        ]
        assert success["file_exit"] is None and success["may_reach_stdout_after_nonempty_check"]
        assert success["actions"][1:-1] == [
            {"operation": "render", "site": site, "error": None} for site in sites
        ]
        assert success["actions"][-1] == {"operation": "convert"}
        for path in [denial, *errors]:
            observed = paths[path["file_exit"], path["frame_error"]]["observed"]
            assert observed["reads"] == ["eof"] and observed["writes"] == []
            assert observed["acquired"] == observed["release_attempts"] == ["input"]
            assert not path["may_reach_stdout_after_nonempty_check"]
    return staged, implementation, report


def author(client, root, receipt, source, validator_archive, *, stdlib=STDLIB, validator_version=COMPILER_VERSION):
    if validator_archive is None:
        author_validator(client, root, receipt, None)
    else:
        restore(client, root, receipt, owner=(validator_archive, {
            "version_hash": validator_version, "imports": {"stdlib:native_package": stdlib},
        }))
    print("Restored the exact published validator and its stdlib inputs", flush=True)
    tables = package_tables(client, "stdlib")
    edit = {"op": "put_function", "id": "render_reserved", "signature": SIGNATURE,
            "canonical_body": source, "provided_contract": EMPTY, **TARGET}
    binding = [
        {"op": "put_interface", "id": "renderer_api", "name": f"{COMPILER}.render_reserved",
         "signature": SIGNATURE, "public_contract": EMPTY},
        {"op": "bind", "interface": local("renderer_api"), "implementation": local("render_reserved"),
         "expected_implementation": None, **TARGET},
    ]
    for name, providers, change, diagnostic in (
        ("missing-bounded-provider", PROVIDERS[:2], False, "stdlib.append_bytes"),
        ("changed-bounded-provider", PROVIDERS, True, "reserved renderer append interface pin changed"),
    ):
        workspace, _ = retain(client, open_workspace(client, COMPILER), tables, providers,
                              change_bounded_contract=change)
        refuse_edit(client, workspace, name, [edit, *binding], diagnostic)
    workspace, interfaces = retain(client, open_workspace(client, COMPILER), tables)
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

    def witness(name, signature, body):
        function, interface, bind = public_function(COMPILER, name, signature, body)
        return [{**function, "provided_contract": EMPTY, **TARGET},
                {**interface, "public_contract": EMPTY}, {**bind, **TARGET}]

    staged = apply(client, workspace, "reserved-renderer", [
        edit, *binding, *witness("reserve_output", RESERVE, RESERVE_SOURCE),
        *witness("convert_reserved_output", CONVERT, CONVERT_SOURCE),
    ])
    pins = {name: staged["identities"][name] for name in ("render_reserved", "reserve_output", "convert_reserved_output")}
    report = verify(client, staged)["report"]["report"]["ordinary_reserved_renderer"][pins["render_reserved"]]
    assert report["status"] == "CHECKED_LINKED_RUST"
    subject = report["subject"]
    evidence = subject["source_capacity"]
    assert evidence["status"] == "CHECKED_SOURCE_CAPACITY", evidence
    assert evidence["body_hash"] == subject["body_hash"]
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
    assert append["binding"]["interface"]["version_hash"] == stdlib
    assert any(row["interfaceHash"] == selected["interfaceHash"] and row["implHash"] == append["implementation"]
               for row in tables["bindings"].values())
    checks = append["proof"]["implementation_proof"]["checks"]
    assert {check["kind"] for check in checks} == {"body_conformance", "public_refinement"}
    assert all(check["status"] == "VERIFIED" and check["implementation_hash"] == append["implementation"]
               for check in checks)

    assert subject["checked_rust"] == {"writes": 97, "loops": 2, "returns": 105}
    published = publish(client, staged)
    print(f"Committed reserved renderer at {published['version_hash']}", flush=True)
    return published, pins, inspect(client, pins["render_reserved"]), report


def inspect(client, implementation):
    row = package_tables(client, COMPILER)["functions"][implementation]
    assert row["canonicalTextVersion"] == 1
    assert "stdlib::append_bytes(&mut output, header)" in row["canonicalBody"]
    assert "return Err(2_u8)" in row["canonicalBody"]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    assert implementation == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"], **TARGET,
    })
    return row


def replay(client, work, root, receipt, published, archive, pins, row, evidence):
    assert client.call("inspect_spg", {})["packages"] == []
    restore(client, root, receipt, owner=(archive, published))
    owner = package_tables(client, COMPILER)
    assert inspect(client, pins["render_reserved"]) == row
    tables = package_tables(client, "stdlib")
    _, _, frame_report = stage_frame(client, open_workspace(client, COMPILER), tables, owner, evidence)
    assert package_tables(client, COMPILER) == owner
    request = {"package_name": COMPILER, "target": "linux-x86_64", "expected_version_hash": published["version_hash"],
               "expected_imports": published["imports"]}
    wrong = client.call("build_package", {**request, "expected_imports": {"stdlib:native_package": "0" * 64}},
                        succeeds=False)
    assert wrong["code"] == "MissingDependency", wrong
    fixture = Path(__file__).with_name("fixtures") / "bootstrap_reserved_renderer_driver.rs"
    driver = fixture.read_text()
    for placeholder, name in (("__render", "render_reserved"), ("__reserve", "reserve_output"),
                              ("__convert", "convert_reserved_output")):
        driver = driver.replace(placeholder, f"llmlang_source_{pins[name]}")
    cases = explicit_cases() + reference_cases()
    corpus = bytearray()
    for case in cases:
        data, expected = bytes(case["frame"]), bytes(case["expected"])
        corpus += struct.pack("<HBBI", len(data), case["helper"], case["arity"], len(expected))
        corpus += data + expected
    (work / "renderer-expectations.bin").write_bytes(corpus)
    driver = driver.replace("__CASE_COUNT", str(len(cases)))
    # Supply the independent reference bytes to the paired-owner check.
    expected = render(b"LSW\0c\0\0\0\0", False, 255)
    expected = 'b"' + "".join(f"\\x{byte:02x}" for byte in expected) + '"'
    driver = driver.replace("__PAIR_EXPECTED", expected)
    native = {"frame_ownership_query_hash": frame_report["subject"]["ownership"]["query_hash"]}
    for level in (0, 3):
        artifact = client.call("build_package", {**request, "optimize": level == 3})
        assert artifact["ordinary_reserved_renderer"][pins["render_reserved"]] == evidence
        assert artifact["build_inputs"]["generated_source_sha256"] == evidence["subject"]["rust_sha256"]
        assert artifact["exports"][f"{COMPILER}.render_reserved"] == f"llmlang_source_{pins['render_reserved']}"
        assert f"{COMPILER}.run_frame" not in artifact["exports"] and f"{COMPILER}.main" not in artifact["exports"]
        run_native_witness(work, artifact, level, "reserved-renderer", driver)
        native[f"O{level}"] = {"byte_cases": len(cases), "paired_owner": "checked", "allocation_denial": "checked"}
    return native


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("first_block", type=Path)
    parser.add_argument("guarded_source", type=Path, help="named source exported by the guarded renderer test")
    parser.add_argument("--validator-archive", type=Path, help="restore the previously verified validator publication")
    parser.add_argument("--capture-dir", type=Path, help="retain compiler input and typed renderer for the mutation checks")
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    source = candidate(args.guarded_source.read_text())
    root = args.first_block.resolve(strict=True)
    receipt = json.loads((root / "replay.json").read_text())
    server = args.server.resolve(strict=True)
    with TemporaryDirectory(prefix="reserved-renderer-") as directory:
        work = Path(directory)
        capture = args.capture_dir
        if capture:
            capture.mkdir(parents=True, exist_ok=True)
            capture = capture.resolve()
        with session(server, work / "author", shutdown_timeout=60) as client:
            published, pins, row, evidence = author(client, root, receipt, source, args.validator_archive)
            archive = clean_git_package(work / "archive", published)
        env = {}
        if capture:
            (capture / "renderer.json").write_text(json.dumps({"pins": pins, "row": row, "evidence": evidence}))
            rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
            assert rustc
            wrapper = work / "capture-rustc"
            wrapper.write_text(f"""#!{sys.executable}
import hashlib, os, sys
from pathlib import Path
source = next((Path(arg) for arg in sys.argv[1:] if Path(arg).name == "package.rs"), None)
if source is not None:
    data = source.read_bytes()
    Path({str(capture)!r}, hashlib.sha256(data).hexdigest() + ".rs").write_bytes(data)
os.execv({rustc!r}, [{rustc!r}, *sys.argv[1:]])
""")
            wrapper.chmod(0o700)
            env["RUSTC"] = str(wrapper)

        def check(backend):
            state = work / backend
            with session(server, state, backend, shutdown_timeout=60) as client:
                return backend, replay(client, state, root, receipt, published, archive, pins, row, evidence)

        with patch.dict(os.environ, env), ThreadPoolExecutor(max_workers=2) as pool:
            results = dict(pool.map(check, ("file", "sqlite")))
        assert results["file"] == results["sqlite"], results
        print(json.dumps({"version_hash": published["version_hash"], "renderer": pins["render_reserved"],
                          "rust": evidence["subject"]["rust_sha256"], "native": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
