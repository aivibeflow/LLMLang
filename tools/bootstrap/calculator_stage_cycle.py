"""Regenerate the Calculator module from authenticated SPG in each measured generation."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import struct
import sys

from bootstrap import calculator_fields as calc, calculator_projector as projector, hello_stage_cycle as cycle
from bootstrap import hello_world_fields as reader, seed_suite
from bootstrap.native_example_cases import observe_cases, read_cases
from bootstrap_conformance import BootstrapError, Run, digest, executable, require

TRANSPORT = Path(__file__).with_name("calculator_stage_transport.rs")
OPERATION = "project-calculator-module"
ROW_LIMIT = 18432

ENTRY = b'''
fn main() {
    use std::io::Write;
    let mut args = std::env::args_os().skip(1);
    if let Some(package) = args.next() {
        let package = std::path::PathBuf::from(package);
        if package.is_absolute() && args.next().is_none() {
            let directory = std::env::var_os("LLMLANG_CALCULATOR_DEPENDENCIES")
                .map(std::path::PathBuf::from);
            let rust = directory.and_then(|dir| calculator_package::project(&package, &dir));
            let Some(rust) = rust else { std::process::exit(1) };
            if std::io::stdout().lock().write_all(&rust).is_err() {
                std::process::exit(2);
            }
            return;
        }
    }
    original_main();
}
'''

DECODE = r'''
    if mode == b'F' || mode == b'S' {
        if slice::len(input) < 2 || input[1] >= 5 { return stdlib::to_vec(b""); }
        let slot = (input[1] as Usize) + (if mode == b'S' { 5usize } else { 0usize });
        let offsets = [@OFFSETS@];
        let packed_sizes = [@PACKED@];
        let raw_sizes = [@RAW_SIZES@];
        let starts = [@STARTS@];
        let stops = [@STOPS@];
        let start = offsets[slot];
        let stop = start + packed_sizes[slot];
        if stop > slice::len(input) { return stdlib::to_vec(b""); }
        let block = &input[start..stop];
        let input_length = slice::len(block);
        let output_length = raw_sizes[slot];
        let mut raw = [0_u8; @RAW_BOUND@];
        let mut complete = false;
@REPLAY@
        if !complete || written != output_length { return stdlib::to_vec(b""); }
        let mut framed = stdlib::to_vec(b"");
        let mut field: Usize = 0;
        let count: Usize = if mode == b'F' { 6 } else { 2 };
        while field < count {
            let begin = starts[slot * 6 + field];
            let end = stops[slot * 6 + field];
            let size = end - begin;
            stdlib::extend_from_slice(framed, &[(size & 255) as U8, ((size >> 8) & 255) as U8, 0u8, 0u8]);
            stdlib::extend_from_slice(framed, &raw[begin..end]);
            field += 1;
        }
        return framed;
    }
'''


def dump_layout(path, scratch, tags):
    data = path.read_bytes()
    require(data.startswith(b"LLSPG\x0b\r\n"), "invalid pinned dump header")
    offset, result = 8, {}
    while offset < len(data):
        require(offset + 40 <= len(data), "truncated pinned dump header")
        packed, raw = struct.unpack_from("<II", data, offset)
        stop = offset + 40 + packed
        require(packed > 0 and stop <= len(data), "truncated pinned blob")
        scratch.write_bytes(data[:8] + data[offset:stop])
        decoded = cycle.raw_record(scratch)
        require(len(decoded) == raw, "raw record length differs")
        spans = cycle.wire_spans(decoded, tags)
        key = decoded[slice(*spans[0])].decode("ascii")
        require(key not in result, "duplicate pinned table key")
        projected = b"".join(struct.pack("<I", end - begin) + decoded[begin:end] for begin, end in spans)
        # The runtime tags the dump with a mode and a slot before the header.
        result[key] = (offset + 42, packed, raw, spans, projected)
        offset = stop
    return result


def projection_source(rows, pins, layouts, digests):
    authority = sha256(b"".join(bytes.fromhex(value) for value in digests)).digest()
    lz4, = (body for signature, body in rows.values() if signature == reader.HELPERS["LZ4"])
    lz4 = lz4[lz4.index("    let mut cursor:"):lz4.rindex("    false")]
    lz4 = "\n".join(line for line in lz4.splitlines() if not line.lstrip().startswith("//"))
    lz4 = lz4.replace("return false;", 'return stdlib::to_vec(b"");').replace("output[", "raw[")
    lz4 = lz4.replace("return written == output_length && (!matched || literals >= 5);",
                     '''if written != output_length || (matched && literals < 5) { return stdlib::to_vec(b""); }
            complete = true;
            break;''')
    layout = layouts[0] + layouts[1]
    positions = [pair for _, _, _, spans, _ in layout for pair in spans + [(0, 0)] * (6 - len(spans))]
    numbers = lambda values: ", ".join(f"{value}usize" for value in values)
    decode = DECODE
    for name, value in {
        "OFFSETS": numbers(item[0] for item in layout), "PACKED": numbers(item[1] for item in layout),
        "RAW_SIZES": numbers(item[2] for item in layout), "STARTS": numbers(item[0] for item in positions),
        "STOPS": numbers(item[1] for item in positions), "RAW_BOUND": max(item[2] for item in layout),
        "REPLAY": lz4,
    }.items():
        decode = decode.replace(f"@{name}@", str(value))
    # Reuse the dedicated projector's authenticated field resolver and lowering
    # with the portable rewriter's small Rust-compatible operation set.
    old = projector.build_entry(rows, pins)
    resolve = old[old.index("    let mut starts ="):]
    resolve = resolve[:resolve.index('    call("', resolve.index("    if call_mask != 15"))] + "    output\n}\n"
    resolve = re.sub(r"return 1([;,])", r'return stdlib::to_vec(b"")\1', resolve)
    resolve = re.sub(r"stdlib::push_value\(output, ([^\n;]+)\);", r"stdlib::extend_from_slice(output, &[\1]);", resolve)
    resolve = re.sub(r"slice::len\((prefixes|matched)\)", r"slice::len(&\1[..])", resolve)
    args = ", ".join(f'&b"{item}"[..]' for item in projector.PROJECT)
    return f'''{{
    if slice::len(input) == 0 {{ return stdlib::to_vec(b""); }}
    let mode = input[0];
    if mode == b'A' {{
        if &input[1..] != {reader.literal(authority)} {{ return stdlib::to_vec(b""); }}
        return stdlib::to_vec(b"A");
    }}
{decode}
    if mode != b'L' || slice::len(input) != {projector.CLOSURE_SIZE + 1} {{ return stdlib::to_vec(b""); }}
    let input = &input[1..];
    let used = slice::len(input);
    let args = [{args}];
{resolve}'''


def launcher_sources(original, inventory, module):
    require(original.startswith(b"use std::os::unix::ffi::OsStringExt;\nfn main() {"),
            "unexpected captured launcher entry")
    files = ",\n".join(f"    ({json.dumps(name)}, {size})" for name, size, _ in inventory)
    constants = f"""
const CALCULATOR_FILES: [(&str, usize); {len(inventory)}] = [
{files}
];
const CALCULATOR_FRAME: [u8; 32] = {list(bytes.fromhex(projector.CLOSURE_SHA))};
"""
    require(module.startswith(cycle.HEADER), "the measured rewriter returned a different module ABI")
    return (original.replace(b"fn main() {", b"fn original_main() {", 1) + constants.encode()
            + b"mod calculator_projector {\nuse super::{projector_append, projector_bytes};\npub(super) "
            + module + b"\n}\n" + TRANSPORT.read_bytes() + ENTRY)


def configure(args, run):
    files = ("cycle_receipt", "sha_rust", "frame_parity")
    names = ("reader", "server", "rustc", "linker", "z3")
    for name in (*files, *names):
        path = getattr(args, name).resolve(strict=True)
        if name in names:
            path = executable(path)
        require(digest(path) == getattr(args, f"{name}_sha256"), f"{name}: wrong pin")
        setattr(args, name, path)
    run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    git = executable(Path("/usr/bin/git"))
    for revision, tree in ((cycle.CYCLE, cycle.CYCLE_TREE), (reader.SOURCE, reader.TREE)):
        result = run.command(f"tree-{revision[:8]}", git, "-C", args.checkout, "rev-parse", f"{revision}^{{tree}}")
        require(result.stdout.strip().decode() == tree, "pinned Git tree differs")


def captured_controls(run, args, evidence, source):
    cycle.tracked_cycle(run, args, evidence, args.reader)
    bundle = run.root / "frozen-v22-bundle"
    seed_suite.write_bundle(bundle, source, "bootstrap_scalar", seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {"bootstrap_scalar": calc.FROZEN_KERNEL})
    result = run.command("frozen-lowerer-fields", args.reader, "bundle-fields",
                         bundle, calc.FROZEN_KERNEL, "bootstrap_scalar", *calc.FROZEN_LOWERER)
    require(not result.stderr and len(result.stdout) == 91675
            and sha256(result.stdout).hexdigest() == calc.FROZEN_FRAME, "frozen v22 frame differs")
    lowerer = run.root / "frozen-v22.fields"
    lowerer.write_bytes(result.stdout)

    tests = run.root / "cycle-tests"
    tests.mkdir()
    reader.archive(args.checkout, cycle.CYCLE, [Path("draft/build/server/tests")], tests)
    sys.path.insert(0, str(tests / "draft/build/server/tests"))
    from bootstrap_scalar_own_launch_e2e import compiler_inputs

    frames = compiler_inputs()
    parity = json.loads(args.frame_parity.read_bytes())["cases"]
    require(set(frames) == set(parity), "frozen frame suite differs")
    paths = {}
    for index, (name, (data, status)) in enumerate(frames.items()):
        require(sha256(data).hexdigest() == parity[name]["stdin_sha256"] and status == parity[name]["status"],
                f"{name}: frozen native frame differs")
        path = run.root / f"frozen-{index}.frame"
        path.write_bytes(data)
        paths[name] = path
    return lowerer, parity, paths


def compile_portable(run, args, source, package, pins):
    inventory, root_count = calc.archive_inventory(source)
    inventory = [("root/" + name[1:] if i < root_count else name[1:], size, checksum)
                 for i, (name, size, checksum) in enumerate(inventory)]
    scratch = run.root / "spg-oracle.dump"
    functions = dump_layout(package / "functions.dump", scratch, (2, 4, 5, 6, 7, 8))
    signatures = dump_layout(package / "function_signatures.dump", scratch, (1, 2))
    layouts = ([functions[impl] for impl, _, _ in pins], [signatures[sig] for _, _, sig in pins])
    original = b"".join(function[4] + signature[4] for function, signature in zip(*layouts, strict=True))
    require(len(original) == projector.CLOSURE_SIZE and sha256(original).hexdigest() == projector.CLOSURE_SHA,
            "pinned SPG rows do not form the authenticated Calculator closure")
    body = projection_source(reader.reader_rows(source), pins, layouts, [pin for _, _, pin in inventory])
    snapshot, impl = cycle.publish_portable(run, args, source, body, profile="bootstrap_calculator_stage_projector")
    row, _ = cycle.selected_frame(run.root / "portable-package", raw_limit=ROW_LIMIT)
    require(0 < len(row) <= ROW_LIMIT, "Calculator projection module exceeds its exact transport bound")
    parts = cycle.split_frame(row)
    require(parts[0] == impl.encode() and parts[1] == body.encode() and parts[2] == reader.PLAIN.encode()
            and parts[3] == parts[6] and parts[7] == cycle.SIGNATURE.encode() and not (parts[4] or parts[5]),
            "canonical published compiler row differs")
    argv = (OPERATION, snapshot, impl, reader.PLAIN, parts[3].decode(), *projector.DEPS)
    return row, parts, argv, inventory


def producer_refusals(run, producer, label, request, row, path):
    bad = {}
    for name, data in (("short", row[:-1]), ("long", row + b"\0"), ("malformed", b"\xff" * 4 + row[4:])):
        target = run.root / f"calculator-module-{name}.frame"
        target.write_bytes(data)
        bad[name] = (request, target)
    bad["wrong-snapshot"] = ((request[0], "0" * 64, *request[2:]), path)
    bad["wrong-contract"] = ((*request[:3], "0" * 64, *request[4:]), path)
    bad["wrong-dependency"] = ((*request[:-1], "0" * 64), path)
    for name, (argv, frame) in bad.items():
        result = run.command(f"module-{name}-{label}", producer, *argv, stdin_path=frame, exit_status=1)
        require(not (result.stdout or result.stderr), "module refusal emitted output")
    return list(bad)


def package_refusals(run, package, dependencies):
    broken = run.root / "truncated-calculator"
    shutil.copytree(package, broken)
    frame = broken / "functions.dump"
    frame.write_bytes(frame.read_bytes()[:-1])
    altered = run.root / "wrong-calculator-dependencies"
    shutil.copytree(dependencies, altered)
    metadata = altered / "stdlib/package.json"
    data = metadata.read_bytes()
    pin = seed_suite.SNAPSHOTS["stdlib"].encode()
    require(pin in data, "wrong dependency control cannot find stdlib snapshot")
    metadata.write_bytes(data.replace(pin, b"0" * 64))
    return {"truncated-dump": (broken, dependencies), "wrong-dependencies": (package, altered),
            "unsupported-package": (dependencies / "builtin", dependencies),
            "missing-dependencies": (package, run.root / "absent-dependencies")}


def run_generations(run, args, captures, source, evidence, row_data, native, controls):
    frame, parts, argv, inventory = row_data
    lowerer, parity, frozen_paths = controls
    path = run.root / "portable-calculator.frame"
    path.write_bytes(frame)
    package, dependency_root = source / calc.EXAMPLE, source / seed_suite.PACKAGES
    refusals = package_refusals(run, package, dependency_root)
    cases = read_cases(package)
    levels, reference_module, reference_product = {}, None, None
    for level in (0, 3):
        label = f"O{level}"
        proof = evidence["levels"][label]
        require(proof["authored_lowerer_carrier"]["reader_sha_source_rust_sha256"] == digest(args.sha_rust),
                "maintained SHA code differs from the measured link input")
        shared = cycle.sha_archive(run, args, level)
        stdio = captures / (cycle.ARCHIVE + ("-opt.rlib" if level == 3 else ".rlib"))
        require(digest(stdio) == proof["host_link_inputs"]["stdio_archive_sha256"], "wrong captured stdio archive")
        levels[label] = []
        for measured in proof["passes"]:
            generation = measured["generation"]
            suffix = f"{label}-{generation}"
            require(generation == len(levels[label]) + 1, "unexpected measured generation")
            original_producer = (captures / f"producer-{suffix}.rs").read_bytes()
            original_launcher = (captures / f"compiler-{suffix}.rs").read_bytes()
            require(sha256(original_producer).hexdigest() == measured["producer"]["assembled_rust_sha256"]
                    and sha256(original_launcher).hexdigest() == measured["launcher"]["assembled_rust_sha256"],
                    "captured compiler source differs from the measured recipe")
            producer_rust = run.root / f"producer-{suffix}.rs"
            producer_rust.write_bytes(cycle.producer_route(original_producer, argv, frame, parts))
            producer = producer_rust.with_suffix("")
            cycle.build(run, args, producer_rust, producer, level, (f"llmlang_native={shared}",))
            generated = run.command(f"regenerate-calculator-{suffix}", producer, *argv, stdin_path=path)
            if reference_module is None:
                reference_module = generated.stdout
            require(generated.stdout and not generated.stderr and generated.stdout == reference_module,
                    "regenerated Calculator module differs between stages")
            rejected = producer_refusals(run, producer, suffix, argv, frame, path)
            for name, fixture in (("active-checker", run.root / "active-checker.frame"), ("active-lowerer", lowerer)):
                pinned = evidence["authenticated_source_rows"][name]
                frozen = run.command(f"frozen-{name}-{suffix}", producer, "project-launcher-projector",
                                     *pinned["pins"], stdin_path=fixture)
                require(not frozen.stderr and sha256(frozen.stdout).hexdigest()
                        == measured["producer"]["outputs"][name]["rust_sha256"], f"{name}: frozen output changed")
            launcher_rust = run.root / f"compiler-{suffix}.rs"
            launcher_rust.write_bytes(launcher_sources(original_launcher, inventory, generated.stdout))
            launcher = launcher_rust.with_suffix("")
            cycle.build(run, args, launcher_rust, launcher, level, (f"llmlang_native={stdio}", f"calculator_sha={shared}"))
            for index, (name, fixture) in enumerate(frozen_paths.items()):
                frozen = run.command(f"v22-frame-{suffix}-{index}", launcher, stdin_path=fixture,
                                     exit_status=parity[name]["status"])
                require(sha256(frozen.stdout).hexdigest() == parity[name]["stdout_sha256"] and
                        sha256(frozen.stderr).hexdigest() == parity[name]["stderr_sha256"], f"{name}: frozen frame changed")
            for name, (target, dependency) in refusals.items():
                run.environment["LLMLANG_CALCULATOR_DEPENDENCIES"] = str(dependency)
                refused = run.command(f"{name}-{suffix}", launcher, target, exit_status=1)
                require(not (refused.stdout or refused.stderr), f"{name}: refused package emitted bytes")
            run.environment["LLMLANG_CALCULATOR_DEPENDENCIES"] = str(dependency_root)
            rust = run.root / f"calculator-{suffix}.rs"
            emitted = run.emit(f"emit-calculator-{suffix}", launcher, package, rust)
            if reference_product is None:
                reference_product = emitted.stdout
            require(emitted.stdout == reference_product, "Calculator Rust differs across stages or optimizations")
            binary = rust.with_suffix("")
            calc.link(run, args, rust, binary, level)
            observed = observe_cases(binary, cases, run.root)
            require(observed == native["cases"], f"{suffix}: process bytes/status differ from pinned native seed")
            levels[label].append({"generation": generation, "projector_producer_sha256": digest(producer),
                                  "launcher_sha256": digest(launcher), "program_sha256": digest(binary),
                                  "calculator_module_sha256": sha256(generated.stdout).hexdigest(),
                                  "calculator_rust_sha256": digest(rust), "frozen_frame_count": len(frozen_paths),
                                  "module_refusals": rejected, "package_refusals": list(refusals), "cases": observed})
        require(len(levels[label]) == 2, "missing measured generation")
    return levels


def verify(args):
    args.checkout = args.checkout.resolve(strict=True)
    captures = args.captures.resolve(strict=True)
    output = args.output.resolve()
    require(not output.is_relative_to(args.checkout), "proof output must be outside checkout")
    run = Run(output, output)
    configure(args, run)
    evidence = json.loads(args.cycle_receipt.read_bytes())
    require(evidence["lowerer_input_mode"] == "live_authored_carrier_pipe"
            and tuple(evidence["dependencies"][name] for name in ("builtin", "stdlib"))
            == (seed_suite.SNAPSHOTS["builtin"], seed_suite.SNAPSHOTS["stdlib"]), "wrong captured profile")
    source = output / "source"
    source.mkdir()
    reader.archive(args.checkout, reader.SOURCE, [calc.EXAMPLE,
        *(seed_suite.PACKAGES / name for name in (*seed_suite.DEPENDENCIES, "bootstrap_scalar"))], source)
    reader.archive(args.checkout, reader.READER, [seed_suite.PACKAGES / "bootstrap_spg_framing"], source)
    package = source / calc.EXAMPLE
    native = projector.pinned_native(args, read_cases(package), run)
    row_data = compile_portable(run, args, source, package, calc.package_rows(package))
    controls = captured_controls(run, args, evidence, source)
    levels = run_generations(run, args, captures, source, evidence, row_data, native, controls)
    report = output / "calculator-stage-cycle.json"
    report.write_text(json.dumps({"scope": "captured-measured-cycle-calculator-extension", "cycle_source": cycle.CYCLE,
                                  "cycle_receipt_sha256": args.cycle_receipt_sha256, "calculator_snapshot": calc.SNAPSHOT,
                                  "portable_row_bytes": len(row_data[0]), "portable_row_sha256": sha256(row_data[0]).hexdigest(),
                                  "portable_row_pins": row_data[2], "stage_passes": levels, "native_baseline": native,
                                  "commands": run.commands}, indent=2) + "\n")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "captures"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    for name in ("cycle-receipt", "sha-rust", "frame-parity", "native-receipt", "reader", "server", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", required=True, type=Path)
        parser.add_argument(f"--{name}-sha256", required=True)
    parser.add_argument("--native-elf", type=Path)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
