"""Authenticate and measure the exact 32-module bound v24 package request set."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

from bootstrap import v24_entry_rewrite as entry, v24_link_closure as closure, v24_own_package as prior
from bootstrap import v24_two_stage as stage
from bootstrap.native_source_seam import IsolatedTransport, RUNTIME_FILES
from bootstrap_conformance import BootstrapError, Run, digest, executable, native_artifact, require


PROVIDER_SCOPE = "adr016-v24-authored-selected-row-package-launcher-v1"
HEX = re.compile(r"[0-9a-f]{64}")


def prepare_inputs(args, run, *, exporter=None):
    tools = {"bwrap": stage.BWRAP_SHA256}
    if exporter is None:
        tools["reader"] = prior.PINS["reader"]
    for name, pin in tools.items():
        path = executable(getattr(args, name))
        stage.pins_match(path, pin, name)
        setattr(args, name, path)
    for path, pin in zip(RUNTIME_FILES, stage.DYNAMIC_RUNTIME_SHA256, strict=True):
        stage.pins_match(Path(path), pin, "isolated process runtime")
    args.bundle = args.bundle.resolve(strict=True)
    args.package = args.bundle / prior.PACKAGE
    args.dependencies = args.bundle
    bundle = prior.seal_bundle(run, args, prior.frozen_packages(run, args.checkout))
    args.bundle = bundle
    if exporter is not None:
        # The authored exporter authenticates the manifest's bytes as part
        # of its authority, including the published indentation.
        manifest = bundle / "stage0-bundle.json"
        manifest.write_text(json.dumps(json.loads(manifest.read_bytes()), indent=2) + "\n")
    binding = prior.indexed_bindings(bundle / prior.PACKAGE)
    functions, signatures = entry.inventory(bundle)
    prototypes = {impl: entry.frame(entry.fields(functions, signatures, impl)) for impl in sorted(functions)}
    require(len(prototypes) == 33 and stage.REWRITER in prototypes, "expected the exact v24 declaration inventory")
    del prototypes[stage.REWRITER]
    expected = {impl: {"frame_sha256": entry.checksum(frame), "frame_bytes": len(frame)}
                for impl, frame in prototypes.items()}
    reader = exporter if exporter is not None else IsolatedTransport(args.bwrap, args.reader, args.reader)
    rows = {impl: stage.export_row(reader, reader.reader, bundle, functions, signatures, impl, expected)
            for impl in prototypes}
    own = rows[prior.ENTRY]
    own_fields = prior.split_fields(own["frame"])
    require(own_fields[4:6] == [b"x86_64", b"linux"]
            and own_fields[-1] == b"(args: LaunchArgs) -> ExitStatus"
            and own["symbol"] == "llmlang_main", "wrong native package entry")
    full = rows[prior.FULL_LOWERER]
    require(full["frame_bytes"] == 125128 and full["frame_sha256"] == stage.FULL_FRAME_SHA256,
            "wrong current full-lowerer frame")
    reader.call("wrong-reader-signature", reader.reader, "bundle-fields", bundle, prior.SNAPSHOT,
                prior.PACKAGE, *own["pins"][:2], "0" * 64, status=1)
    reader.call("wrong-reader-snapshot", reader.reader, "bundle-fields", bundle, "0" * 64,
                prior.PACKAGE, *own["pins"], status=1)
    return rows, binding, reader.commands


def publication(args):
    require(args.provider is not None and args.provider_sha256 is not None, "AuthoredProviderRequired")
    source = args.provider.resolve(strict=True)
    stage.pins_match(source, args.provider_sha256, "authored provider receipt")
    data = json.loads(source.read_bytes())
    require(data["scope"] == PROVIDER_SCOPE and data["package_source"] == prior.SOURCE
            and data["snapshot"] == prior.SNAPSHOT and data["entry"] == prior.ENTRY
            and data["platform"] == ["x86_64", "linux"] and data["dependencies"] == prior.DEPENDENCIES
            and data["operation"] == stage.PACKAGE_OPERATION
            and data["full_frame_sha256"] == stage.FULL_FRAME_SHA256
            and data["full_rust_sha256"] == stage.NATIVE_RUST_SHA256
            and re.fullmatch(r"[0-9a-f]{40}", data["provider_revision"]),
            "AuthoredProviderReceiptInvalid: expected a provider linked into the actual v24 package launcher")
    require(set(data["levels"]) == set(stage.OPT_LEVELS), "both provider optimization levels are required")
    return source.parent, data


def measured_compiler(location, level, published):
    level_dir = location / level
    compiler = executable(level_dir / "compiler")
    stage.pins_match(compiler, published["compiler_elf_sha256"], "authored provider compiler")
    source = level_dir / "compiler.rs"
    provider = level_dir / "selected-row-provider.rs"
    stage.pins_match(source, published["compiler_rust_sha256"], "authored provider compiler Rust")
    stage.pins_match(provider, published["provider_rust_sha256"], "authored provider linked Rust")
    rust = provider.read_bytes()
    require(rust.strip() and source.read_bytes().count(rust) == 1,
            "pinned provider bytes must appear once in the measured compiler source")
    return compiler, {"compiler": native_artifact(compiler), "provider_rust_sha256": digest(provider),
                      "compiler_rust_sha256": digest(source)}


def negative_requests(transport, compiler, rows):
    for impl in (prior.ENTRY, prior.FULL_LOWERER):
        row = rows[impl]
        argv = stage.projection(row, stage.PACKAGE_OPERATION)
        fields = prior.split_fields(row["frame"])
        changed = fields[1][:12] + bytes((fields[1][12] ^ 1,)) + fields[1][13:]
        variants = {
            "signature": (stage.bad_projection_signature(argv), row["frame"]),
            "contract": ((*argv[:4], "0" * 64, *argv[5:]), row["frame"]),
            "dependency-order": ((*argv[:6], *reversed(argv[6:])), row["frame"]),
            "truncated": (argv, row["frame"][:-1]),
            "body-with-same-pins": (argv, entry.frame([fields[0], changed, *fields[2:]])),
            "wrong-platform": (argv, entry.frame([*fields[:4], b"aarch64", b"linux", *fields[6:]])),
        }
        for name, (wrong_argv, wrong_frame) in variants.items():
            transport.call(f"{impl[:8]}-{name}", compiler, *wrong_argv, stdin=wrong_frame, status=1)


def measure(args, run, rows, data, location):
    # The earlier verified compile provides host/runtime inputs and fixtures
    # only. Its package definitions are removed before any emitted Rust links.
    _, _, baseline, fixtures_receipt, _, _, _, host, _ = stage.prepare(args)
    fixtures = closure.existing_fixtures(args.previous.resolve(strict=True), fixtures_receipt)
    reference, levels = None, {}
    for level in stage.OPT_LEVELS:
        opt = int(level[1:])
        compiler, origin = measured_compiler(location, level, data["levels"][level])
        require(digest(compiler) != baseline["levels"][level]["elf"]["sha256"],
                "the existing incomplete compiler cannot certify package emission")
        transport = IsolatedTransport(args.bwrap, args.reader, compiler)
        modules = {}
        for impl, row in rows.items():
            rust = transport.call(f"package-{impl[:8]}", compiler,
                                  *stage.projection(row, stage.PACKAGE_OPERATION), stdin=row["frame"])
            stage.exact_module(rust, row["symbol"])
            if impl == prior.FULL_LOWERER:
                require(entry.checksum(rust) == stage.NATIVE_RUST_SHA256, "full lowerer differs from published emission")
            modules[impl] = rust
        negative_requests(transport, compiler, rows)
        combined = stage.assemble(host, rows, modules)
        if reference is None:
            reference = modules, combined
        require(reference == (modules, combined), "emitted package Rust differs across optimization levels")
        archive = args.captures / (prior.ARCHIVE + ("-opt.rlib" if opt == 3 else ".rlib"))
        stage.pins_match(archive, baseline["levels"][level]["host_archive_sha256"], "host stdio archive")
        source = run.root / f"provider-package-{level}.rs"
        source.write_bytes(combined)
        output = source.with_suffix("")
        prior.link(run, args, source, output, opt, archive)
        levels[level] = {
            "provider": origin, "emission": transport.commands, "linked": native_artifact(output),
            "linked_rust_sha256": digest(source), "module_rust_sha256": {impl: entry.checksum(rust)
                                                                       for impl, rust in modules.items()},
            "runtime": stage.runtime(args, output, fixtures, fixtures_receipt),
            "omissions": stage.omit_control(run, args, opt, f"provider-{level}", host, modules, rows, archive),
        }
    return levels


def verify(args):
    published = None if args.authenticate_only else publication(args)
    if published:
        require(all(getattr(args, name) is not None for name in ("previous", "closure", "captures", "rustc", "linker")),
                "complete package measurement requires the pinned host and fixture inputs")
    run = Run(args.output.resolve(), args.output.resolve())
    rows, binding, calls = prepare_inputs(args, run)
    frames_pin = entry.checksum(b"".join(row["frame"] for row in rows.values()))
    record = {"source": prior.SOURCE, "snapshot": prior.SNAPSHOT, "dependencies": prior.DEPENDENCIES,
              "native_binding": binding, "platform": ["x86_64", "linux"], "frames_sha256": frames_pin,
              "rows": {impl: {key: value for key, value in row.items() if key != "frame"} for impl, row in rows.items()},
              "reader_invocations": calls}
    if published:
        location, data = published
        require(HEX.fullmatch(data["frames_sha256"]) and data["frames_sha256"] == frames_pin,
                "provider receipt covers different package frames")
        record.update({"scope": "adr016-v24-authored-package-emission-one-pass",
                       "provider_receipt_sha256": args.provider_sha256,
                       "levels": measure(args, run, rows, data, location)})
        name = "v24-provider-package.json"
    else:
        record["scope"] = "adr016-v24-authenticated-package-request-set"
        name = "v24-package-requests.json"
    result = run.root / name
    result.write_text(json.dumps(record, indent=2, sort_keys=True) + "\n")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "bundle", "reader", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("previous", "closure", "captures", "rustc", "linker"):
        parser.add_argument(f"--{name}", type=Path)
    parser.add_argument("--bwrap", type=Path, default=Path("/usr/bin/bwrap"))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--authenticate-only", action="store_true")
    mode.add_argument("--provider", type=Path)
    parser.add_argument("--provider-sha256")
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        # Missing provider is an ordinary refusal from the complete package entry point.
        if str(error) != "AuthoredProviderRequired":
            print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
