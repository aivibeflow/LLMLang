"""Check the projected host against the exact active nested stdio results.

Use the combined Linux stdlib receipt and its cold four-export stdio receipt.
The detached renderer and validator callbacks are test fixtures. The checked
adapter returns the frame result without assigning a process exit to an outer error.
"""
import argparse
import ast
from hashlib import file_digest, sha256
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import historical_package
from mcp_e2e import DRAFT
from bootstrap_current_frame_preflight_e2e import import_receipt
from bootstrap_current_stdio_preflight_e2e import build_input
from bootstrap_projected_host_returning_io import capture_emission, check as check_returning_io
from unified_duplicates_e2e import session

COMPILER = historical_package("bootstrap_rust_compiller")
ARCHIVE_HELPER = "d5f79482a5e0eacb22931e917090eef116215f2824d4f10325e92df0a180bd26"
ARCHIVE_FRAME = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
STDIO = "bootstrap_scalar_stdio"
VERSION = "f70491eabf661bb289473b93672cb784a29722c307249a2dd2dd72e713772ef7"
STDLIB = "036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28"
STALE_STDLIB = "104fa5d0986ab2da68c9ef3747967657ce9662ca593c9658447d935b7e377551"
FIXTURE = Path(__file__).parent / "fixtures/bootstrap_projected_host_stdio.rs"
NAMES = ("stdin", "read", "stdout", "write_all")
IO_ERROR = "1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7"
READ_OUTCOME = "6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47"
TARGET = {"arch":"x86_64", "os":"linux"}
LITERAL = r'b"(?:\\.|[^"\\])*"'


def digest(source):
    return sha256(source.encode()).hexdigest()


def extract(rows):
    helper = rows[ARCHIVE_HELPER]["canonicalBody"]
    match = re.search(r"if input != (" + LITERAL + r")\s*\{", helper)
    original = ast.literal_eval(match[1]).decode("ascii")
    if original != rows[ARCHIVE_FRAME]["canonicalBody"]:
        raise ValueError("prepared literal differs from the whole archived run_frame")
    tables = []
    for name in ("operands", "lowered"):
        table = re.search(r"let " + name + r" = \[(.*?)\];", helper, re.S)[1]
        tables.append(tuple(ast.literal_eval(lit).decode("ascii") for lit in re.findall(LITERAL, table)))
    if tuple(map(len, tables)) != (13, 13):
        raise ValueError("expected the exact 13 prepared replacements")
    return original, dict(zip(*tables, strict=True))


def replace_table(source, rules):
    # Follow the archived cursor progression: consume the first exact full prefix.
    hits = Counter()
    out = []
    pos = 0
    while pos < len(source):
        match = next((word for word in rules if source.startswith(word, pos)), None)
        if match is None:
            out.append(source[pos])
            pos += 1
        else:
            hits[match] += 1
            out.append(rules[match])
            pos += len(match)
    return "".join(out), hits


def lower(original, table, active):
    non_io = dict(table)
    prepared = original
    for operation in NAMES:
        key = f"stdlib :: io :: {operation}"
        symbol = non_io.pop(key)
        assert re.fullmatch(r"llmlang_native::llmlang_source_[0-9a-f]{64}", symbol)
        call = re.compile(re.escape(key) + r"(\s*\([^()]*\))")
        prepared, count = call.subn(lambda match: "io." + operation + match[1] + ("?" if active else ".unwrap()"), prepared)
        assert count == 1, operation
    body, hits = replace_table(prepared, non_io)
    expected = original
    for original_name, rust_name in table.items():
        expected = expected.replace(original_name, rust_name)
    historical, coverage = replace_table(original, table)
    assert expected == historical
    assert all(coverage[f"stdlib :: io :: {operation}"] == 1 for operation in NAMES)
    assert len(coverage) == len(table) and set(hits) == set(non_io)
    assert not any(unknown in body for unknown in ("stdlib ::", "call (", "slice ::", "llmlang_native::llmlang_source_"))
    if active:
        body, count = re.subn(r"\breturn ([12])\b", r"return Ok(\1)", body)
        assert count == 11, count
        body, count = re.subn(r"Ok \(\(\)\) => 0 , Err \(_\) => 2", r"Ok(()) => Ok(0), Err(_) => Ok(2)", body)
        assert count == 1
    return body, historical


def typed_adapter(symbols, file, transfer_error):
    shape = {
        "stdin":("", "", "Self::File", "IoError"),
        "read":(", file: &mut Self::File, dst: &mut [u8]", "file, dst", "ReadOutcome", "IoError"),
        "stdout":("", "", "Self::File", "IoError"),
        "write_all":(", file: &mut Self::File, src: &[u8]", "file, src", "()", "TransferError"),
    }
    declarations = []
    implementation = []
    for name, (parameters, arguments, success, error) in shape.items():
        signature = f"fn {name}(&mut self{parameters}) -> Result<Result<{success}, {error}>, LlmlangError>"
        declarations.append(signature + ";")
        implementation.append(f"{signature} {{ llmlang_native::{symbols[name]}({arguments}) }}")
    return "\n".join([
        f"type IoError = llmlang_native::Constant_{IO_ERROR};",
        f"type ReadOutcome = llmlang_native::Constant_{READ_OUTCOME};",
        f"type TransferError = llmlang_native::Record_{transfer_error};",
        "trait Stdio { type File;", *declarations, "}",
        "struct ActiveStdio;",
        "impl Stdio for ActiveStdio {",
        f"type File = llmlang_native::Record_{file};", *implementation, "}",
    ])


def typed_symbol_selection(published, artifact):
    exports = artifact["exports"]
    assert set(exports) == {f"{STDIO}.{name}" for name in NAMES}
    symbols = {}
    for name in NAMES:
        symbol = exports[f"{STDIO}.{name}"]
        expected = "llmlang_source_" + published[name]["implementation"]
        if symbol != expected:
            raise ValueError(f"{name} differs from the verified selected symbol")
        symbols[name] = symbol
    if len(set(symbols.values())) != len(NAMES):
        raise ValueError("duplicate selected I/O symbols")
    return symbols


def import_exact(client, catalog, stdio, input_receipt, receipt):
    selected = import_receipt(client, catalog, input_receipt)
    path = stdio / "packages" / STDIO
    for name, checksum in receipt["archive_files"]["file"].items():
        assert sha256((path / name).read_bytes()).hexdigest() == checksum, name
    publication = receipt["publication"]
    restored = client.call("import_package", {"path":str(path)})
    assert all(restored[key] == publication[key] for key in ("version_hash", "imports")), restored
    return selected


def reject_stale_import(client):
    failure = client.call("build_package", {
        "package_name":STDIO, "target":"linux-x86_64", "expected_version_hash":VERSION,
        "expected_imports":{"stdlib:native_package":STALE_STDLIB},
    }, succeeds=False)
    assert (failure["code"], failure["message"]) == (
        "MissingDependency", "recorded build inputs no longer match the current unified package",
    ), failure
    return failure


def compile_driver(rustc, work, artifact, source, level, negative=False):
    driver = work / ("reject.rs" if negative else "driver.rs")
    output = driver.with_suffix("")
    driver.write_text(source)
    result = subprocess.run([
        rustc, "--edition=2021", "--target=x86_64-unknown-linux-gnu", "-C", f"opt-level={level}",
        "-C", "overflow-checks=yes", "--extern", f"llmlang_native={artifact['artifact']}",
        str(driver), "-o", str(output),
    ], capture_output=True, text=True, timeout=60)
    if negative:
        assert result.returncode != 0 and "mismatched types" in result.stderr and "E0308" in result.stderr, result
    else:
        assert result.returncode == 0, result.stderr
    return output


def observe(executable):
    data = b"LS1\x00p\x00\xff\x00\x01"
    def run(args, **kwargs):
        return subprocess.run([executable, *args], check=True, timeout=15, stderr=subprocess.PIPE, **kwargs)
    synthetic = run([], stdout=subprocess.PIPE)
    native = run(["native"], input=data, stdout=subprocess.PIPE)
    assert (native.stdout, native.stderr) == (b"tested:" + data, b"")
    assert not synthetic.stdout and not synthetic.stderr
    with open(os.devnull, "wb") as wrong_input:
        negative = run(["wrong-input"], stdin=wrong_input, stdout=subprocess.PIPE)
        assert not negative.stdout and not negative.stderr
    with open(os.devnull, "rb") as wrong_output:
        negative = run(["wrong-output"], input=data, stdout=wrong_output)
        assert not negative.stderr
    return {"native_input":data.hex(), "native_output":native.stdout.hex(),
            "mode_controls":["wrong_input", "wrong_output"],
            "scripted_outer_errors":list(NAMES),
            "inner_and_frame_cases":8}


def frame_sources(archived_bytes):
    archived = {row["implHash"]:row for row in json.loads(archived_bytes)}
    original, rules = extract(archived)
    prepared, legacy = lower(original, rules, True)
    legacy_body, independently_legacy = lower(original, rules, False)
    assert legacy == independently_legacy
    def function(name, body, result):
        return (f"fn {name}(io: &mut impl Stdio, mut validate: impl FnMut(&[u8], u8) -> bool,"
                f" mut emit: impl FnMut(&[u8], bool, u8) -> Vec<u8>) -> {result} {body}")
    detached = function("active_frame", prepared, "Result<u8, LlmlangError>")
    benchmark = function("archived_frame", legacy_body, "u8")
    return original, legacy, detached, benchmark


def exercise(daemon, catalog, stdio, output):
    assert output is None or not output.exists(), output
    input_receipt = json.loads((catalog / "replay.json").read_bytes())
    receipt = json.loads((stdio / "replay.json").read_bytes())
    assert input_receipt["schema"] == "llmlang-linux-io-regeneration/v2"
    assert input_receipt["publications"]["stdlib"]["version_hash"] == STDLIB
    assert receipt["schema"] == "llmlang-bootstrap-stdio-forward-regeneration/v1"
    published = receipt["publication"]
    assert receipt["target"] == TARGET and published["version_hash"] == VERSION
    assert published["imports"] == {"stdlib:native_package":STDLIB}
    archive_file = COMPILER / "functions.json"
    archived_bytes = archive_file.read_bytes()
    original, legacy, detached, benchmark = frame_sources(archived_bytes)
    fixture = FIXTURE.read_text()
    rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
    assert rustc
    evidence = {}
    sources = {}
    with TemporaryDirectory(prefix="llmlang-projected-host-") as temporary:
        destination = Path(temporary)
        for backend in ("file", "sqlite"):
            evidence[backend] = {}
            with capture_emission(destination, rustc) as captured, session(
                daemon, destination / backend, backend, shutdown_timeout=60,
            ) as client:
                assert not client.call("inspect_spg", {})["packages"]
                graph = import_exact(client, catalog, stdio, input_receipt, receipt)
                stale = reject_stale_import(client)
                types = {row["canonicalDeclaration"]["name"]:pin for pin,row in graph["structures"].items()}
                for level in (0, 3):
                    expected = published["build_inputs"][str(level)]
                    captured.unlink(missing_ok=True)
                    artifact = build_input(client, published, level, expected)
                    assert artifact["build_inputs"] == expected
                    returning_io = check_returning_io(captured.read_bytes(), artifact, published, input_receipt)
                    symbols = typed_symbol_selection(published, artifact)
                    modified = dict(artifact)
                    modified["exports"] = dict(artifact["exports"])
                    modified["exports"][f"{STDIO}.stdin"], modified["exports"][f"{STDIO}.stdout"] = symbols["stdout"], symbols["stdin"]
                    try:
                        typed_symbol_selection(published, modified)
                    except ValueError:
                        pass
                    else:
                        raise AssertionError("same-type acquisition swap unexpectedly accepted")
                    adapt = typed_adapter(symbols, types["stdlib.File"], types["stdlib.TransferError"])
                    source = "\n".join([adapt, detached, benchmark, fixture])
                    name = f"{backend}-O{level}"
                    work = destination / name
                    work.mkdir()
                    trace = observe(compile_driver(rustc, work, artifact, source, level))
                    for operation in NAMES:
                        # Removing one propagation operator exposes the outer result at the inner match.
                        site = re.compile(rf"(io\.{operation}\s*\([^()]*\))\?")
                        wrong, changes = site.subn(r"\1", source)
                        assert changes == 1, operation
                        compile_driver(rustc, work, artifact, wrong, level, negative=True)
                    sources[name] = source
                    evidence[backend][str(level)] = {
                        **trace, "stale_import":stale, "returning_provider_evidence":returning_io,
                    }
                    print(f"{backend} O{level}: nested results, archive inner controls and outer errors matched", flush=True)
    assert evidence["file"] == evidence["sqlite"] and len(set(sources.values())) == 1
    assert archive_file.read_bytes() == archived_bytes
    source = next(iter(sources.values()))
    with daemon.open("rb") as binary:
        daemon_hash = file_digest(binary, "sha256").hexdigest()
    report = {
        "schema":"llmlang-prepared-host-stdio-comparison/v1",
        "scope":"detached typed I/O adapter with test-only validator/renderer callbacks; checked function result only",
        "archive_helper":ARCHIVE_HELPER,"archive_frame":ARCHIVE_FRAME,
        "archive_table_input_sha256":digest(original),"archive_rewrite_sha256":digest(legacy),
        "candidate_rust_sha256":digest(source),"daemon_sha256":daemon_hash,"target":TARGET,
        "stdio_version":VERSION,"stdio_imports":published["imports"],"build_inputs":published["build_inputs"],
        "rejected":["same_signature_acquisition_swap","outer_result_without_propagation_at_each_match","stale_import"],
        "observed":evidence,
    }
    if output is not None:
        output.parent.mkdir(parents=True, exist_ok=True)
        with TemporaryDirectory(prefix=".projected-host-", dir=output.parent) as directory:
            staged = Path(directory) / "verified"
            staged.mkdir()
            (staged / "prepared_host_candidate.rs").write_text(source, encoding="utf-8")
            (staged / "archived_prepared_translation.txt").write_text(legacy, encoding="utf-8")
            (staged / "replay.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n", encoding="utf-8")
            staged.rename(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("daemon", type=Path, help="unified-conformance daemon")
    parser.add_argument("catalog", type=Path, help="combined Linux stdlib receipt directory")
    parser.add_argument("stdio", type=Path, help="four-export stdio receipt directory")
    parser.add_argument("--output", type=Path, help="retain exact comparison sources and evidence")
    exercise(**vars(parser.parse_args()))
