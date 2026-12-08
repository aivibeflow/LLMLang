"""Reproject the exact Hello module in each measured producer and test the package CLI.

The proof accepts hash-pinned Rust captures and a receipt from the measured
v22 live cycle. Each extended producer emits its own Hello Rust module from
one authenticated SPG row. The matching launcher links only that generation's
emission. Run the resulting compiler with a single absolute package path
and set LLMLANG_HELLO_DEPENDENCIES to the explicit dependency directory.

This is a captured-cycle extension. The clean-checkout runner is separate.
The host LZ4 library supplies a build-time oracle for the exact row layout.
Runtime field decoding uses the portable LLMLang module.
"""

import argparse
import ctypes
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import struct
from unittest.mock import patch

from bootstrap import hello_world_fields as fields, hello_world_projector as hello, seed_suite
from bootstrap.native_example_cases import observe_cases, read_cases
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, require

CYCLE = "37f892bddf5784d157f67dae25dbc2eda120424a"
CYCLE_TREE = "94f63ff4fc52da2d74bb5c09c2524a22435120d8"
PROFILE = "bootstrap_hello_stage_projector"
SIGNATURE = "(input: ByteSlice) -> ByteVec"
SHA_SOURCE = "b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9"
ARCHIVE = "libllmlang_8467d0fcc441b3e7a60b61736a57c534afb80b3106d6abaeaa74947af2cd668f"
TRANSPORT = Path(__file__).with_name("hello_stage_transport.rs")
HEADER = b"fn lower_command_entry(input: &[u8]) -> Vec<u8> "


def raw_record(path, *, raw_limit=16384):
    """Use the host LZ4 library as an independent build-time SPG oracle."""
    data = path.read_bytes()
    packed, raw = struct.unpack_from("<II", data, 8)
    require(packed == len(data) - 48 and 0 < raw < raw_limit, f"{path.name}: expected one bounded record")
    inflate = ctypes.CDLL("liblz4.so.1").LZ4_decompress_safe
    inflate.argtypes = [ctypes.c_char_p, ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
    decoded = ctypes.create_string_buffer(raw)
    require(inflate(data[48:], decoded, packed, raw) == raw, f"{path.name}: invalid LZ4 record")
    return decoded.raw


def varint(raw, start):
    value = 0
    for shift in range(0, 63, 7):
        require(start < len(raw), "truncated canonical record")
        byte = raw[start]
        start += 1
        value |= (byte & 127) << shift
        if byte < 128:
            return value, start
    raise BootstrapError("oversized protobuf integer")


def wire_spans(raw, tags):
    result = {}
    offset, previous = 0, 0
    while offset < len(raw):
        tag, offset = varint(raw, offset)
        require(tag & 7 == 2 and previous < (tag >> 3) and (tag >> 3) in tags, "unexpected canonical byte field")
        previous = tag >> 3
        size, offset = varint(raw, offset)
        require(offset + size <= len(raw), "truncated canonical byte field")
        result[previous] = (offset, offset + size)
        offset += size
    require(set(result) == set(tags), "missing canonical byte field")
    return [result[tag] for tag in tags]


def selected_frame(package, *, raw_limit=16384):
    records = [(raw_record(package / name, raw_limit=raw_limit), count) for name, count in
               (("functions.dump", (2, 4, 5, 6, 7, 8)), ("function_signatures.dump", (1, 2)))]
    frame = bytearray()
    for raw, count in records:
        for begin, stop in wire_spans(raw, count):
            frame.extend(struct.pack("<I", stop - begin))
            frame.extend(raw[begin:stop])
    return bytes(frame), records


def authored_module(source, rows):
    package = source / fields.EXAMPLE
    deps = source / seed_suite.PACKAGES
    originals = [(p, "root/" + p.name) for p in fields.authoritative(package)]
    for name in seed_suite.DEPENDENCIES:
        originals.extend((p, p.relative_to(deps).as_posix()) for p in fields.authoritative(deps / name))
    inventory = [(name, p.stat().st_size, digest(p), {"root/functions.dump": "F",
                                                    "root/function_signatures.dump": "S"}.get(name, "-"))
                 for p, name in originals]
    authority = sha256(b"".join(bytes.fromhex(key) for _, _, key, _ in inventory)).digest()
    reference, records = selected_frame(package)
    require(sha256(reference).hexdigest() == fields.FIELD_SHA, "pinned canonical Hello fields differ")
    literal_size = struct.unpack_from("<I", reference, 68)[0]
    ad = f'''{{
    if slice::len(input) == 0 {{ return stdlib::to_vec(b""); }}
    if input[0] == b'A' {{
        if &input[1..] != {fields.literal(authority)} {{ return stdlib::to_vec(b""); }}
        return stdlib::to_vec(b"A");
    }}
'''
    raw_size = max(len(raw) for raw, _ in records)
    for role, (raw, count) in zip("FS", records, strict=True):
        spans = wire_spans(raw, count)
        declarations = f'''    if input[0] == b'{role}' {{
        if slice::len(input) <= 49 {{ return stdlib::to_vec(b""); }}
        let block = &input[49..];
        let output_length = {len(raw)}usize;
        let input_length = slice::len(block);
        let mut raw = [0_u8; {raw_size}];
        let mut complete = false;
'''
        # Reuse the maintained reader's exact LZ4 loop. A completed block
        # falls through to the bounded projection of the hash-pinned shape.
        lz4, = (body for sig, body in rows.values() if sig == fields.HELPERS["LZ4"])
        lz4 = lz4[lz4.index("    let mut cursor:"):lz4.rindex("    false")]
        lz4 = "\n".join(line for line in lz4.split("\n") if not line.lstrip().startswith("//"))
        lz4 = lz4.replace("return false;", 'return stdlib::to_vec(b"");')
        lz4 = lz4.replace("return written == output_length && (!matched || literals >= 5);",
                          '''if written != output_length || (matched && literals < 5) { return stdlib::to_vec(b""); }
            complete = true;
            break;''')
        lz4 = lz4.replace("output[", "raw[")
        ad += declarations + lz4 + '        if !complete || written != output_length { return stdlib::to_vec(b""); }\n'
        ad += '        let mut framed = stdlib::to_vec(b"");\n'
        for begin, stop in spans:
            ad += f'        stdlib::extend_from_slice(framed, {fields.literal(struct.pack("<I", stop - begin))});\n'
            if begin != stop:
                ad += f"        stdlib::extend_from_slice(framed, &raw[{begin}..{stop}]);\n"
        ad += "        return framed;\n    }\n"
    ad += f'''    if input[0] != b'L' || slice::len(input) != {len(reference) + 1} {{
        return stdlib::to_vec(b"");
    }}
    let source = &input[73..{73 + literal_size}];
'''
    # Reuse the Hello parser/emitter. This portable representation fits
    # the measured rewriter's existing operation substitutions.
    lower = hello.LOWER.replace("return 1;", 'return stdlib::to_vec(b"");')
    lower = lower.replace("return 1,", 'return stdlib::to_vec(b""),').replace("slice::len(value)", "slice::len(&value[..])")
    lower = lower.replace('call("@WRITE_FIELDS@", "@PLAIN@", &output[..])', "output")
    lower = re.sub(r"stdlib::push_value\(output, ([^\n;]+)\);", r"stdlib::extend_from_slice(output, &[\1]);", lower)
    for name in ("OPEN", "WRITE", "OK_STATUS", "ERR_STATUS", "END", "RUST_OPEN", "RUST_WRITE", "RUST_MATCH", "RUST_END"):
        lower = lower.replace(f"@{name}@", f"&b{json.dumps(getattr(hello, name))}[..]")
    return ad + lower + "\n}", inventory


def publish_portable(run, args, source, body, *, profile=PROFILE):
    import sys
    sys.path.insert(0, str(args.checkout / "draft/build/server/tests"))
    from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

    with patch.dict("os.environ", run.environment, clear=True):
        try:
            with server(args.server, run.root / "publication") as client:
                imports = {}
                for name in seed_suite.DEPENDENCIES:
                    imports[name] = client.call("import_package", {"path": str(source / seed_suite.PACKAGES / name)})
                    require(imports[name]["snapshot_id"] == seed_suite.SNAPSHOTS[name], f"{name}: invalid dependency")
                workspace = client.call("create_package", {"name": profile, "language_version": "2.5.8.1.1"})
                revision = client.call("apply_change_set", apply_request(workspace["workspace_id"],
                    workspace["revision"], f"portable-{profile}", [
                        {"op": "set_version", "version": "1", "expected_version": None},
                        {"op": "put_contract", "id": "plain", "rules": []},
                        *({"op": "pin_dependency", "name": dep, "version": imports[dep]["version"],
                           "expected_version": None} for dep in ("builtin", "stdlib")),
                        {"op": "put_function", "id": "module", "signature": SIGNATURE,
                         "canonical_body": body, "provided_contract": local("plain")},
                        {"op": "put_interface", "id": "api", "name": f"{profile}.project", "public_contract": local("plain")},
                        {"op": "bind", "interface": local("api"), "implementation": local("module"),
                         "expected_implementation": None},
                    ]))
                package = client.call("commit_workspace", scope(revision))
                shutil.copytree(Path(package["package_path"]), run.root / "portable-package")
                return package["snapshot_id"], revision["identities"]["module"]
        finally:
            shutdown_suite_daemons()


def split_frame(frame):
    out = []
    for _ in range(8):
        require(len(frame) >= 4, "short canonical frame")
        size = int.from_bytes(frame[:4], "little")
        require(size <= len(frame) - 4, "truncated canonical frame")
        out.append(frame[4:4 + size])
        frame = frame[4 + size:]
    require(not frame, "trailing canonical fields")
    return out


def sha_archive(run, args, level):
    rust = run.root / f"maintained-sha-{level}.rs"
    rust.write_bytes(args.sha_rust.read_bytes() + f"""
pub fn authenticated_sha256(input: &[u8], output: &mut [u8]) -> bool {{
    llmlang_source_{SHA_SOURCE}(input, output)
}}
""".encode())
    archive = run.root / f"libmaintained_sha_{level}.rlib"
    run.command(f"build-sha-{level}", args.rustc, "--edition=2021", "--target", TARGET,
                "--crate-name", "hello_maintained_sha", "--crate-type", "rlib", "-C", f"opt-level={level}",
                "-C", "overflow-checks=yes", rust, "-o", archive)
    return archive


def build(run, args, source, output, level, externs=()):
    run.command(f"build-{output.name}", args.rustc, "--edition=2021", "--target", TARGET, "-C",
                f"opt-level={level}", "-C", "overflow-checks=yes", "-C", f"linker={args.linker}",
                *(arg for spec in externs for arg in ("--extern", spec)), source, "-o", output)


def tracked_cycle(run, args, evidence, reader):
    # Recreate only the existing measured producer's two historical include
    # inputs, using its archived SPG/direct authored field route.
    base = run.root / "cycle-source"
    base.mkdir()
    fields.archive(args.checkout, CYCLE, [seed_suite.PACKAGES / "bootstrap_scalar",
                  *(seed_suite.PACKAGES / name for name in seed_suite.DEPENDENCIES)], base)
    seed = evidence["seed_snapshot"]
    bundle = run.root / "cycle-bundle"
    seed_suite.write_bundle(bundle, base, "bootstrap_scalar", seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {"bootstrap_scalar": seed})
    for name in ("active-checker", "checker-rewriter"):
        pin = evidence["authenticated_source_rows"][name]
        result = run.command(f"cycle-{name}", reader, "bundle-fields", bundle, seed, "bootstrap_scalar", *pin["pins"][:3])
        require(not result.stderr and sha256(result.stdout).hexdigest() == pin["framed_row_sha256"],
                "measured producer fixture does not match receipt")
        (run.root / f"{name}.frame").write_bytes(result.stdout)


def producer_route(source, argv, frame, span):
    # A separate operation selects only this SPG row. Existing producer routes
    # and generated lowerer implementation are byte-preserved.
    old = b"\nfn main() -> std::process::ExitCode {"
    require(source.count(old) == 1, "cannot find measured producer entry")
    pins = ", ".join(f'b"{value}".as_slice()' for value in argv)
    index = 4 + 64 + 4
    end = index + len(span[1])
    check = f'''
fn main() -> std::process::ExitCode {{
    use std::io::{{Read, Write}};
    use std::os::unix::ffi::OsStringExt;
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(OsStringExt::into_vec).collect();
    if args.first().is_none_or(|arg| arg != b"{argv[0]}") {{ return original_main(); }}
    let pins = [{pins}];
    if !args.iter().map(Vec::as_slice).eq(pins) {{ return 1.into(); }}
    let mut input = Vec::new();
    if std::io::stdin().take({len(frame) + 1}).read_to_end(&mut input).is_err() {{ return 2.into(); }}
    let mut digest = [0; 32];
    if input.len() != {len(frame)} || !llmlang_native::authenticated_sha256(&input, &mut digest)
        || &digest[..] != {fields.literal(sha256(frame).digest())} {{ return 1.into(); }}
    let result = lower_authenticated_source(&input[{index}..{end}], b"{SIGNATURE}");
    if result.is_empty() {{ return 1.into(); }}
    if std::io::stdout().lock().write_all(&result).is_err() {{ return 2.into(); }}
    0.into()
}}
'''
    return source.replace(old, b"\nfn original_main() -> std::process::ExitCode {", 1) + check.encode()


def launcher_route(source, inventory, module):
    old = b"fn main() {"
    require(source.startswith(b"use std::os::unix::ffi::OsStringExt;\n" + old), "unexpected measured launcher entry")
    files = ",\n".join(f'    ("{name}", {length}, b\'{role}\')' for name, length, _, role in inventory)
    intent = f"""
const HELLO_FILES: [(&str, usize, u8); {len(inventory)}] = [
{files}
];
const HELLO_FRAME_SHA: [u8; 32] = {list(bytes.fromhex(fields.FIELD_SHA))};
"""
    require(module.startswith(HEADER), "measured rewriter did not produce a lowerer module")
    return (source.replace(old, b"fn original_main() {", 1) + intent.encode()
            + b"mod hello_projector {\nuse super::{projector_append, projector_bytes};\npub(super) "
            + module + b"\n}\n" + TRANSPORT.read_bytes())


def verify(args):
    args.checkout = args.checkout.resolve(strict=True)
    output = args.output.resolve()
    require(not output.is_relative_to(args.checkout), "proof output must be outside checkout")
    run = Run(output, output)
    for name in ("cycle_receipt", "sha_rust", "frame_parity"):
        path = getattr(args, name).resolve(strict=True)
        require(digest(path) == getattr(args, f"{name}_sha256"), f"{name}: wrong pin")
        setattr(args, name, path)
    for name in ("reader", "server", "rustc", "linker", "z3"):
        binary = executable(getattr(args, name))
        require(digest(binary) == getattr(args, f"{name}_sha256"), f"{name}: wrong pin")
        setattr(args, name, binary)
    run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    git = executable(Path("/usr/bin/git"))
    require(run.command("cycle-tree", git, "-C", args.checkout, "rev-parse", f"{CYCLE}^{{tree}}")
            .stdout.strip().decode() == CYCLE_TREE, "wrong measured source")
    require(run.command("example-tree", git, "-C", args.checkout, "rev-parse", f"{fields.SOURCE}^{{tree}}")
            .stdout.strip().decode() == fields.TREE, "wrong example source")
    evidence = json.loads(args.cycle_receipt.read_bytes())
    require(evidence["lowerer_input_mode"] == "live_authored_carrier_pipe"
            and tuple(evidence["dependencies"][name] for name in ("builtin", "stdlib")) == hello.DEPS,
            "unexpected measured profile")
    parity = json.loads(args.frame_parity.read_bytes())["cases"]
    source = output / "source"
    source.mkdir()
    fields.archive(args.checkout, fields.SOURCE,
                   [fields.EXAMPLE, *(seed_suite.PACKAGES / name for name in (*seed_suite.DEPENDENCIES, "bootstrap_scalar"))], source)
    fields.archive(args.checkout, fields.READER, [seed_suite.PACKAGES / "bootstrap_spg_framing"], source)
    test_source = output / "cycle-tests"
    test_source.mkdir()
    fields.archive(args.checkout, CYCLE, [Path("draft/build/server/tests")], test_source)
    tracked_cycle(run, args, evidence, args.reader)
    lowerer = evidence["authenticated_source_rows"]["active-lowerer"]
    v22 = "a464fc9e37200ef96f923aac7ebcca3d9778d30bacacbb5e42c1401d321b37f8"
    frozen_bundle = output / "frozen-v22-bundle"
    seed_suite.write_bundle(frozen_bundle, source, "bootstrap_scalar", seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {"bootstrap_scalar": v22})
    original_lowerer = run.command("frozen-v22-fields", args.reader, "bundle-fields",
                                   frozen_bundle, v22, "bootstrap_scalar", *lowerer["pins"][:3])
    require(not original_lowerer.stderr and len(original_lowerer.stdout) == lowerer["framed_bytes"]
            and sha256(original_lowerer.stdout).hexdigest() == lowerer["framed_row_sha256"],
            "v22 authored reader exported different lowerer fields")
    lowerer_row = output / "frozen-v22.fields"
    lowerer_row.write_bytes(original_lowerer.stdout)
    body, inventory = authored_module(source, fields.reader_rows(source))
    snapshot, impl = publish_portable(run, args, source, body)
    frame, _ = selected_frame(output / "portable-package")
    require(0 < len(frame) <= 16384, "portable compiler row exceeds the existing bound")
    parts = split_frame(frame)
    require(parts[0] == impl.encode() and parts[1] == body.encode() and parts[2] == fields.PLAIN.encode()
            and parts[3] == parts[6] and parts[7] == SIGNATURE.encode() and not (parts[4] or parts[5]),
            "published compiler row does not match the authored input")
    row = output / "hello-portable.frame"
    row.write_bytes(frame)
    project = ("project-hello-module", snapshot, impl, fields.PLAIN, parts[3].decode(), *hello.DEPS)
    package = source / fields.EXAMPLE
    cases = read_cases(package)
    native = hello.native_reference(run, args, source, cases)
    require(all(case["matched"] for case in native["cases"]), "native seed failed Hello contracts")

    import sys
    sys.path.insert(0, str(test_source / "draft/build/server/tests"))
    from bootstrap_scalar_own_launch_e2e import compiler_inputs
    old_cases = compiler_inputs()
    require(set(old_cases) == set(parity), "compiler frame input inventory diverged")
    old_paths = {}
    for index, (name, (data, status)) in enumerate(old_cases.items()):
        path = output / f"control-{index}.frame"
        require(sha256(data).hexdigest() == parity[name]["stdin_sha256"] and status == parity[name]["status"],
                "compiler frame control differs from measurement")
        path.write_bytes(data)
        old_paths[name] = path

    bad_row = output / "altered-portable.frame"
    bad_row.write_bytes(frame[:-1] + bytes([frame[-1] ^ 1]))
    short_row = output / "truncated-portable.frame"
    short_row.write_bytes(frame[:-1])
    long_row = output / "oversized-portable.frame"
    long_row.write_bytes(frame + b"\x00")
    damaged = output / "damaged-package"
    shutil.copytree(package, damaged)
    index = damaged / "contract_rules.index.json"
    content = index.read_bytes()
    index.write_bytes(content[:2] + bytes([content[2] ^ 1]) + content[3:])
    dependencies = source / seed_suite.PACKAGES
    wrong_deps = output / "wrong-dependencies"
    shutil.copytree(dependencies, wrong_deps)
    manifest = wrong_deps / "stdlib/package.json"
    manifest.write_bytes(manifest.read_bytes().replace(b"0.9.41", b"0.9.40"))
    run.environment["LLMLANG_HELLO_DEPENDENCIES"] = str(dependencies)
    passes, expected_module, expected_hello = {}, None, None
    for level in (0, 3):
        label = f"O{level}"
        proof = evidence["levels"][label]
        require(proof["authored_lowerer_carrier"]["reader_sha_source_rust_sha256"] == digest(args.sha_rust),
                "SHA primitive differs from the measured link input")
        shared = sha_archive(run, args, level)
        stdio = args.captures / (ARCHIVE + ("-opt.rlib" if level == 3 else ".rlib"))
        require(digest(stdio) == proof["host_link_inputs"]["stdio_archive_sha256"], "wrong measured stdio archive")
        passes[label] = []
        for entry in proof["passes"]:
            generation = entry["generation"]
            suffix = f"{label}-{generation}"
            require(generation == len(passes[label]) + 1, "unexpected generation")
            producer_base = (args.captures / f"producer-{suffix}.rs").read_bytes()
            launcher_base = (args.captures / f"compiler-{suffix}.rs").read_bytes()
            require(sha256(producer_base).hexdigest() == entry["producer"]["assembled_rust_sha256"]
                    and sha256(launcher_base).hexdigest() == entry["launcher"]["assembled_rust_sha256"],
                    "captured compiler generation differs from measurement")
            producer_rust = output / f"producer-{suffix}.rs"
            producer_rust.write_bytes(producer_route(producer_base, project, frame, parts))
            producer = producer_rust.with_suffix("")
            build(run, args, producer_rust, producer, level, (f"llmlang_native={shared}",))
            generated = run.command(f"regenerate-{suffix}", producer, *project, stdin_path=row)
            require(generated.stdout and not generated.stderr, "producer emitted no portable module")
            if expected_module is None:
                expected_module = generated.stdout
            require(expected_module == generated.stdout, "regenerated module differs between measured producers")
            for name, argv, data in (
                ("bad-row", project, bad_row),
                ("truncated-row", project, short_row),
                ("oversized-row", project, long_row),
                ("wrong-snapshot", (project[0], "0" * 64, *project[2:]), row),
                ("wrong-dependency", (*project[:-1], "0" * 64), row),
            ):
                result = run.command(f"{name}-{suffix}", producer, *argv, stdin_path=data, exit_status=1)
                require(not (result.stdout or result.stderr), "producer emitted on rejected request")
            checker = evidence["authenticated_source_rows"]["active-checker"]
            frozen = run.command(f"frozen-producer-{suffix}", producer, "project-launcher-projector",
                                 *checker["pins"], stdin_path=output / "active-checker.frame")
            require(not frozen.stderr and sha256(frozen.stdout).hexdigest()
                    == entry["producer"]["outputs"]["active-checker"]["rust_sha256"], "frozen producer output changed")
            frozen_lowerer = run.command(f"frozen-lowerer-{suffix}", producer, "project-launcher-projector",
                                         *lowerer["pins"], stdin_path=lowerer_row)
            require(not frozen_lowerer.stderr and sha256(frozen_lowerer.stdout).hexdigest()
                    == entry["producer"]["outputs"]["active-lowerer"]["rust_sha256"], "frozen lowerer changed")
            launcher_rust = output / f"compiler-{suffix}.rs"
            launcher_rust.write_bytes(launcher_route(launcher_base, inventory, generated.stdout))
            launcher = launcher_rust.with_suffix("")
            build(run, args, launcher_rust, launcher, level, (f"llmlang_native={stdio}", f"hello_sha={shared}"))
            for index, (name, path) in enumerate(old_paths.items()):
                control = parity[name]
                result = run.command(f"frozen-{suffix}-{index}", launcher, stdin_path=path, exit_status=control["status"])
                require(sha256(result.stdout).hexdigest() == control["stdout_sha256"]
                        and sha256(result.stderr).hexdigest() == control["stderr_sha256"], f"{name}: frozen frame changed")
            hello_rust = output / f"hello-{suffix}.rs"
            accepted = run.emit(f"hello-{suffix}", launcher, package, hello_rust)
            if expected_hello is None:
                expected_hello = accepted.stdout
            require(expected_hello == accepted.stdout, "Hello Rust differs between compiler generations")
            for name, target, dep_root in (("corrupt-index", damaged, dependencies),
                                           ("wrong-dependency", package, wrong_deps),
                                           ("unknown-package", dependencies / "stdlib", dependencies)):
                run.environment["LLMLANG_HELLO_DEPENDENCIES"] = str(dep_root)
                refused = run.command(f"{name}-{suffix}", launcher, target, exit_status=1)
                require(not (refused.stdout or refused.stderr), "package refusal emitted Rust")
            run.environment["LLMLANG_HELLO_DEPENDENCIES"] = str(dependencies)
            hello_elf = hello_rust.with_suffix("")
            hello.link(run, args, hello_rust, hello_elf, level)
            observations = observe_cases(hello_elf, cases, output)
            require(observations == native["cases"], "Hello runtime differs from native seed")
            passes[label].append({"generation": generation, "producer_sha256": digest(producer),
                                  "original_producer_rust_sha256": sha256(producer_base).hexdigest(),
                                  "original_launcher_rust_sha256": sha256(launcher_base).hexdigest(),
                                  "regenerated_module_sha256": sha256(generated.stdout).hexdigest(),
                                  "launcher_sha256": digest(launcher), "hello_rust_sha256": digest(hello_rust),
                                  "frozen_frames": len(old_cases), "hello_cases": observations})
        require(len(passes[label]) == 2, "missing measured generation")
    report = output / "hello-stage-cycle.json"
    report.write_text(json.dumps({"scope": "captured-measured-cycle-hello-extension", "cycle_source": CYCLE,
                                  "cycle_receipt_sha256": args.cycle_receipt_sha256, "source_snapshot": snapshot,
                                  "authored_source_row_sha256": digest(row), "module_implementation": impl,
                                  "hex_field_sha256": fields.FIELD_SHA, "authenticated_files": inventory,
                                  "native_reference": native, "passes": passes, "commands": run.commands}, indent=2) + "\n")
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "captures"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    for name in ("cycle-receipt", "sha-rust", "frame-parity", "reader", "server", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", required=True, type=Path)
        parser.add_argument(f"--{name}-sha256", required=True)
    return verify(parser.parse_args())


if __name__ == "__main__":
    try:
        print(main())
    except (BootstrapError, OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
