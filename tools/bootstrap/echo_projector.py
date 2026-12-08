"""Lower the authenticated Echo entry using a separate LLMLang-authored projector."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

import bootstrap
import bootstrap_conformance as conformance
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, native_artifact, require

bootstrap.__path__.append(str(Path(__file__).resolve().parent))
from bootstrap import echo_fields as fields


PROFILE = "bootstrap_echo_projector"
PROJECT = ("project-echo-entry", *fields.PINS[2:], *(pins[1] for pins in fields.DEPENDENCIES.values()))
SIZE = 629
TOOLS = {
    "stage0": "d5d91894afd9332fd5b0dc45293824f580d8245f9a9239d4d3e63bb222145804",
    "server": "9b28b41e54bbc29c1ade531c29d1a918ff5a7534d068ceb8f687614f43cd8f5a",
    "rustc": fields.RUSTC, "linker": fields.LINKER,
    "z3": "1cc0766515f49af2b79d2243685f496814b0feb9ceab28744cfecdbf7c5f5d9c",
}
SUPPORT = {
    "hello_world_fields.py": "59c0c03be2ae641a1448cede79f9b17d8661763c0e46e35891a2fa2744976741",
    "seed_suite.py": "7a45f2c49169ec344ac8f5d5be0c0a4d2ce926c14e00e4185f89e6190f917c44",
    "native_example_cases.py": "e733818db734fac7d67873c0e0eab13a9b277f8d98070b47e7b857808ad3bcc2",
}
TOKENS = (
    "{\n    let mut output = stdlib::join(args, ",
    ");\n    stdlib::push_value(output, ",
    ");\n    let mut stream = match stdlib::io::stdout() {\n        Ok(file) => file,\n        Err(_) => return ",
    ",\n    };\n    match stdlib::io::write_all(&mut stream, &output[..]) {\n        Ok(()) => ",
    ",\n        Err(_) => ",
    ",\n    }\n}\n",
)
RUST_TOKENS = (
    '''use std::io::Write;
use std::os::fd::FromRawFd;
use std::os::unix::ffi::OsStringExt;

extern "C" { fn fcntl(fd: i32, cmd: i32, ...) -> i32; }

fn stdout() -> Option<std::fs::File> {
    const F_DUPFD_CLOEXEC: i32 = 1030;
    const F_GETFL: i32 = 3;
    const O_PATH: i32 = 0x200000;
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
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(OsStringExt::into_vec).collect();
    let size = args.iter().try_fold(args.len().saturating_sub(1), |size, arg| size.checked_add(arg.len()));
    let Some(size) = size.and_then(|size| size.checked_add(1)) else { std::process::abort() };
    let mut output = Vec::new();
    if output.try_reserve_exact(size).is_err() { std::process::abort(); }
    for (index, arg) in args.iter().enumerate() {
        if index != 0 { output.push(''',
    '''); }
        output.extend_from_slice(arg);
    }
    output.push(''',
    ");\n    let Some(mut stream) = stdout() else { return ",
    "; };\n    match stream.write_all(&output) {\n        Ok(()) => ",
    ",\n        Err(_) => ",
    ",\n    }\n}\nfn main() { std::process::exit(entry()); }\n",
)
READ = r'''
    let mut stdin = match stdlib::io::stdin() { Ok(file) => file, Err(_) => return 2 };
    let mut input = [0_u8; 630];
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
AUTH = r'''
    if used != 629 { return 1; }
    let mut digest = [0_u8; 32];
    if !call("@SHA@", "@PLAIN@", &input[..used], &mut digest[..]) || &digest[..] != @DIGEST@ { return 1; }
    let mut spans = [0usize; 16];
    let mut offset: Usize = 0;
    let mut field: Usize = 0;
    while field < 8 {
        if used - offset < 4 { return 1; }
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
        || &input[spans[14]..spans[15]] != b"(args: LaunchArgs) -> ExitStatus" { return 1; }
    let source = &input[spans[2]..spans[3]];
'''
LOWER = r'''
    let grammar = [@TOKENS@];
    let mut operands = [0u8; 5];
    let mut offset: Usize = 0;
    let mut part: Usize = 0;
    let length = slice::len(source);
    while part < 6 {
        let token = grammar[part];
        let size = slice::len(token);
        if size > length - offset || &source[offset..offset + size] != token { return 1; }
        offset += size;
        if part < 2 {
            if length - offset < 4 || &source[offset..offset + 2] != &b"b'"[..] { return 1; }
            offset += 2;
            let mut byte = source[offset];
            offset += 1;
            if byte == 92 {
                if offset == length { return 1; }
                byte = match source[offset] {
                    b'n' => 10, b'r' => 13, b't' => 9, b'0' => 0,
                    39 => 39, 92 => 92, _ => return 1,
                };
                offset += 1;
            } else if byte < 32 || byte > 126 || byte == 39 {
                return 1;
            }
            if offset == length || source[offset] != 39 { return 1; }
            operands[part] = byte;
            offset += 1;
        } else if part < 5 {
            if offset == length || source[offset] < b'0' || source[offset] > b'9' { return 1; }
            operands[part] = source[offset];
            offset += 1;
        }
        part += 1;
    }
    if offset != length { return 1; }
    let fragments = [@RUST_TOKENS@];
    let hex = b"0123456789abcdef";
    let mut output = stdlib::to_vec(fragments[0]);
    part = 0;
    while part < 5 {
        let byte = operands[part];
        if part < 2 {
            stdlib::extend_from_slice(output, b"0x");
            stdlib::push_value(output, hex[(byte >> 4) as Usize]);
            stdlib::push_value(output, hex[(byte & 15) as Usize]);
            stdlib::extend_from_slice(output, b"u8");
        } else {
            stdlib::push_value(output, byte);
        }
        stdlib::extend_from_slice(output, fragments[part + 1]);
        part += 1;
    }
    call("@WRITE@", "@PLAIN@", &output[..])
'''


def body(support, rows, *, probe=False):
    sha, = (key for key, (sig, _) in rows.items() if sig == support.HELPERS["SHA"])
    write, = (key for key, (sig, _) in rows.items() if sig == support.HELPERS["WRITE"])
    cli = "    if slice::len(args) != 0 { return 1; }\n" if probe else (
        f"    if slice::len(args) != {len(PROJECT)} {{ return 1; }}\n"
        + "".join(f"    if &args[{i}][..] != b{json.dumps(pin)} {{ return 1; }}\n" for i, pin in enumerate(PROJECT))
    )
    auth = "    let source = &input[..used];\n" if probe else AUTH
    text = "{\n" + cli + READ + auth + LOWER + "\n}"
    values = {"SHA": sha, "WRITE": write, "PLAIN": support.PLAIN, "DIGEST": support.literal(bytes.fromhex(fields.FIELD_SHA)),
              "TOKENS": ", ".join(support.literal(x.encode()) for x in TOKENS),
              "RUST_TOKENS": ", ".join(support.literal(x.encode()) for x in RUST_TOKENS)}
    for key, value in values.items():
        text = text.replace(f"@{key}@", value)
    return text


def link(run, args, source, elf, level):
    run.command(f"link-{elf.name}", args.rustc, "--edition=2021", "--target", TARGET,
                "-C", f"linker={args.linker}", "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
                source, "-o", elf)


def build_projectors(run, args, source, support, seed_suite, rows, levels, *, probe=False):
    profile = PROFILE + "_probe" if probe else PROFILE
    published, snapshot = support.publish(run, args.checkout, args.server, source, body(support, rows, probe=probe),
                                          rows, profile=profile)
    bundle = run.root / "bundle"
    seed_suite.write_bundle(bundle, published, profile, seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {profile: snapshot})
    rust = run.root / "authored-projector.rs"
    run.emit("stage0-projector", args.stage0, bundle, rust)
    binaries = {}
    for level in levels:
        artifact = run.root / f"projector-O{level}"
        link(run, args, rust, artifact, level)
        binaries[level] = artifact
    return binaries, {"snapshot": snapshot, "rust_sha256": digest(rust)}


def native_seeds(run, args, source, cases, observe):
    from mcp_e2e import server, shutdown_suite_daemons

    with patch.dict("os.environ", run.environment, clear=True):
        try:
            with server(args.server, run.root / "native-state") as client:
                for name in ("builtin", "syscalls", "stdlib"):
                    imported = client.call("import_package", {"path": str(source / fields.PACKAGES / name)})
                    require(imported["snapshot_id"] == fields.DEPENDENCIES[name][1], f"{name}: native dependency differs")
                imported = client.call("import_package", {"path": str(source / fields.EXAMPLE)})
                require(imported["snapshot_id"] == fields.PINS[2], "native Echo snapshot differs")
                results = {}
                for level in (0, 3):
                    build = client.call("build_package", {"snapshot_id": fields.PINS[2], "target": "linux-x86_64",
                                                         "optimize": level == 3})
                    elf = Path(build["artifact"])
                    observed = observe(elf, cases, run.root)
                    require(all(case["matched"] for case in observed), f"native Echo O{level} failed its contracts")
                    results[level] = {"artifact": native_artifact(elf), "cases": observed}
                return results
        finally:
            shutdown_suite_daemons()


def live_projection(run, reader, source, producer):
    with tempfile.TemporaryFile() as errors:
        with subprocess.Popen([reader, *fields.invocation(source)], stdout=subprocess.PIPE, stderr=errors,
                              cwd=run.root, env=run.environment) as carrier:
            try:
                with carrier.stdout:
                    result = subprocess.run([producer, *PROJECT], stdin=carrier.stdout, capture_output=True,
                                            cwd=run.root, env=run.environment, timeout=20)
                require(carrier.wait(timeout=20) == 0 and errors.tell() == 0
                        and result.returncode == 0 and not result.stderr and result.stdout,
                        "authored projector rejected the admitted Echo package")
            finally:
                if carrier.poll() is None:
                    carrier.kill()
                    carrier.wait()
    return result.stdout


def negatives(run, producer, level, frame):
    controls = {
        "empty": (PROJECT, b""), "truncated": (PROJECT, frame[:-1]),
        "over-bound": (PROJECT, frame + b"\x00"),
        "bad-length": (PROJECT, b"\xff" * 4 + frame[4:]),
        "changed-body": (PROJECT, frame[:100] + bytes([frame[100] ^ 1]) + frame[101:]),
        "wrong-dependency-order": ((*PROJECT[:-3], *reversed(PROJECT[-3:])), frame),
    }
    for index, label in enumerate(("mode", "snapshot", "implementation", "contract", "signature",
                                   "builtin", "stdlib", "syscalls")):
        controls[f"wrong-{label}"] = ((*PROJECT[:index], "0" * 64, *PROJECT[index+1:]), frame)
    for name, (argv, data) in controls.items():
        path = run.root / f"{name}.frame"
        path.write_bytes(data)
        result = run.command(f"{name}-O{level}", producer, *argv, stdin_path=path, exit_status=1)
        require(not (result.stdout or result.stderr), f"{name}: refusal emitted bytes")
    return list(controls)


def grammar_probe(run, args, source, support, seed_suite, rows):
    probe_run = Run(run.root / "grammar", run.root / "grammar")
    probe_run.environment.update(run.environment)
    projectors, provenance = build_projectors(probe_run, args, source, support, seed_suite, rows, (0,), probe=True)
    sample = run.root / "alternate.body"
    operands = ("b':'", r"b'\t'", "7", "4", "6")
    sample.write_text("".join(token + operand for token, operand in zip(TOKENS, (*operands, ""), strict=True)))
    projected = run.command("alternate-operands", projectors[0], stdin_path=sample)
    require(not projected.stderr, "alternate grammar wrote diagnostics")
    rust = run.root / "alternate.rs"
    rust.write_bytes(projected.stdout)
    require(all(token in projected.stdout for token in
                (b"push(0x3au8)", b"push(0x09u8)", b"return 7;", b"Ok(()) => 4,", b"Err(_) => 6,")),
            "source operands were not projected")
    elf = run.root / "alternate"
    link(run, args, rust, elf, 0)
    probe = run.command("alternate-argv", elf, "", "x", "", exit_status=4)
    require(probe.stdout == b":x:\t" and not probe.stderr, "alternate operands changed behavior")
    sample.write_text(sample.read_text().replace(r"b'\t'", r"b'\q'"))
    result = run.command("bad-byte-escape", projectors[0], stdin_path=sample, exit_status=1)
    require(not (result.stdout or result.stderr), "bad escape emitted Rust")
    statuses = {}
    for device, mode, status in (("/dev/null", "rb", 7), ("/dev/full", "wb", 6)):
        with open(device, mode) as sink:
            rejected = subprocess.run([elf, "x"], stdout=sink, stderr=subprocess.PIPE, env=run.environment,
                                      cwd=run.root, timeout=10)
        require(rejected.returncode == status and not rejected.stderr, f"{device}: alternate exit operand differs")
        statuses[device] = status
    return {**provenance, "commands": probe_run.commands, "alternate_sink_statuses": statuses}


def verify(args):
    helpers = args.helper_checkout.resolve(strict=True) / "tools/bootstrap"
    for name, expected in SUPPORT.items():
        require(digest(helpers / name) == expected, f"{name}: helper differs from pin")
    require(Path(conformance.__file__).resolve() == helpers.parent / "bootstrap_conformance.py"
            and digest(Path(conformance.__file__)) == "ba85407c45448d543a789cdf62941fd02a13df94ac2e3d368ce70dd6aced7d01",
            "shared bootstrap runner differs from pin")
    from bootstrap import hello_world_fields as support, seed_suite
    from bootstrap.native_example_cases import observe_cases, read_cases

    args.checkout = args.checkout.resolve(strict=True)
    receipt_path = args.admission_receipt.resolve(strict=True)
    require(digest(receipt_path) == args.admission_sha256, "admission receipt differs from pin")
    admission = json.loads(receipt_path.read_bytes())
    require(admission["scope"] == "exact-echo-package-field-admission"
            and admission["source"] == fields.SOURCE and admission["tree"] == fields.TREE
            and tuple(admission["entry_pins"]) == fields.PINS and admission["fields_sha256"] == fields.FIELD_SHA,
            "unexpected Echo admission profile")
    run = Run(args.output.resolve(), args.output.resolve())
    for label, pin in TOOLS.items():
        tool = executable(getattr(args, label))
        require(digest(tool) == pin, f"{label}: tool differs from pin")
        setattr(args, label, tool)
    run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    source = fields.load_frozen(run, args.checkout)
    support.archive(args.helper_checkout, support.READER, [fields.PACKAGES / "bootstrap_spg_framing"], source)
    rows = support.reader_rows(source)
    projectors, producer_evidence = build_projectors(run, args, source, support, seed_suite, rows, (0, 3))
    cases = read_cases(source / fields.EXAMPLE)
    require(len(cases) == 9, "unexpected checked-in Echo process-case count")
    seeds = native_seeds(run, args, source, cases, observe_cases)
    levels = {}
    canonical_rust = None
    for level, projector in projectors.items():
        label = f"O{level}"
        reader = executable(receipt_path.with_name(f"echo-fields-{label}"))
        require(digest(reader) == admission["levels"][label]["elf"]["sha256"], "admission ELF differs")
        rust_bytes = live_projection(run, reader, source, projector)
        if canonical_rust is None:
            canonical_rust = rust_bytes
        require(rust_bytes == canonical_rust, "projectors disagree on complete Rust")
        rust = run.root / f"echo-{label}.rs"
        rust.write_bytes(rust_bytes)
        elf = run.root / f"echo-{label}"
        link(run, args, rust, elf, level)
        observed = observe_cases(elf, cases, run.root)
        require(observed == seeds[level]["cases"], f"Echo {label} differs from native seed byte or exit observations")
        frame = run.command(f"admitted-frame-{label}", reader, *fields.invocation(source)).stdout
        require(len(frame) == SIZE and sha256(frame).hexdigest() == fields.FIELD_SHA, "admitted frame differs")
        levels[label] = {
            "projector": native_artifact(projector), "reader": native_artifact(reader), "program": native_artifact(elf),
            "emitted_rust_sha256": digest(rust), "cases": observed, "refusals": negatives(run, projector, level, frame),
        }
    report = run.root / "echo-projector.json"
    report.write_text(json.dumps({
        "scope": "pinned-echo-stage0-produced-authored-projector",
        "source": fields.SOURCE, "admission_receipt_sha256": args.admission_sha256,
        "projector": producer_evidence, "native_seeds": seeds, "levels": levels,
        "grammar_probe": grammar_probe(run, args, source, support, seed_suite, rows),
        "tools": TOOLS, "commands": run.commands,
    }, indent=2, sort_keys=True) + "\n")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "helper-checkout", "output", "admission-receipt", *TOOLS):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--admission-sha256", required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
