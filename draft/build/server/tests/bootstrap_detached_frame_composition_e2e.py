#!/usr/bin/env python3
"""Observe bounded detached frame composition using explicit capture paths."""
import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from bootstrap_projected_host_stdio_e2e import (
    ARCHIVE_FRAME, COMPILER, STDLIB, STDIO, VERSION, build_input,
    capture_emission, check_returning_io, extract, import_exact, lower,
    reject_stale_import, typed_adapter, typed_symbol_selection,
)
from bootstrap_renderer_reference import render
from bootstrap_scalar_own_validator_e2e import cases
from renderer_append_reservation_e2e import RUSTC_HASH, RUSTC_VERSION
from unified_duplicates_e2e import session

CAPTURE_ENV = "LLMLANG_DETACHED_FRAME_CAPTURE"
RUSTC_ENV = "LLMLANG_DETACHED_FRAME_RUSTC"
VALIDATOR_SOURCE = "61559fff1eab78b4324c576c207d96e222ee979c324d4099d3e615b91318d00c"
VALIDATOR_QUERY = "072784acc59dacd090422f6bef83c85274c7ef5d058fab7e9de60fded585e162"
RENDERER_SOURCE = "bd58af929ebb1735244d690f9d83977a46a56357e520b9b6d04a37b8b799356d"
RENDERER_QUERY = "b18cf4e9cc65c412ea6d06ff11bc144255e6c4a5a63e2e9417fd5817aab32c21"
LEAF_VERSION = "2abdc811632d220f4dd66473a6b6aa1803eba10c751bd6c18ee709eba6d59286"
PREPARED_SOURCE = "eb1dc5543fdc5bae5348eaf99af97abec570d9c08c4d1b8973152ed6473c3d42"
RENDERER_LEAF = "llmlang_source_fdf7a01c0ebfc89ade78d867b0b9ffbfe17ce8ea8915d6af9b28e7e9a16ef0c9"
VECTORS = (
    "2586a4057dfe353139650e34f95ac01cb28ed18d4efc279fd853a9e82444f628",
    "9293088e7264fc9ac352b2c2a434e5e315c3ec8c8baec69b9550939b5456e6fc",
)
ROOT = """
use llmlang_native::LlmlangError;
fn main() {
    let mut args = std::env::args().skip(1);
    let expected_status: u8 = args.next().unwrap().parse().unwrap();
    let expected_trace = args.next().unwrap();
    assert!(args.next().is_none());
    let trace = std::cell::RefCell::new(String::new());
    // These existing callbacks supply detached observations in test scope.
    // Both tracked native outputs must return successfully to count a case.
    let result = active_frame(
        &mut ActiveStdio,
        |bytes, arity| {
            trace.borrow_mut().push('V');
            frame_validator::observe_validate(bytes, arity).expect("detached validator observation")
        },
        |bytes, helper, arity| {
            trace.borrow_mut().push('R');
            frame_renderer::observe_render(bytes, helper, arity).expect("detached renderer observation")
        },
    );
    assert_eq!(result, Ok(expected_status));
    assert_eq!(*trace.borrow(), expected_trace);
}
"""


def digest(data):
    return sha256(data).hexdigest()


def receipt(path):
    return json.loads((path / "replay.json").read_bytes())


def source_role(source):
    if b"fn check_active_validator_candidate" in source:
        return "validator"
    if f"fn {RENDERER_LEAF}".encode() in source:
        return "renderer"
    return None


def capture_rustc(destination, rustc, arguments):
    """Forward the original invocation while retaining just the observed source."""
    assert digest_file(rustc) == RUSTC_HASH
    for argument in arguments:
        path = Path(argument)
        if path.name != "package.rs" or not path.is_file():
            continue
        source = path.read_bytes()
        role = source_role(source)
        if role:
            entry = destination / f"{role}-{digest(source)}"
            entry.with_suffix(".rs").write_bytes(source)
            entry.with_suffix(".json").write_text(json.dumps(arguments), encoding="utf-8")
    os.execv(rustc, [str(rustc), *arguments])


def captured(capture, role, expected_digest):
    path = capture / f"{role}-{expected_digest}.rs"
    source = path.read_bytes()
    assert digest(source) == expected_digest and source_role(source) == role
    argv = json.loads(path.with_suffix(".json").read_bytes())
    for key, expected in (("--target", "x86_64-unknown-linux-gnu"), ("--crate-name", "llmlang_native"),
                          ("--crate-type", "bin")):
        assert argv[argv.index(key) + 1] == expected, argv
    assert "--edition=2021" in argv and "overflow-checks=yes" in argv and "target-cpu=x86-64" in argv
    assert sum(arg in ("opt-level=0", "opt-level=3") for arg in argv) == 1
    return source


def checked_parts(capture, owner):
    assert owner["schema"] == "llmlang-first-block-validator-leaves/v1"
    assert owner["publication"]["version_hash"] == LEAF_VERSION
    assert owner["publication"]["imports"] == {"stdlib:native_package": STDLIB}
    validator_log = (capture / "validator.log").read_text(encoding="utf-8")
    assert "test result: ok. 1 passed" in validator_log
    assert f"Exact active validator native context comparison {VALIDATOR_QUERY}" in validator_log
    validator = captured(capture, "validator", VALIDATOR_SOURCE)
    for provider in owner["provider_pins"].values():
        assert f"fn llmlang_source_{provider}".encode() in validator, provider

    renderer_log = (capture / "renderer.log").read_text(encoding="utf-8")
    assert "test result: ok. 1 passed" in renderer_log
    evidence = json.loads(next(line.partition("guarded_renderer_joint_preflight ")[2]
                               for line in renderer_log.splitlines() if "guarded_renderer_joint_preflight " in line))
    assert evidence["ordinary_provider_context"]["selected_stdlib"]["version_hash"] == STDLIB
    assert evidence["owner_inputs"]["version_hash"] == LEAF_VERSION
    assert evidence["status"] == "CHECKED_DETACHED_LOWERING_PUBLICATION_REFUSED"
    assert evidence["query_hash"] == RENDERER_QUERY
    native = evidence["execution"]
    assert native["status"] == "OBSERVED_DETACHED_EXECUTION"
    assert native["executable_rust_sha256"] == RENDERER_SOURCE
    renderer = captured(capture, "renderer", RENDERER_SOURCE)
    for provider in VECTORS:
        assert f"fn llmlang_source_{provider}".encode() in renderer, provider
    return validator, renderer


def frame_source(symbols, tables, prepared_host):
    archive = {row["implHash"]: row for row in json.loads((COMPILER / "functions.json").read_bytes())}
    original, replacements = extract(archive)
    prepared, _ = lower(original, replacements, True)
    names = {row["canonicalDeclaration"]["name"]: pin for pin, row in tables["structures"].items()}
    adapter = typed_adapter(symbols, names["stdlib.File"], names["stdlib.TransferError"])
    body = (
        "fn active_frame(io: &mut impl Stdio, mut validate: impl FnMut(&[u8], u8) -> bool,"
        " mut emit: impl FnMut(&[u8], bool, u8) -> Vec<u8>) -> Result<u8, LlmlangError> " + prepared
    )
    prior = receipt(prepared_host)
    assert prior["schema"] == "llmlang-prepared-host-stdio-comparison/v1"
    assert prior["stdio_version"] == VERSION and prior["stdio_imports"] == {"stdlib:native_package": STDLIB}
    assert prior["candidate_rust_sha256"] == PREPARED_SOURCE
    original_capture = (prepared_host / "prepared_host_candidate.rs").read_bytes()
    assert digest(original_capture) == PREPARED_SOURCE
    prefix = (adapter + "\n" + body + "\n").encode()
    assert original_capture.startswith(prefix), "changed prepared wrapper bytes"
    return prefix


def observations():
    frames = cases()
    for name in ("scalar arithmetic", "guard closes", "borrowed byte read"):
        data, arity, accepted = frames[name]
        assert arity == 255 and accepted
        yield name, data, 0, "VR", render(data, False, arity)
    helper = b"LSW\x01p\x00\x00\x00\x00"
    caller, arity, accepted = frames["one-argument local call"]
    assert arity == helper[3] == 1 and accepted
    header = b"LSC" + len(helper).to_bytes(2, "big")
    yield "paired", header + helper + caller, 0, "VVRR", (
        render(helper, True, 255) + render(caller, False, arity)
    )
    bad, _, accepted = frames["wrong helper target"]
    assert not accepted
    yield "paired invalid caller", header + helper + bad, 1, "VV", b""
    yield "truncated frame", frames["truncated arithmetic"][0], 1, "V", b""
    yield "short pair window", b"LSC\x00", 1, "", b""
    full = frames["maximum frame"][0]
    assert len(full) == 1284
    yield "full receive buffer", full + b"\x00", 1, "", b""


def build_detached(rustc, path, name, data, bridge, level):
    source = path / (name + ".rs")
    source.write_bytes(data + b"\n" + bridge.encode())
    library = path / (f"lib{name}.rlib")
    run_rustc(
        rustc, "--crate-name", name, "--crate-type", "rlib", "-C", f"opt-level={level}", str(source), "-o", str(library)
    )
    return source, library


def run_rustc(rustc, *arguments):
    result = subprocess.run(
        [rustc, "--edition=2021", "--target=x86_64-unknown-linux-gnu", "-C", "debuginfo=0",
         "-C", "overflow-checks=yes", *arguments],
        capture_output=True, timeout=75,
    )
    assert result.returncode == 0, result.stderr.decode()


def observe(alias):
    actual = {}
    for name, data, status, trace, expected in observations():
        outcome = subprocess.run([alias, str(status), trace], input=data, capture_output=True, timeout=15)
        assert (outcome.returncode, outcome.stdout, outcome.stderr) == (0, expected, b""), (name, outcome)
        actual[name] = dict(input=data.hex(), frame_status=status, callback_trace=trace,
                            stdout_bytes=len(outcome.stdout), stdout_sha256=digest(outcome.stdout),
                            stderr_bytes=len(outcome.stderr), process_exit=outcome.returncode)
    # Negative harness control: wrong asserted status/trace must fail the test root.
    case = next(iter(observations()))
    for status, trace in [(1, case[3]), (case[2], "")]:
        negative = subprocess.run([alias, str(status), trace], input=case[1], capture_output=True, timeout=15)
        assert negative.returncode != 0 and b"assertion" in negative.stderr
    return actual


def exercise(args):
    rustc = args.rustc.resolve(strict=True)
    assert digest_file(rustc) == RUSTC_HASH
    assert subprocess.check_output([rustc, "--version"], text=True).strip() == RUSTC_VERSION
    ios, stdio, owner = (receipt(path) for path in (args.linux_io, args.stdio, args.validator_leaves))
    assert ios["schema"] == "llmlang-linux-io-regeneration/v2"
    assert ios["publications"]["stdlib"]["version_hash"] == STDLIB
    assert stdio["schema"] == "llmlang-bootstrap-stdio-forward-regeneration/v1"
    validator, renderer = checked_parts(args.capture, owner)
    published = stdio["publication"]
    assert published["version_hash"] == VERSION and published["imports"] == {"stdlib:native_package": STDLIB}
    profiles = {}
    with tempfile.TemporaryDirectory(prefix="llmlang-detached-frame-") as temporary:
        work = Path(temporary)
        with capture_emission(work, str(rustc)) as captured_stdio, session(
            args.daemon, work / "catalog", "file", shutdown_timeout=60,
        ) as client:
            tables = import_exact(client, args.linux_io, args.stdio, ios, stdio)
            stale = reject_stale_import(client)
            for level in (0, 3):
                path = work / f"O{level}"
                path.mkdir()
                expected = published["build_inputs"][str(level)]
                captured_stdio.unlink(missing_ok=True)
                artifact = build_input(client, published, level, expected)
                assert artifact["build_inputs"] == expected
                replay = check_returning_io(captured_stdio.read_bytes(), artifact, published, ios)
                symbols = typed_symbol_selection(published, artifact)
                wrong = dict(artifact["exports"])
                wrong[f"{STDIO}.stdin"], wrong[f"{STDIO}.stdout"] = symbols["stdout"], symbols["stdin"]
                try:
                    typed_symbol_selection(published, {**artifact, "exports": wrong})
                except ValueError:
                    pass
                else:
                    raise AssertionError("same-signature I/O swap accepted")

                checked = frame_source(symbols, tables, args.prepared_host)
                frame = path / "driver.rs"
                frame.write_bytes(checked + ROOT.encode())
                bridges = [
                    ("frame_validator", validator, """
pub fn observe_validate(bytes: &[u8], arity: u8) -> Result<bool, LlmlangError> {
    check_active_validator_candidate(bytes, arity)
}
"""),
                    ("frame_renderer", renderer, f"""
pub fn observe_render(bytes: &[u8], helper: bool, arity: u8) -> Result<Vec<u8>, LlmlangError> {{
    {RENDERER_LEAF}(bytes, helper, arity)
}}
"""),
                ]
                sources = [build_detached(rustc, path, name, data, bridge, level) for name, data, bridge in bridges]
                alias = path / "driver"
                run_rustc(rustc, "-C", f"opt-level={level}", "--extern", f"llmlang_native={artifact['artifact']}",
                          "--extern", f"frame_validator={sources[0][1]}", "--extern", f"frame_renderer={sources[1][1]}",
                          str(frame), "-o", str(alias))
                profiles[f"O{level}"] = {
                    "cases": observe(alias),
                    "stdio_build_inputs_sha256": digest(json.dumps(expected, sort_keys=True, separators=(",", ":")).encode()),
                    "stdio_rust_sha256": replay["generated_source_sha256"],
                    "driver_sha256": digest(frame.read_bytes()),
                    "checked_wrapper_prefix_sha256": digest(checked),
                    "validator_translation_sha256": digest(sources[0][0].read_bytes()),
                    "renderer_translation_sha256": digest(sources[1][0].read_bytes()),
                }
                print(f"O{level}: bounded real-pipe observations passed", file=sys.stderr, flush=True)
    cases_o0 = profiles["O0"].pop("cases")
    assert cases_o0 == profiles["O3"].pop("cases")
    return {
        "schema": "llmlang-detached-frame-composition/v1",
        "scope": "real selected Linux I/O and detached native callbacks on bounded cases with successful allocation",
        "target": {"arch": "x86_64", "os": "linux"},
        "rustc": {"version": RUSTC_VERSION, "executable_sha256": RUSTC_HASH},
        "executables": {
            "daemon": {"sha256": digest_file(args.daemon), "source_revision": None},
            "capture_server_test": {"sha256": digest_file(args.server_test), "source_revision": None},
        },
        "validator_leaves_owner": LEAF_VERSION,
        "original_frame": ARCHIVE_FRAME, "prepared_source_sha256": PREPARED_SOURCE,
        "validator_source_sha256": VALIDATOR_SOURCE, "validator_query": VALIDATOR_QUERY,
        "validator_providers": owner["provider_pins"],
        "renderer_source_sha256": RENDERER_SOURCE, "renderer_query": RENDERER_QUERY,
        "renderer_vector_providers": list(VECTORS),
        "stdlib_version": STDLIB, "stdio_version": VERSION, "stdio_symbols": symbols,
        "rejected_controls": {
            "stale_io_selection": stale, "same_signature_acquisition_swap": True,
            "wrong_frame_status": True, "wrong_callback_trace": True,
        },
        "profiles": profiles, "cases_per_profile": cases_o0,
    }


def digest_file(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def main():
    if capture := os.environ.get(CAPTURE_ENV):
        capture_rustc(Path(capture), Path(os.environ[RUSTC_ENV]), sys.argv[1:])
    parser = argparse.ArgumentParser(description=__doc__)
    for name, help_text in (
        ("daemon", "existing unified-conformance daemon"),
        ("server-test", "server test executable used to produce the captures"),
        ("rustc", "pinned Rust 1.85.1 executable"),
        ("linux-io", "combined Linux I/O and vector receipt directory"),
        ("stdio", "retained four-export stdio publication directory"),
        ("prepared-host", "retained projected-host comparison source and receipt directory"),
        ("validator-leaves", "retained 26-row owner receipt directory"),
        ("capture", "validator and renderer Rust captures and test logs"),
    ):
        parser.add_argument("--" + name, type=Path, required=True, help=help_text)
    args = parser.parse_args()
    args.daemon = args.daemon.resolve(strict=True)
    print(json.dumps(exercise(args), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
