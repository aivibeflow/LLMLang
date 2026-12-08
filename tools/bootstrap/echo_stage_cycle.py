"""Regenerate Echo in both captured measured compiler generations and exercise the package CLI."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
from unittest.mock import patch

import bootstrap
import bootstrap_conformance as conformance
from bootstrap_conformance import BootstrapError, Run, digest, executable, native_artifact, require

bootstrap.__path__.append(str(Path(__file__).resolve().parent))
from bootstrap import echo_fields as echo, echo_projector as lowering

PROFILE = "bootstrap_echo_stage_projector"
SUPPORT_PINS = lowering.SUPPORT | {
    "hello_stage_cycle.py": "642a5106bc48da782fece006949c15b0ffd7b3bb3599998fd0013aa107a3270f",
    "hello_stage_transport.rs": "081a20bf732d8bdb6f3db71a8bd835fbb771f4b40bd746238debffb06854f9a3",
}
INPUT_PINS = {
    "cycle_receipt": "4cd57125356589ce831352be8be2728652fda1f4223dfdc734ebb5f06e7210ba",
    "frame_parity": "a0e5b42a688040141bdb14af958fc70ab8ede81f267cd0001303ce91df116194",
    "sha_rust": "b01059d58763a9af4df2000c6325aeee891b8982ea9d37985efa53751e334de0",
    "hello_receipt": "702235e52474a9b6292677380fb84047b1a62385eb7e8cb16a134ae1c93b3936",
    "echo_receipt": "3b0fc3621fa072431f9f57839c84ec54c3b865d459ed40f01ade5887de440a0e",
    "reader": "8eb5932d3dc835688a7132e600ec86c42845c7d8d81d435c5638024b865fea93",
    "observer": echo.OBSERVER,
    "server": lowering.TOOLS["server"], "rustc": echo.RUSTC, "linker": echo.LINKER, "z3": lowering.TOOLS["z3"],
}
TRANSPORT = Path(__file__).with_name("echo_stage_transport.rs")
REFUSE = 'return stdlib::to_vec(b"");'


def authored_echo(source, cycle, fields, rows, frame, records):
    inventory = [
        (f"{'root' if Path(path) == echo.EXAMPLE else Path(path).name}/{name}", size, checksum)
        for path, entries in echo.authority(source).items()
        for name, size, checksum in entries
    ]
    authority = sha256(b"".join(bytes.fromhex(pin) for _, _, pin in inventory)).digest()
    body = f'''{{
    if slice::len(input) == 0 {{ {REFUSE} }}
    if input[0] == b'A' {{
        if &input[1..] != {fields.literal(authority)} {{ {REFUSE} }}
        return stdlib::to_vec(b"A");
    }}
'''
    lz4, = (text for sig, text in rows.values() if sig == fields.HELPERS["LZ4"])
    lz4 = lz4[lz4.index("    let mut cursor:"):lz4.rindex("    false")]
    lz4 = "\n".join(line for line in lz4.split("\n") if not line.lstrip().startswith("//"))
    lz4 = lz4.replace("return false;", REFUSE).replace("output[", "raw[")
    lz4 = lz4.replace("return written == output_length && (!matched || literals >= 5);",
                      f"if written != output_length || (matched && literals < 5) {{ {REFUSE} }}\n"
                      "            complete = true;\n            break;")
    for role, (raw, tags) in zip("FS", records, strict=True):
        body += f'''    if input[0] == b'{role}' {{
        if slice::len(input) <= 49 {{ {REFUSE} }}
        let block = &input[49..];
        let output_length = {len(raw)}usize;
        let input_length = slice::len(block);
        let mut raw = [0_u8; {len(raw)}];
        let mut complete = false;
'''
        body += lz4 + f"        if !complete || written != output_length {{ {REFUSE} }}\n"
        body += '        let mut framed = stdlib::to_vec(b"");\n'
        for begin, stop in cycle.wire_spans(raw, tags):
            body += f'        stdlib::extend_from_slice(framed, {fields.literal(struct.pack("<I", stop - begin))});\n'
            if begin != stop:
                body += f"        stdlib::extend_from_slice(framed, &raw[{begin}..{stop}]);\n"
        body += "        return framed;\n    }\n"

    canonical_body_end = 73 + len(cycle.split_frame(frame)[1])
    body += f'''    if input[0] != b'L' || slice::len(input) != {len(frame) + 1} {{ {REFUSE} }}
    let source = &input[73..{canonical_body_end}];
'''
    lower = lowering.LOWER.replace("return 1;", REFUSE).replace("return 1,", REFUSE[:-1] + ",")
    lower = lower.replace('call("@WRITE@", "@PLAIN@", &output[..])', "output")
    lower = re.sub(r"stdlib::push_value\(output, ([^\n;]+)\);", r"stdlib::extend_from_slice(output, &[\1]);", lower)
    for name in ("TOKENS", "RUST_TOKENS"):
        pieces = ", ".join(f"&b{json.dumps(token)}[..]" for token in getattr(lowering, name))
        lower = lower.replace(f"@{name}@", pieces)
    return body + lower + "\n}", inventory


def echo_producer(source, pins, frame, body_size, fields):
    entry = b"\nfn main() -> std::process::ExitCode {"
    require(source.count(entry) == 1, "expected exactly one producer main")
    expected = ", ".join(f'b"{pin}".as_slice()' for pin in pins)
    route = f'''
fn main() -> std::process::ExitCode {{
    use std::io::{{Read, Write}};
    use std::os::unix::ffi::OsStringExt;
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(OsStringExt::into_vec).collect();
    if args.first().is_none_or(|arg| arg != b"project-echo-module") {{ return hello_or_original_producer(); }}
    if !args.iter().map(Vec::as_slice).eq([{expected}]) {{ return 1.into(); }}
    let mut frame = Vec::new();
    if std::io::stdin().take({len(frame) + 1}).read_to_end(&mut frame).is_err() {{ return 2.into(); }}
    let mut digest = [0; 32];
    if frame.len() != {len(frame)} || !llmlang_native::authenticated_sha256(&frame, &mut digest)
        || &digest[..] != {fields.literal(sha256(frame).digest())} {{ return 1.into(); }}
    let rust = lower_authenticated_source(&frame[72..{72 + body_size}], b"(input: ByteSlice) -> ByteVec");
    if rust.is_empty() {{ return 1.into(); }}
    if std::io::stdout().lock().write_all(&rust).is_err() {{ return 2.into(); }}
    0.into()
}}
'''
    return source.replace(entry, b"\nfn hello_or_original_producer() -> std::process::ExitCode {", 1) + route.encode()


def echo_launcher(hello, inventory, generated, header):
    marker = b"\nfn main() {"
    require(hello.count(marker) == 1 and generated.startswith(header), "unexpected launcher or Echo module form")
    roles = {"root/functions.dump": "F", "root/function_signatures.dump": "S"}
    files = ",\n".join(f'    ("{name}", {length}, b\'{roles.get(name, "-")}\')'
                       for name, length, _ in inventory)
    authority = f"\nconst ECHO_FILES: [(&str, usize, u8); {len(inventory)}] = [\n{files}\n];\n"
    authority += f"const ECHO_FRAME_SHA: [u8; 32] = {list(bytes.fromhex(echo.FIELD_SHA))};\n"
    module = b"mod echo_projector {\nuse super::{projector_append, projector_bytes};\npub(super) " + generated + b"\n}\n"
    return (hello.replace(marker, b"\nfn hello_or_original_main() {", 1)
            + authority.encode() + module + TRANSPORT.read_bytes()), module


def capture_input(run, path, expected):
    data = path.read_bytes()
    require(sha256(data).hexdigest() == expected, f"{path.name}: measured source differs")
    return data


def compiler_frames(run, parity, checkout):
    sys.path.insert(0, str(checkout / "draft/build/server/tests"))
    from bootstrap_scalar_own_launch_e2e import compiler_inputs

    original = compiler_inputs()
    require(original.keys() == parity.keys() and len(original) == 22, "compiler frame inventory differs")
    paths = {}
    for index, (name, (data, status)) in enumerate(original.items()):
        require(sha256(data).hexdigest() == parity[name]["stdin_sha256"] and status == parity[name]["status"],
                f"{name}: original frame pin differs")
        path = run.root / f"self-{index}.frame"
        path.write_bytes(data)
        paths[name] = path
    return paths


def check_published_frame(run, path, frame, observer):
    outputs = []
    for table in ("functions", "function_signatures"):
        data = (path / f"{table}.dump").read_bytes()
        result = subprocess.run([observer, table], input=data, capture_output=True, timeout=15,
                                cwd=run.root, env=run.environment)
        require(result.returncode == 0 and not result.stderr and result.stdout,
                f"bounded native observer refused {table}")
        outputs.append(result.stdout)
    require(b"".join(outputs) == frame, "published Echo row differs from independent observer bytes")


def verify(args):
    args.checkout = args.checkout.resolve(strict=True)
    support = args.checkout / "tools/bootstrap"
    for name, expected in SUPPORT_PINS.items():
        require(digest(support / name) == expected, f"{name}: read-only support differs")
    require(Path(conformance.__file__).resolve() == support.parent / "bootstrap_conformance.py"
            and digest(Path(conformance.__file__)) == "ba85407c45448d543a789cdf62941fd02a13df94ac2e3d368ce70dd6aced7d01",
            "shared bootstrap runner differs")
    from bootstrap import hello_stage_cycle as cycle, hello_world_fields as fields, hello_world_projector as hello, seed_suite
    from bootstrap.native_example_cases import observe_cases, read_cases

    run = Run(args.output.resolve(), args.output.resolve())
    args.captures = args.captures.resolve(strict=True)
    tool_names = ("reader", "observer", "server", "rustc", "linker", "z3")
    for name, pin in INPUT_PINS.items():
        path = getattr(args, name).resolve(strict=True)
        require(digest(executable(path) if name in tool_names else path) == pin, f"{name}: wrong pin")
        setattr(args, name, path)
    run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    cycle_evidence = json.loads(args.cycle_receipt.read_bytes())
    baseline = json.loads(args.echo_receipt.read_bytes())
    hello_evidence = json.loads(args.hello_receipt.read_bytes())
    require(hello_evidence["cycle_receipt_sha256"] == INPUT_PINS["cycle_receipt"], "Hello cycle lineage differs")
    require(run.command("cycle-tree", "/usr/bin/git", "-C", args.checkout, "rev-parse",
                        f"{cycle.CYCLE}^{{tree}}").stdout.strip().decode() == cycle.CYCLE_TREE, "cycle tree differs")

    source = echo.load_frozen(run, args.checkout)
    fields.archive(args.checkout, fields.SOURCE, [fields.EXAMPLE, echo.PACKAGES / "bootstrap_scalar"], source)
    fields.archive(args.checkout, fields.READER, [echo.PACKAGES / "bootstrap_spg_framing"], source)
    cycle.tracked_cycle(run, args, cycle_evidence, args.reader)
    lowerer = cycle_evidence["authenticated_source_rows"]["active-lowerer"]
    frozen = run.root / "v22-bundle"
    v22 = "a464fc9e37200ef96f923aac7ebcca3d9778d30bacacbb5e42c1401d321b37f8"
    seed_suite.write_bundle(frozen, source, "bootstrap_scalar", seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {"bootstrap_scalar": v22})
    old_lowerer = run.command("frozen-lowerer-fields", args.reader, "bundle-fields", frozen,
                              v22, "bootstrap_scalar", *lowerer["pins"][:3])
    require(not old_lowerer.stderr and sha256(old_lowerer.stdout).hexdigest() == lowerer["framed_row_sha256"],
            "frozen lowerer fields differ")

    hello_package = args.hello_receipt.parent / "portable-package"
    hello_frame, _ = cycle.selected_frame(hello_package)
    require(sha256(hello_frame).hexdigest() == hello_evidence["authored_source_row_sha256"],
            "Hello portable SPG differs")
    hello_parts = cycle.split_frame(hello_frame)
    hello_args = ("project-hello-module", hello_evidence["source_snapshot"],
                  hello_evidence["module_implementation"], fields.PLAIN, hello_parts[3].decode(), *hello.DEPS)
    hello_row = run.root / "hello.frame"
    hello_row.write_bytes(hello_frame)

    echo_frame, records = cycle.selected_frame(source / echo.EXAMPLE)
    require(sha256(echo_frame).hexdigest() == echo.FIELD_SHA, "canonical Echo frame differs")
    rows = fields.reader_rows(source)
    authored, inventory = authored_echo(source, cycle, fields, rows, echo_frame, records)
    with patch.object(cycle, "PROFILE", PROFILE):
        snapshot, implementation = cycle.publish_portable(run, args, source, authored)
    published = run.root / "portable-package"
    frame, _ = cycle.selected_frame(published)
    parts = cycle.split_frame(frame)
    require(0 < len(frame) <= 16_384 and parts[0] == implementation.encode() and parts[1] == authored.encode()
            and parts[2] == fields.PLAIN.encode() and parts[3] == parts[6]
            and not (parts[4] or parts[5]) and parts[7] == cycle.SIGNATURE.encode(),
            "published Echo module does not match the authored canonical row")
    check_published_frame(run, published, frame, args.observer)
    echo_row = run.root / "echo-module.frame"
    echo_row.write_bytes(frame)
    project = ("project-echo-module", snapshot, implementation, fields.PLAIN, parts[3].decode(),
               *(pins[1] for pins in echo.DEPENDENCIES.values()))

    parity = json.loads(args.frame_parity.read_bytes())["cases"]
    test_source = run.root / "cycle-tests"
    test_source.mkdir()
    fields.archive(args.checkout, cycle.CYCLE, [Path("draft/build/server/tests")], test_source)
    self_frames = compiler_frames(run, parity, test_source)
    package = source / echo.EXAMPLE
    hello_root = source / fields.EXAMPLE
    dependencies = source / echo.PACKAGES
    cases = read_cases(package)
    require(len(cases) == 9, "expected the nine checked-in Echo contracts")
    hello_cases = read_cases(hello_root)
    damaged = run.root / "damaged-echo"
    shutil.copytree(package, damaged)
    index = damaged / "bindings.index.json"
    index.write_bytes(index.read_bytes() + b" ")
    bad_dependencies = run.root / "bad-dependencies"
    shutil.copytree(dependencies, bad_dependencies)
    transitive = bad_dependencies / "syscalls/package.json"
    transitive.write_bytes(transitive.read_bytes().replace(b'"39"', b'"38"'))
    bad_frame = run.root / "corrupt-module.frame"
    bad_frame.write_bytes(frame[:-1] + bytes([frame[-1] ^ 1]))
    run.environment.update(LLMLANG_HELLO_DEPENDENCIES=str(dependencies), LLMLANG_ECHO_DEPENDENCIES=str(dependencies))

    passes = {}
    expected_module = None
    expected_rust = None
    for level in (0, 3):
        label = f"O{level}"
        proof = cycle_evidence["levels"][label]
        require(proof["authored_lowerer_carrier"]["reader_sha_source_rust_sha256"] == INPUT_PINS["sha_rust"],
                f"{label}: maintained reader SHA differs")
        shared = cycle.sha_archive(run, args, level)
        stdio = args.captures / (cycle.ARCHIVE + ("-opt.rlib" if level == 3 else ".rlib"))
        require(digest(stdio) == proof["host_link_inputs"]["stdio_archive_sha256"], f"{label}: stdio archive differs")
        native = baseline["native_seeds"][str(level)]
        native_elf = executable(args.echo_receipt.parent / "native-state/artifacts" / Path(native["artifact"]["path"]).name)
        require(digest(native_elf) == native["artifact"]["sha256"], f"{label}: native Echo executable differs")
        native_cases = observe_cases(native_elf, cases, run.root)
        require(native_cases == native["cases"] and all(case["matched"] for case in native_cases),
                f"{label}: native Echo outcomes differ")
        passes[label] = []
        for entry in proof["passes"]:
            number = entry["generation"]
            suffix = f"{label}-{number}"
            require(number == len(passes[label]) + 1, "unexpected measured generation")
            base_producer = capture_input(run, args.captures / f"producer-{suffix}.rs",
                                          entry["producer"]["assembled_rust_sha256"])
            base_launcher = capture_input(run, args.captures / f"compiler-{suffix}.rs",
                                          entry["launcher"]["assembled_rust_sha256"])
            producer_source = run.root / f"producer-{suffix}.rs"
            producer_source.write_bytes(echo_producer(cycle.producer_route(base_producer, hello_args, hello_frame,
                                                                          hello_parts),
                                                      project, frame, len(parts[1]), fields))
            producer = producer_source.with_suffix("")
            cycle.build(run, args, producer_source, producer, level, (f"llmlang_native={shared}",))
            require(digest(producer) not in set(proof["retired_seed_elf_sha256"]), "retired seed in measured producer")
            generated_echo = run.command(f"regenerate-echo-{suffix}", producer, *project, stdin_path=echo_row)
            generated_hello = run.command(f"regenerate-hello-{suffix}", producer, *hello_args, stdin_path=hello_row)
            require(generated_echo.stdout and not generated_echo.stderr and not generated_hello.stderr,
                    f"{suffix}: invalid regenerated module streams")
            require(sha256(generated_hello.stdout).hexdigest()
                    == hello_evidence["passes"][label][number - 1]["regenerated_module_sha256"],
                    f"{suffix}: regenerated Hello changed")
            if expected_module is None:
                expected_module = generated_echo.stdout
            require(generated_echo.stdout == expected_module, "regenerated Echo module bytes differ")
            for name, pins, row in (
                ("corrupt-module", project, bad_frame),
                ("wrong-dependency", (*project[:-1], "0" * 64), echo_row),
                ("wrong-implementation", (*project[:2], "0" * 64, *project[3:]), echo_row),
            ):
                result = run.command(f"{name}-{suffix}", producer, *pins, stdin_path=row, exit_status=1)
                require(not (result.stdout or result.stderr), f"{name}: rejected row emitted output")
            for name, row_path in (("active-checker", run.root / "active-checker.frame"),
                                   ("active-lowerer", run.root / "frozen-lowerer-fields.stdout")):
                pins = cycle_evidence["authenticated_source_rows"][name]["pins"]
                result = run.command(f"self-{name}-{suffix}", producer, "project-launcher-projector",
                                     *pins, stdin_path=row_path)
                require(not result.stderr and sha256(result.stdout).hexdigest()
                        == entry["producer"]["outputs"][name]["rust_sha256"], f"{name}: self-source changed")
            hello_source = cycle.launcher_route(base_launcher, hello_evidence["authenticated_files"],
                                                generated_hello.stdout)
            launcher_bytes, module = echo_launcher(hello_source, inventory, generated_echo.stdout, cycle.HEADER)
            launcher_source = run.root / f"compiler-{suffix}.rs"
            launcher_source.write_bytes(launcher_bytes)
            launcher = launcher_source.with_suffix("")
            externs = (f"llmlang_native={stdio}", f"hello_sha={shared}")
            cycle.build(run, args, launcher_source, launcher, level, externs)
            require(digest(launcher) not in set(proof["retired_seed_elf_sha256"]), "retired seed in measured launcher")
            absent = run.root / f"without-echo-{suffix}.rs"
            absent.write_bytes(launcher_bytes.replace(module, b"", 1))
            missing = absent.with_suffix("")
            failure = run.command(f"without-echo-{suffix}", args.rustc, "--edition=2021", "--target",
                                  "x86_64-unknown-linux-gnu", "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
                                  "-C", f"linker={args.linker}", *(arg for spec in externs for arg in ("--extern", spec)),
                                  absent, "-o", missing, exit_status=1)
            require(not missing.exists() and not failure.stdout and b"E0433" in failure.stderr
                    and b"echo_projector" in failure.stderr, "Echo omission did not fail closed")
            for i, (name, path) in enumerate(self_frames.items()):
                control = parity[name]
                result = run.command(f"self-{suffix}-{i}", launcher, stdin_path=path, exit_status=control["status"])
                require(sha256(result.stdout).hexdigest() == control["stdout_sha256"]
                        and sha256(result.stderr).hexdigest() == control["stderr_sha256"], f"{name}: self-source changed")

            rust = run.root / f"echo-{suffix}.rs"
            emitted = run.emit(f"echo-package-{suffix}", launcher, package, rust)
            if expected_rust is None:
                expected_rust = emitted.stdout
            require(expected_rust == emitted.stdout, "Echo program Rust differs")
            for name, path, deps in (("corrupt-binding", damaged, dependencies),
                                     ("wrong-transitive-dependency", package, bad_dependencies),
                                     ("unsupported-package", dependencies / "stdlib", dependencies)):
                run.environment["LLMLANG_ECHO_DEPENDENCIES"] = str(deps)
                result = run.command(f"{name}-{suffix}", launcher, path, exit_status=1)
                require(not (result.stdout or result.stderr), f"{name}: package refusal emitted output")
            run.environment["LLMLANG_ECHO_DEPENDENCIES"] = str(dependencies)
            elf = rust.with_suffix("")
            cycle.build(run, args, rust, elf, level)
            observed = observe_cases(elf, cases, run.root)
            require(observed == native_cases, f"{suffix}: raw Echo runtime observations differ")
            hello_rust = run.root / f"hello-{suffix}.rs"
            run.emit(f"hello-package-{suffix}", launcher, hello_root, hello_rust)
            require(digest(hello_rust) == hello_evidence["passes"][label][number - 1]["hello_rust_sha256"],
                    f"{suffix}: reflected Hello Rust changed")
            hello_elf = hello_rust.with_suffix("")
            cycle.build(run, args, hello_rust, hello_elf, level)
            require(observe_cases(hello_elf, hello_cases, run.root) == hello_evidence["native_reference"]["cases"],
                    f"{suffix}: reflected Hello process contract changed")
            passes[label].append({
                "generation": number, "producer": native_artifact(producer), "launcher": native_artifact(launcher),
                "echo_compiler_module_sha256": sha256(generated_echo.stdout).hexdigest(),
                "emitted_echo_rust_sha256": digest(rust), "echo_program": native_artifact(elf),
                "matching_echo_cases": observed, "native_echo_seed": native_artifact(native_elf),
                "self_source_frames": len(self_frames), "echo_module_omission": "E0433",
                "matching_hello_cases": len(hello_cases), "hello_rust_sha256": digest(hello_rust),
                "stdio_archive_sha256": digest(stdio), "maintained_sha_archive_sha256": digest(shared),
            })
        require(len(passes[label]) == 2, "expected both captured measured generations")
    report = run.root / "echo-stage-cycle.json"
    report.write_text(json.dumps({
        "scope": "captured-measured-cycle-echo-and-hello-extension",
        "cycle_source": cycle.CYCLE, "pinned_inputs": INPUT_PINS, "echo_snapshot": echo.PINS[2],
        "echo_package_field_sha256": echo.FIELD_SHA, "echo_module_snapshot": snapshot,
        "echo_module_implementation": implementation, "echo_module_row_sha256": digest(echo_row),
        "echo_authoritative_files": inventory, "passes": passes, "commands": run.commands,
    }, indent=2, sort_keys=True) + "\n")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "captures", *INPUT_PINS):
        parser.add_argument(f"--{name.replace('_', '-')}", type=Path, required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError) as exc:
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
