"""Compile the exact authenticated Hello World entry with an authored projector.

Pipe the authored reader's selected-fields output into the projector:
    hello-reader ... | projector project-example-entry SNAPSHOT IMPL CONTRACT SIGNATURE BUILTIN STDLIB

The proof builds a dedicated Stage 0-produced projector. It compares the
emitted programs with the pinned native seed and leaves the v22 self-source
compiler dispatch intact.
"""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tempfile
from unittest.mock import patch

from bootstrap import hello_world_fields as fields, seed_suite
from bootstrap.native_example_cases import observe_cases, read_cases
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, require

PROFILE = "bootstrap_hello_projector"
DEPS = tuple(seed_suite.SNAPSHOTS[name] for name in ("builtin", "stdlib"))
PROJECT = ("project-example-entry", fields.SNAPSHOT, fields.IMPLEMENTATION, fields.CONTRACT, fields.SIGNATURE, *DEPS)
FIELD_SIZE = 539

# The stdin carrier is shared by the exact profile and the isolated grammar probe.
READ = r'''
    let mut stdin = match stdlib::io::stdin() {
        Ok(file) => file, Err(_) => return 2,
    };
    let mut input = [0_u8; 540];
    let mut used: Usize = 0;
    loop {
        match stdlib::io::read(&mut stdin, &mut input[used..]) {
            Ok(constant::stdlib::ReadOutcome::Bytes(count)) => {
                used += count as Usize;
                if used == slice::len(input) { return 1; }
            }
            Ok(constant::stdlib::ReadOutcome::Eof) => break,
            Err(constant::stdlib::IoError::Interrupted) => continue,
            _ => return 2,
        }
    }
'''

AUTHENTICATE = r'''
    if used != 539 { return 1; }
    let mut digest = [0_u8; 32];
    if !call("@SHA@", "@PLAIN@", &input[..used], &mut digest[..])
        || &digest[..] != @DIGEST@ { return 1; }
    let mut spans = [0usize; 16];
    let mut offset: Usize = 0;
    let mut field: Usize = 0;
    while field < 8 {
        if offset + 4 > used { return 1; }
        let size = (input[offset] as Usize) | ((input[offset + 1] as Usize) << 8)
            | ((input[offset + 2] as Usize) << 16) | ((input[offset + 3] as Usize) << 24);
        offset += 4;
        if size > used - offset { return 1; }
        spans[field * 2] = offset;
        offset += size;
        spans[field * 2 + 1] = offset;
        field += 1;
    }
    if offset != used || &input[spans[0]..spans[1]] != &args[2][..]
        || &input[spans[4]..spans[5]] != &args[3][..]
        || &input[spans[6]..spans[7]] != &args[4][..]
        || spans[8] != spans[9] || spans[10] != spans[11]
        || &input[spans[12]..spans[13]] != &args[4][..]
        || &input[spans[14]..spans[15]] != b"() -> ExitStatus" { return 1; }
    let source = &input[spans[2]..spans[3]];
'''

# These tokens recognize a bounded canonical source form. Its operands
# are a byte literal and three single-digit ExitStatus values.
OPEN = '{\n    let mut output = match stdlib::io::stdout() {\n        Ok(file) => file,\n        Err(_) => return '
WRITE = ',\n    };\n    match stdlib::io::write_all(&mut output, &b"'
OK_STATUS = '"[..]) {\n        Ok(()) => '
ERR_STATUS = ',\n        Err(_) => '
END = ',\n    }\n}\n'

# Linux x86-64 stdlib stdout acquires an owned writable duplicate. File's
# Write implementation sends the bytes without a stdout buffering layer.
RUST_OPEN = '''use std::io::Write;
use std::os::fd::FromRawFd;

extern "C" { fn fcntl(fd: i32, cmd: i32, ...) -> i32; }

fn stdout() -> Option<std::fs::File> {
    const F_DUPFD_CLOEXEC: i32 = 1030;
    const F_GETFL: i32 = 3;
    const O_PATH: i32 = 0x200000;
    // A successful duplication transfers ownership of a fresh descriptor.
    let fd = unsafe { fcntl(1, F_DUPFD_CLOEXEC, 3i32) };
    if fd < 0 { return None; }
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    let flags = unsafe { fcntl(fd, F_GETFL) };
    if flags < 0 || flags & O_PATH != 0 || !matches!(flags & 3, 1 | 2) {
        return None;
    }
    Some(file)
}

fn entry() -> i32 {
    let Some(mut output) = stdout() else { return '''
RUST_WRITE = '; };\n    let written = output.write_all(b"'
RUST_MATCH = '");\n    match written {\n        Ok(()) => '
RUST_END = ',\n    }\n}\nfn main() { std::process::exit(entry()); }\n'

LOWER = r'''
    let open = @OPEN@;
    let write = @WRITE@;
    let ok_status = @OK_STATUS@;
    let err_status = @ERR_STATUS@;
    let end = @END@;
    let length = slice::len(source);
    let mut i = slice::len(open);
    if length <= i || &source[..i] != open { return 1; }
    let open_error = source[i];
    i += 1;
    if length - i < slice::len(write) || &source[i..i + slice::len(write)] != write { return 1; }
    i += slice::len(write);
    let mut value = [0_u8; 128];
    let mut count: Usize = 0;
    while i < length && source[i] != b'"' {
        if count == slice::len(value) { return 1; }
        let mut byte = source[i];
        i += 1;
        if byte == 92 {
            if i == length { return 1; }
            byte = match source[i] {
                b'n' => 10,
                b'r' => 13,
                b't' => 9,
                b'0' => 0,
                92 => 92,
                b'"' => 34,
                _ => return 1,
            };
            i += 1;
        } else if byte < 32 || byte > 126 {
            return 1;
        }
        value[count] = byte;
        count += 1;
    }
    if length - i <= slice::len(ok_status) || &source[i..i + slice::len(ok_status)] != ok_status { return 1; }
    i += slice::len(ok_status);
    let ok = source[i];
    i += 1;
    if length - i <= slice::len(err_status) || &source[i..i + slice::len(err_status)] != err_status { return 1; }
    i += slice::len(err_status);
    let write_error = source[i];
    i += 1;
    if &source[i..] != end || open_error < b'0' || open_error > b'9'
        || ok < b'0' || ok > b'9' || write_error < b'0' || write_error > b'9' { return 1; }

    let mut output = stdlib::to_vec(@RUST_OPEN@);
    stdlib::push_value(output, open_error);
    stdlib::extend_from_slice(output, @RUST_WRITE@);
    let digits = b"0123456789abcdef";
    let mut byte: Usize = 0;
    while byte < count {
        let octet = value[byte];
        stdlib::extend_from_slice(output, b"\\x");
        stdlib::push_value(output, digits[(octet >> 4) as Usize]);
        stdlib::push_value(output, digits[(octet & 15) as Usize]);
        byte += 1;
    }
    stdlib::extend_from_slice(output, @RUST_MATCH@);
    stdlib::push_value(output, ok);
    stdlib::extend_from_slice(output, b",\n        Err(_) => ");
    stdlib::push_value(output, write_error);
    stdlib::extend_from_slice(output, @RUST_END@);
    call("@WRITE_FIELDS@", "@PLAIN@", &output[..])
'''


def entry(rows, *, grammar_probe=False):
    pins = {}
    for label, helper in (("SHA", "SHA"), ("WRITE_FIELDS", "WRITE")):
        pins[label], = (key for key, (signature, _) in rows.items() if signature == fields.HELPERS[helper])
    grammar = {key: f"&b{json.dumps(globals()[key])}[..]" for key in
               ("OPEN", "WRITE", "OK_STATUS", "ERR_STATUS", "END", "RUST_OPEN", "RUST_WRITE", "RUST_MATCH", "RUST_END")}
    authentication = "    let source = &input[..used];\n" if grammar_probe else AUTHENTICATE
    cli = ("    if slice::len(args) != 0 { return 1; }\n" if grammar_probe else
           f"    if slice::len(args) != {len(PROJECT)} {{ return 1; }}\n" +
           "".join(f"    if &args[{i}][..] != b{json.dumps(pin)} {{ return 1; }}\n" for i, pin in enumerate(PROJECT)))
    body = "{\n" + cli + READ + authentication + LOWER + "\n}"
    for key, value in (grammar | pins | {"PLAIN": fields.PLAIN, "DIGEST": fields.literal(bytes.fromhex(fields.FIELD_SHA))}).items():
        body = body.replace(f"@{key}@", value)
    return body


def make_artifacts(run, args, source, rows, profile, levels, *, grammar_probe=False):
    packages, snapshot = fields.publish(run, args.checkout, args.server, source,
                                        entry(rows, grammar_probe=grammar_probe), rows, profile=profile)
    bundle = run.root / "bundle"
    seed_suite.write_bundle(bundle, packages, profile, seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {profile: snapshot})
    rust = run.root / "authored-projector.rs"
    run.emit("emit-projector", args.stage0, bundle, rust)
    binaries = {level: run.root / f"projector-O{level}" for level in levels}
    for level, artifact in binaries.items():
        link(run, args, rust, artifact, level)
    return binaries, {"snapshot": snapshot, "rust_sha256": digest(rust), "commands": run.commands}


def link(run, args, source, output, level):
    run.command(f"link-{output.name}", args.rustc, "--edition=2021", "--target", TARGET, "-C",
                f"linker={args.linker}", "-C", "overflow-checks=yes", "-C", f"opt-level={level}", source, "-o", output)


def live_project(reader_argv, producer, run):
    with tempfile.TemporaryFile() as diagnostics:
        reader = subprocess.Popen(reader_argv, stdout=subprocess.PIPE, stderr=diagnostics,
                                  cwd=run.root, env=run.environment)
        try:
            with reader.stdout:
                result = subprocess.run([producer, *PROJECT], stdin=reader.stdout, capture_output=True,
                                        cwd=run.root, env=run.environment, timeout=20)
            require(reader.wait(timeout=20) == 0 and diagnostics.tell() == 0, "authored reader refused package")
            require(result.returncode == 0 and not result.stderr and result.stdout, "projector refused authenticated fields")
            return result.stdout
        finally:
            if reader.poll() is None:
                reader.kill()
                reader.wait()


def native_reference(run, args, source, cases):
    from mcp_e2e import server, shutdown_suite_daemons

    with patch.dict("os.environ", run.environment, clear=True):
        try:
            with server(args.server, run.root / "native-state") as client:
                for name in seed_suite.DEPENDENCIES:
                    imported = client.call("import_package", {"path": str(source / seed_suite.PACKAGES / name)})
                    require(imported["snapshot_id"] == seed_suite.SNAPSHOTS[name], "wrong native dependency")
                imported = client.call("import_package", {"path": str(source / fields.EXAMPLE)})
                require(imported["snapshot_id"] == fields.SNAPSHOT, "wrong native Hello World snapshot")
                result = client.call("build_package", {"snapshot_id": fields.SNAPSHOT, "target": "linux-x86_64",
                                                       "optimize": False})
                artifact = Path(result["artifact"])
                return {"sha256": digest(artifact), "cases": observe_cases(artifact, cases, run.root)}
        finally:
            shutdown_suite_daemons()


def verify(args):
    proof = args.reader_receipt.absolute()
    require(digest(proof) == args.reader_receipt_sha256, "reader receipt differs from pin")
    evidence = json.loads(proof.read_bytes())
    require(evidence["scope"] == "exact-hello-world-authored-field-admission"
            and (evidence["source"], evidence["tree"], evidence["snapshot"]) == (fields.SOURCE, fields.TREE, fields.SNAPSHOT)
            and tuple(evidence["ordered_dependency_snapshots"]) == DEPS, "reader receipt uses different pins")
    args.checkout = args.checkout.resolve(strict=True)
    output = args.output.resolve()
    require(not output.is_relative_to(args.checkout), "proof output must be outside checkout")
    run = Run(output, output)
    for label in ("stage0", "server", "rustc", "linker", "z3"):
        binary = executable(getattr(args, label))
        require(digest(binary) == getattr(args, f"{label}_sha256"), f"{label} differs from pin")
        setattr(args, label, binary)
    run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    git = executable(Path("/usr/bin/git"))
    require(run.command("source-tree", git, "-C", args.checkout, "rev-parse", f"{fields.SOURCE}^{{tree}}")
            .stdout.strip().decode() == fields.TREE, "wrong pinned source tree")
    source = run.root / "source"
    source.mkdir()
    paths = [fields.EXAMPLE, *(seed_suite.PACKAGES / name for name in seed_suite.DEPENDENCIES)]
    fields.archive(args.checkout, fields.SOURCE, paths, source)
    fields.archive(args.checkout, fields.READER, [seed_suite.PACKAGES / "bootstrap_spg_framing"], source)
    rows = fields.reader_rows(source)
    binaries, compiler = make_artifacts(run, args, source, rows, PROFILE, (0, 3))
    package = source / fields.EXAMPLE
    cases = read_cases(package)
    native = native_reference(run, args, source, cases)
    require(all(case["matched"] for case in native["cases"]), "pinned native seed failed Hello World cases")
    levels, expected_rust = {}, None
    for level, producer in binaries.items():
        label = f"O{level}"
        reader = executable(proof.with_name(f"hello-reader-{label}"))
        require(digest(reader) == evidence["levels"][label]["elf_sha256"], "authored reader ELF differs")
        read = (reader, "selected-fields", package, f"{fields.NAME}.main", fields.SNAPSHOT, fields.IMPLEMENTATION,
                fields.CONTRACT, fields.SIGNATURE, source / seed_suite.PACKAGES)
        product = live_project(read, producer, run)
        rust = output / f"hello-{label}.rs"
        rust.write_bytes(product)
        if expected_rust is None:
            expected_rust = product
        require(product == expected_rust, "projectors disagree on emitted Rust")
        artifact = output / f"hello-{label}"
        link(run, args, rust, artifact, level)
        observed = observe_cases(artifact, cases, run.root)
        require(observed == native["cases"], "Hello World process observations differ from native seed")
        reference = run.command(f"reader-control-{label}", *read).stdout
        require(len(reference) == FIELD_SIZE and sha256(reference).hexdigest() == fields.FIELD_SHA, "unexpected fields")
        controls = {
            "empty": (PROJECT, b""),
            "short": (PROJECT, reference[:-1]),
            "overflow": (PROJECT, reference + b"\x00"),
            "bad-length": (PROJECT, b"\xff" * 4 + reference[4:]),
            "changed-body": (PROJECT, reference[:142] + bytes([reference[142] ^ 1]) + reference[143:]),
            "wrong-mode": (("project-launcher-projector", *PROJECT[1:]), reference),
            "wrong-snapshot": ((PROJECT[0], "0" * 64, *PROJECT[2:]), reference),
            "wrong-implementation": ((*PROJECT[:2], "0" * 64, *PROJECT[3:]), reference),
            "wrong-contract": ((*PROJECT[:3], "0" * 64, *PROJECT[4:]), reference),
            "wrong-signature": ((*PROJECT[:4], "0" * 64, *PROJECT[5:]), reference),
            "wrong-dependency-order": ((*PROJECT[:-2], *reversed(DEPS)), reference),
        }
        for name, (argv, payload) in controls.items():
            fixture = output / f"{name}.frame"
            fixture.write_bytes(payload)
            refused = run.command(f"{name}-{label}", producer, *argv, stdin_path=fixture, exit_status=1)
            require(not (refused.stdout or refused.stderr), f"{name}: refusal emitted bytes")
        levels[label] = {"producer_sha256": digest(producer), "rust_sha256": digest(rust),
                         "program_sha256": digest(artifact), "fields_sha256": fields.FIELD_SHA,
                         "reader_sha256": digest(reader), "cases": observed, "refusals": list(controls)}

    probe_run = Run(output / "grammar-probe", output / "grammar-probe")
    probe_run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    probes, probe_info = make_artifacts(probe_run, args, source, rows, PROFILE + "_probe", (0,), grammar_probe=True)
    syntax = output / "different-operands.body"
    syntax.write_text(OPEN + "7" + WRITE + r'X\"\0\\\t' + OK_STATUS + "4" + ERR_STATUS + "6" + END)
    projected = run.command("lower-different-operands", probes[0], stdin_path=syntax)
    require(not projected.stderr and all(token in projected.stdout for token in
            (br'b"\x58\x22\x00\x5c\x09"', b"return 7;", b"Ok(()) => 4,", b"Err(_) => 6,")),
            "source operands did not determine Rust")
    alternate_rust = output / "different-operands.rs"
    alternate_rust.write_bytes(projected.stdout)
    alternate = output / "different-operands"
    link(run, args, alternate_rust, alternate, 0)
    observed = run.command("run-different-operands", alternate, exit_status=4)
    require(observed.stdout == b'X"\x00\\\t' and not observed.stderr, "different operands produced wrong bytes")
    syntax = output / "unsupported-escape.body"
    syntax.write_text(OPEN + "7" + WRITE + r'\q' + OK_STATUS + "4" + ERR_STATUS + "6" + END)
    refused = run.command("refuse-unsupported-byte-escape", probes[0], stdin_path=syntax, exit_status=1)
    require(not (refused.stdout or refused.stderr), "unsupported grammar emitted Rust")
    report = output / "hello-projector.json"
    report.write_text(json.dumps({"scope": "hello-world-stage0-produced-authored-projector",
                                  "source": fields.SOURCE, "reader_receipt_sha256": args.reader_receipt_sha256,
                                  "tool_sha256": {label: digest(getattr(args, label))
                                                  for label in ("stage0", "server", "rustc", "linker", "z3")},
                                  "compiler": compiler, "native_reference": native, "levels": levels,
                                  "grammar_probe": probe_info, "commands": run.commands}, indent=2) + "\n")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    for name in ("reader-receipt", "stage0", "server", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", required=True, type=Path)
        parser.add_argument(f"--{name}-sha256", required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        raise SystemExit(str(error)) from error
