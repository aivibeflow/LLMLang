"""Compare the scoped command's complete output with normal native build source."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory
from unittest.mock import patch

from bootstrap_spg_framing_e2e import field_bytes
from mcp_e2e import DRAFT
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_first_block_e2e import (
    COMMAND_ROWS, COMPILER, PLAIN, PROJECTOR, author_compiler, author_providers,
    author_stdlib, command_build_links, command_oracle, compiler_function, open_workspace,
    package_tables, projector_windows, selected_links, source,
)
from unified_size_spelling_e2e import apply
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import (
    ACTIVE_RENDERER_PROJECTOR, ARCHIVED_RENDERER_LINKS, author_current_renderer_guard,
    execute_current_renderer_guard, run_native_witness,
)

SCOPED_COMMAND = "command_dispatch_current"
TEMPLATE = DRAFT / "src/library/named_function_text/scoped_command_projector.rs"
RUST_LITERALS_AND_COMMENTS = re.compile(
    rb'''//[^\r\n]*|/\*.*?\*/|[bc]?r(?P<hashes>\#*)".*?"(?P=hashes)'''
    rb"""|[bc]?"(?:\\.|[^"\\])*"|b?'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|.)|[^'\\\r\n])'""",
    re.DOTALL,
)


def binding(tables, name, scope):
    interface, = (key for key, row in tables["interfaces"].items() if row["name"] == f"{COMPILER}.{name}")
    pin, = (row["implHash"] for row in tables["bindings"].values()
            if row["interfaceHash"] == interface and (row["arch"], row["os"]) == scope)
    return tables["functions"][pin]


def record_compiler_source(work):
    """Capture the exact source passed to rustc while preserving ordinary compilation."""
    rustc = os.environ.get("RUSTC", "rustc")
    path = work / "record-rustc"
    source = work / "compiled-source.rs"
    path.write_text(f"""#!/usr/bin/env python3
import os
from pathlib import Path
import shutil
import sys

arguments = sys.argv[1:]
if arguments and Path(arguments[-1]).name == 'package.rs':
    shutil.copyfile(arguments[-1], {str(source)!r})
os.execvp({rustc!r}, [{rustc!r}, *arguments])
""", encoding="utf-8")
    path.chmod(0o755)
    return rustc, path, source


def emitted_item(compiled, symbol):
    """Extract the exact public item from the ordinary translation unit."""
    # The command embeds the projector in a byte literal. Scan code while
    # preserving offsets into the exact bytes passed to rustc.
    code = RUST_LITERALS_AND_COMMENTS.sub(lambda match: b" " * len(match[0]), compiled)
    head, = re.finditer(rb"\bpub fn " + symbol.encode() + rb"\s*\(", code)
    depth = 0
    for match in re.compile(rb"[{}]").finditer(code, head.end()):
        if match[0] == b"{":
            depth += 1
        if match[0] == b"}":
            assert depth > 0
            depth -= 1
            if depth == 0:
                return compiled[head.start():match.end()]
    raise AssertionError(f"unclosed native projector item {symbol}")


def named_command(implementation, body, signature, contract, links, rust, fallback, field):
    template = re.search(r'pub\(super\) const SOURCE: &str = r#"(.*?)"#;', TEMPLATE.read_text(), re.DOTALL)[1]
    template = re.sub(r'(?<!")\b__([a-z_]+)\b', r'\1', template)
    for name, value in {
        "pin": implementation.encode(), "body": body, "signature": signature.encode(),
        "contract": contract.encode(), "links": links, "rust": rust,
    }.items():
        marker = f'b"__scoped_projector_{name}"'
        assert template.count(marker) == 1
        template = template.replace(marker, "b" + json.dumps(value.decode()))
    for name, value in (("command_dispatch_provider", fallback), ("root_field_reader", field),
                        ("scan_contract", contract)):
        template = template.replace(f'"__{name}"', json.dumps(value))
    return template


def author_dispatch(client, projector, links, expected, tables):
    """Author the scoped alias while retaining the legacy dispatcher as its fallback."""
    target = ("x86_64", "linux")
    fallback = binding(tables, "command_dispatch", target)["implHash"]
    field = binding(tables, "field_end", ("", ""))["implHash"]
    options = dict(
        implementation=projector["implHash"], body=projector["canonicalBody"].encode(),
        signature=projector["functionSignatureHash"], contract=projector["providedContractHash"],
        links=links, rust=expected, fallback=fallback, field=field,
    )
    _, signature, _ = source(COMPILER, COMMAND_ROWS["command_dispatch"])
    workspace = open_workspace(client, COMPILER)
    def candidate(settings):
        return [PLAIN, *compiler_function(SCOPED_COMMAND, signature, named_command(**settings))]

    stale_links = links[:64] + ARCHIVED_RENDERER_LINKS[64:]
    assert stale_links != links
    for name, change, diagnostic in (
        ("row", {"implementation": "e" * 64}, "requires the exact local source row"),
        ("canonical-body", {"body": options["body"] + b" "}, "metadata or canonical source differs"),
        ("links", {"links": stale_links}, "links differ from the resolved publications"),
        ("rust", {"rust": expected + b" "}, "Rust differs from the exact native lowering"),
    ):
        error = apply(client, workspace, f"scoped-command-{name}", candidate({**options, **change}), succeeds=False)
        assert diagnostic in error["message"], error
    staged = apply(client, workspace, "scoped-command-exact", candidate(options))
    verify(client, staged)
    package = publish(client, staged)
    graph = package_tables(client, COMPILER)
    new = binding(graph, SCOPED_COMMAND, target)
    assert new["implHash"] == staged["identities"][SCOPED_COMMAND]
    direct = {edge["calleeImplHash"] for edge in graph["verification_obligations"].values()
              if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == new["implHash"]}
    assert direct == {fallback, field}
    return package


def build(client, package, level, receipt=None):
    return client.call("build_package", {
        "target": "linux-x86_64", "package_name": COMPILER, "optimize": bool(level),
        "expected_version_hash": package["version_hash"],
        **({"expected_build_inputs": receipt} if receipt is not None else {}),
    })


def check_symbols(item, projector, compiler_tables, stdlib_tables, receipt):
    """Observe the exact projector and dependency symbols in its ordinary Rust item."""
    implementation = projector["implHash"]
    direct = {edge["calleeImplHash"] for edge in compiler_tables["verification_obligations"].values()
              if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == implementation}
    assert len(direct) == 8
    vectors = set()
    for name in ("stdlib.to_vec", "stdlib.extend_from_slice"):
        interface, = (key for key, row in stdlib_tables["interfaces"].items() if row["name"] == name)
        pin, = (row["impl_hash"] for row in receipt["bindings"]
                if row["package_name"] == "stdlib" and row["interface_hash"] == interface)
        assert pin in stdlib_tables["functions"], (name, pin)
        vectors.add(pin)
    symbols = set(re.findall(rb"\bllmlang_source_([0-9a-f]{64})\b", item))
    assert {value.decode() for value in symbols} == direct | vectors | {implementation}


def execute_scoped_command(work, built, level, projector, links, expected, compiled, rustc):
    """Replay the emitted function in its real native provider context."""
    _, signature, _ = source(COMPILER, PROJECTOR)
    body = projector["canonicalBody"].encode()
    opening, start, resume = projector_windows(body.decode())
    assert opening < start < resume < len(body) and (opening, start, resume) != (2, 1634, 2188)
    assert b"if source_mode == 4 {" in expected and b"if source_mode == 3 {" in expected
    pin = projector["implHash"].encode()
    contract = projector["providedContractHash"].encode()
    signature_hash = projector["functionSignatureHash"].encode()
    fields = [pin, body, contract, signature_hash, b"x86_64", b"linux", signature_hash, signature.encode()]
    inputs = {
        "exact": fields,
        "source": [pin, body + b" ", *fields[2:]],
        "portable": [*fields[:4], b"", b"", *fields[6:]],
    }
    paths = {}
    for name, row in inputs.items():
        path = work / f"scoped-{name}.row"
        path.write_bytes(field_bytes(row))
        paths[name] = json.dumps(str(path))
    expected_file = work / "ordinary-projector.rs"
    expected_file.write_bytes(expected)
    emitted_file = work / "emitted-projector.rs"
    witness_command(work, built, level, paths, projector, links, expected_file, emitted_file)
    restored_source = work / f"emitted-projector-{level}-context.rs"
    assert compiled.count(expected) == 1
    restored_source.write_bytes(compiled.replace(expected, emitted_file.read_bytes(), 1))
    recovered = work / f"libllmlang_native_emitted_{level}.rlib"
    subprocess.run([
        rustc, "--edition=2021", "--crate-name", "llmlang_native", "--crate-type", "rlib",
        "--target", "x86_64-unknown-linux-gnu", "-C", "target-cpu=x86-64", "-C", "overflow-checks=yes",
        "-C", f"opt-level={level}", str(restored_source), "-o", str(recovered),
    ], check=True, timeout=120, capture_output=True)
    execute_current_renderer_guard(work, {**built, "artifact": recovered}, level, links)
    print(f"O{level}: generated {len(expected)} exact Rust source bytes, linked and executed the emitted projector", flush=True)


def witness_command(work, built, level, paths, projector, links, expected_file, emitted_file):
    symbol = built["exports"][f"{COMPILER}.{SCOPED_COMMAND}"]
    pin = projector["implHash"]
    contract = projector["providedContractHash"]
    signature_hash = projector["functionSignatureHash"]
    old, old_output, old_pin, old_contract, old_signature, full = next(
        case for case in command_oracle(work) if case[2] == PROJECTOR)
    run_native_witness(work, built, level, "scoped-projector-command", f"""
fn main() {{
    let command = llmlang_native::{symbol};
    let input = include_bytes!({paths['exact']});
    let links = &{list(links)};
    let call = |row: &[u8], links: &[u8], full| {{
        command(row, b"{pin}", b"{contract}", b"{signature_hash}", links, full).unwrap()
    }};
    let emitted = call(input, links, true);
    assert_eq!(emitted.as_slice(), include_bytes!({json.dumps(str(expected_file))}));
    assert!(call(input, links, false).is_empty());
    assert!(call(&input[..input.len()-1], links, true).is_empty());
    assert!(call(include_bytes!({paths['source']}), links, true).is_empty());
    assert!(call(include_bytes!({paths['portable']}), links, true).is_empty());
    let swapped = [&links[64..], &links[..64]].concat();
    assert!(call(input, &swapped, true).is_empty());
    assert!(call(input, &{list(links[:64] + ARCHIVED_RENDERER_LINKS[64:])}, true).is_empty());
    assert!(call(input, &links[..127], true).is_empty());
    let legacy = command(include_bytes!({json.dumps(str(old))}), b"{old_pin}", b"{old_contract}",
                         b"{old_signature}", links, {str(full).lower()}).unwrap();
    assert_eq!(legacy.as_slice(), include_bytes!({json.dumps(str(old_output))}));
    std::fs::write({json.dumps(str(emitted_file))}, emitted).unwrap();
}}
""")


def retain_capture(directory, compiled, projector, baseline, publication, receipts, archives=()):
    """Save ordinary lowering and its receipts for the bounded projection replay."""
    directory.mkdir(parents=True, exist_ok=False)
    (directory / "compiled-source.rs").write_bytes(compiled)
    for filename, payload in (
        ("selected-projector.json", {"projector": projector, "baseline": baseline}),
        ("scoped-command-publication.json", publication),
        ("exact-scoped-receipts.json", receipts),
    ):
        (directory / filename).write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for archive in archives:
        shutil.copytree(archive, directory / "packages" / archive.name / "@unified")


def verify_scoped_command(client, work, builtin, stdlib, captured, capture_dir=None):
    tables = package_tables(client, COMPILER)
    original = binding(tables, "row_projector", ("x86_64", "linux"))
    package, projector, links = author_current_renderer_guard(client, builtin, stdlib, original)
    baseline = build(client, package, 0)
    assert command_build_links(baseline, package) == links
    compiled = captured.read_bytes()
    assert hashlib.sha256(compiled).hexdigest() == baseline["build_inputs"]["generated_source_sha256"]
    symbol = baseline["exports"][f"{COMPILER}.{ACTIVE_RENDERER_PROJECTOR}"]
    expected = emitted_item(compiled, symbol)
    tables = package_tables(client, COMPILER)
    check_symbols(expected, projector, tables, package_tables(client, "stdlib"), baseline["build_inputs"])
    print(f"Captured {len(expected)} Rust source bytes for {projector['implHash']}", flush=True)
    publication = author_dispatch(client, projector, links, expected, tables)
    print(f"Published scoped command {publication['version_hash']}", flush=True)
    receipts = {}
    for level in (0, 3):
        built = build(client, publication, level)
        assert command_build_links(built, publication) == links
        assert emitted_item(captured.read_bytes(), symbol) == expected
        receipts[level] = built["build_inputs"]
    paths = [clean_git_package(work / package["package_name"], package)
             for package in (builtin, stdlib, publication)]
    if capture_dir is not None:
        retain_capture(capture_dir, captured.read_bytes(), projector, baseline, publication, receipts, paths)
    return paths, publication, receipts, projector, links, expected, compiled


def exercise(server, work, capture_dir=None):
    rustc, wrapper, captured = record_compiler_source(work)
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}):
        with session(server, work / "author", shutdown_timeout=60) as client:
            builtin, _, vectors, _ = author_providers(client)
            stdlib = author_stdlib(client)
            author_compiler(client, stdlib, vectors, selected_links(builtin, stdlib))
            paths, publication, receipts, projector, links, expected, compiled = verify_scoped_command(
                client, work, builtin, stdlib, captured, capture_dir)
        for backend in ("file", "sqlite"):
            cold = work / f"cold-{backend}"
            cold.mkdir()
            with session(server, cold / "catalog", backend, shutdown_timeout=60) as client:
                assert client.call("inspect_spg", {})["packages"] == []
                for path in paths:
                    restored = client.call("import_package", {"path": str(path)})
                assert restored["version_hash"] == publication["version_hash"]
                print(f"Cold {backend} restored {restored['version_hash']}", flush=True)
                for level, receipt in receipts.items():
                    built = build(client, restored, level, receipt)
                    assert command_build_links(built, restored) == links
                    execute_scoped_command(cold, built, level, projector, links, expected, compiled, rustc)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--capture-dir", type=Path, help="retain the normal native source and exact O0/O3 receipts")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-scoped-command-") as directory:
        exercise(args.server.resolve(strict=True), Path(directory), args.capture_dir)
