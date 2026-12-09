"""Verify live two-generation regeneration of the complete bound v24 package."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

from bootstrap import v24_entry_rewrite as entry, v24_link_closure as closure, v24_own_package as prior
from bootstrap.native_source_seam import IsolatedTransport, RUNTIME_FILES
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, native_artifact, require


CLOSURE_RECEIPT = "cc8c24febc4441c91a3ac149574c2312922dcc39689fe44dee09099cdff138d7"
HOST_SHA256 = "053e142cfe1414a1dfa3d00a705c82af1351ada2b2d9099df265f47546c3a0f2"
FULL_FRAME_SHA256 = "9dc5d186bc943a610e932125837d3b9d5eebbf6e8da59056247f752106141681"
REWRITER = "184ee0382ceda231744b3f3fe8e0b4f7876466bf3461b099bec057ba1a61acb9"
FULL_SCOPE = "adr016-v24-full-lowerer-emission-v1"
NATIVE_SCOPE = "adr016-v24-bound-full-lowerer-authored-rewrite"
NATIVE_REVISION = "0a7c2be794d52a2c090846292635f5bbfad04388"
NATIVE_BODY_SHA256 = "54e5214706f951deb95a2bd51848cbbff6d85fafecdaf459945b19ebcef524ee"
NATIVE_AUTHORED_ENTRY = "1edc1c0f99c3101331ac20ee23256a3903601f88a6b173b0e144f9ae6cb409a4"
NATIVE_AUTHORED_RUST_SHA256 = "ae0a183bb4048015e3eec64d6e33e9a33e9788a3d9c3281dac1c440653ed3e67"
NATIVE_SHA_SOURCE = {
    "revision": "ab3a56d392fc9d2b9dda45acbfe714f942fd8108",
    "implementation": "b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9",
}
NATIVE_RUST_SHA256 = "77c5ad8e6a9ba3578f177a597dd587baa2f14f8376cbfb38de00fe046245176a"
NATIVE_RUST_BYTES = 124869
OPT_LEVELS = ("O0", "O3")
PACKAGE_OPERATION = "project-v24-module"
BWRAP_SHA256 = "573236e5328ac2ebb08f59ae3a9805b4f8d12bdef14be8af4450d5463294985f"
DYNAMIC_RUNTIME_SHA256 = (
    "8642358c60bdf4579911381070c69cc7b1a447809b73d483ce799c4421609d21",
    "cc7377e8816cefadbb4ee083f5387f67a4a883d90bc273160842a6ac075af662",
    "30c61ab012a4241bed033725a09b61f5fdd3bb7df95ee852d0b096520524c7af",
)
RUST_LITERALS = re.compile(closure.LITERALS, re.S)
IMPORT_CODE = re.compile(rb"\binclude(?:_bytes|_str)?\s*!|#\s*\[\s*(?:path|link)\b")


def pins_match(path, pin, description):
    require(isinstance(pin, str) and re.fullmatch("[0-9a-f]{64}", pin) and digest(path) == pin,
            f"{description}: SHA-256 differs")


def evidence(args):
    require(args.full_lowerer_evidence is not None and args.full_lowerer_evidence_sha256 is not None
            and args.stage1 is not None, "FullLowererEvidenceMissing: a published emission receipt and Stage 1 ELFs are required")
    pins_match(args.full_lowerer_evidence, args.full_lowerer_evidence_sha256, "full-lowerer emission receipt")
    data = json.loads(args.full_lowerer_evidence.read_bytes())
    require(data["scope"] == FULL_SCOPE and data["snapshot"] == prior.SNAPSHOT
            and data["implementation"] == prior.FULL_LOWERER and data["row_bytes"] == 125128
            and data["frame_sha256"] == FULL_FRAME_SHA256 and data["dependencies"] == prior.DEPENDENCIES,
            "FullLowererEvidenceInvalid: require the actual v24 emitted result")
    require(re.fullmatch(r"project-[a-z0-9-]+", data["operation"])
            and data["rust_sha256"] == NATIVE_RUST_SHA256 and data["native_revision"] == NATIVE_REVISION,
            "invalid or unverified full-lowerer emission protocol")
    require(set(data["stage1_elf_sha256"]) == set(OPT_LEVELS), "missing Stage 1 ELF pins")
    return data


def module_symbol(impl):
    return {prior.ENTRY: "llmlang_main", REWRITER: "lower_authenticated_source"}.get(
        impl, "llmlang_source_" + impl,
    )


def host_only(raw, inventory, bundle):
    require({impl for impl, row in inventory.items() if row["origin"] == "not_linked"} == {REWRITER},
            "unexpected previous package inventory")
    spans = [closure.named_span(raw, module_symbol(impl)) for impl in inventory if impl != REWRITER]
    spans.append(closure.block_span(raw, rb"(?m)^mod regenerated_v24"))
    require(len(spans) == 33, "expected 32 definitions and the prior checker adapter")
    for start, _, end in sorted(spans, reverse=True):
        raw = raw[:start] + raw[end:]
    require(entry.checksum(raw) == HOST_SHA256, "host-only scaffold differs")
    declarations = re.findall(rb"\bfn\s+(llmlang_source_[0-9a-f]{64}|llmlang_main|lower_authenticated_source)\b",
                              RUST_LITERALS.sub(b" ", raw))
    active = {symbol.decode().removeprefix("llmlang_source_") for symbol in declarations}
    require(not active.intersection(inventory) and not active.intersection((module_symbol(prior.ENTRY),
                                                                           module_symbol(REWRITER))),
            "compiler-owned function survived the host-only split")
    dependencies = {}
    for name in prior.DEPENDENCIES:
        source = json.loads((bundle / name / "functions.json").read_bytes())
        for row in source:
            if row["implHash"] in active:
                require(row["implHash"] not in dependencies, "host dependency implementation is ambiguous")
                dependencies[row["implHash"]] = name
    require(set(dependencies) == active, "host scaffold has undeclared implementation definitions")
    return raw, dependencies


def export_row(transport, reader, bundle, functions, signatures, impl, inventory):
    expected = entry.fields(functions, signatures, impl)
    pins = tuple(expected[index].decode() for index in (0, 2, 3))
    raw = transport.call(f"authenticate-{impl[:8]}", reader, "bundle-fields", bundle, prior.SNAPSHOT, prior.PACKAGE, *pins)
    known = inventory[impl]
    require(prior.split_fields(raw) == expected and len(raw) == known["frame_bytes"]
            and entry.checksum(raw) == known["frame_sha256"], f"{impl}: actual canonical frame differs")
    return {"implementation": impl, "pins": pins, "frame": raw, "frame_sha256": entry.checksum(raw),
            "frame_bytes": len(raw), "symbol": module_symbol(impl)}


def projection(row, operation):
    if operation == PACKAGE_OPERATION:
        return (operation, prior.SNAPSHOT, prior.PACKAGE, *row["pins"], *prior.DEPENDENCIES.values())
    return (operation, *row["pins"], prior.DEPENDENCIES["builtin"], prior.DEPENDENCIES["stdlib"])


def bad_projection_signature(argv):
    index = 5 if argv[0] == PACKAGE_OPERATION else 3
    return (*argv[:index], "0" * 64, *argv[index + 1:])


def exact_module(raw, symbol):
    require(not IMPORT_CODE.search(RUST_LITERALS.sub(b" ", raw)), f"{symbol}: emission imports extra build input")
    require(closure.exact_bytes(raw, closure.named_span(raw, symbol)) == raw.strip(),
            f"{symbol}: expected one complete Rust definition")


def assemble(host, inventory, generated):
    require(set(generated) == set(inventory), "IncompleteModuleSet: refusing to link missing or extra definitions")
    return host + b"".join(b"\n" + generated[impl] + b"\n" for impl in sorted(inventory))


def omit_control(run, args, opt, label, host, generated, rows, archive):
    failures = {}
    scratch = run.root / "omission.rs"
    for impl, row in rows.items():
        remaining = set(generated) - {impl}
        scratch.write_bytes(assemble(host, remaining, {key: generated[key] for key in remaining}))
        target = scratch.with_suffix(".rmeta")
        check = run.command(f"omit-{label}-{impl[:8]}", args.rustc, "--edition=2021", "--target", TARGET,
                            "-C", f"opt-level={opt}", "-C", "overflow-checks=yes", "--emit=metadata",
                            "--error-format=short", "--extern", f"llmlang_native={archive}",
                            scratch, "-o", target, exit_status=1)
        name = row["symbol"].encode()
        require(not target.exists() and any(
                    name in line and (b"E0425" in line or b"E0432" in line) for line in check.stderr.splitlines()
                ), f"{impl}: missing definition did not fail for its symbol")
        failures[impl] = row["symbol"]
    scratch.unlink()
    return failures


def prepare(args):
    for name in ("reader", "rustc", "linker", "bwrap"):
        binary = executable(getattr(args, name))
        pins_match(binary, BWRAP_SHA256 if name == "bwrap" else prior.PINS[name], name)
        setattr(args, name, binary)
    for path, pin in zip(RUNTIME_FILES, DYNAMIC_RUNTIME_SHA256, strict=True):
        pins_match(Path(path), pin, "loader/runtime")
    previous, captured = args.previous.resolve(strict=True), args.closure.resolve(strict=True)
    links, earlier = captured / "v24-link-closure.json", previous / "v24-entry-rewrite.json"
    pins_match(links, CLOSURE_RECEIPT, "linked proof")
    pins_match(earlier, closure.BASE_RECEIPT, "earlier proof")
    args.bundle = args.bundle.resolve(strict=True)
    link = json.loads(links.read_bytes())
    base = json.loads(earlier.read_bytes())
    manifest = json.loads((args.bundle / "stage0-bundle.json").read_bytes())
    require(manifest == {
        "profile": "llmlang.stage0.linux-x86_64.v1",
        "package": {"path": prior.PACKAGE, "snapshot_id": prior.SNAPSHOT},
        "dependencies": [{"path": name, "snapshot_id": pin} for name, pin in prior.DEPENDENCIES.items()],
    }, "incorrect v24 package bundle")
    prior.indexed_bindings(args.bundle / prior.PACKAGE)
    functions, signatures = entry.inventory(args.bundle)
    inventory = base["all_v24_rows"]
    require(set(functions) == set(inventory) and len(inventory) == 33, "incorrect v24 source inventory")
    seed_free_hosts = []
    for label in OPT_LEVELS:
        substrate = captured / f"compiler-{label}.rs"
        pins_match(substrate, link["levels"][label]["rust_sha256"], "v24 Runtime ABI source")
        seed_free_hosts.append(host_only(substrate.read_bytes(), inventory, args.bundle))
    require(seed_free_hosts[0] == seed_free_hosts[1], "host-only inputs differ across optimization levels")
    host, dependencies = seed_free_hosts[0]
    return previous, captured, link, base, functions, signatures, inventory, host, dependencies


def preflight(args, run, prepared):
    _, captured, link, _, functions, signatures, inventory, host, dependencies = prepared
    reads = IsolatedTransport(args.bwrap, args.reader, args.reader)
    full = export_row(reads, args.reader, args.bundle, functions, signatures, prior.FULL_LOWERER, inventory)
    positive = export_row(reads, args.reader, args.bundle, functions, signatures, REWRITER, inventory)
    require(full["frame_sha256"] == FULL_FRAME_SHA256 and full["frame_bytes"] == 125128, "incorrect full-lowerer frame")
    require(prior.FULL_LOWERER not in dependencies, "full lowerer classified as host support")
    calls = {}
    for label in OPT_LEVELS:
        candidate = executable(captured / f"compiler-{label}")
        pins_match(candidate, link["levels"][label]["elf"]["sha256"], "current v24 hybrid")
        transport = IsolatedTransport(args.bwrap, args.reader, candidate)
        good = transport.call(f"current-{label}-rewriter", candidate, *projection(positive, "project-launcher-projector"),
                              stdin=positive["frame"])
        require(entry.checksum(good) == "dfeb31d3c06ec53a7bb17f4077f4928ce874e23100d1f465f77513c104855f02",
                "current actual rewriter positive control differs")
        transport.call(f"current-{label}-full-lowerer", candidate, *projection(full, "project-launcher-projector"),
                       stdin=full["frame"], status=1)
        calls[label] = transport.commands
    # The real full-lowerer row must refuse assembly when no emitted module is available.
    try:
        assemble(host, inventory, {})
    except BootstrapError as error:
        require("IncompleteModuleSet" in str(error), "incomplete assembly reported an unrelated error")
    else:
        raise BootstrapError("missing full-lowerer output was accepted")
    receipt = run.root / "v24-two-stage-preflight.json"
    receipt.write_text(json.dumps({
        "scope": "adr016-v24-two-stage-preflight-incomplete", "package_source": prior.SOURCE,
        "snapshot": prior.SNAPSHOT, "missing_implementation": prior.FULL_LOWERER,
        "full_lowerer_frame_sha256": full["frame_sha256"], "full_lowerer_frame_bytes": full["frame_bytes"],
        "host_scaffold_sha256": HOST_SHA256,
        "retained_dependency_implementations": dependencies, "reader": reads.commands, "current_compiler": calls,
    }, indent=2, sort_keys=True) + "\n")
    return receipt


def emit_all(args, candidate, label, rows, publication):
    transport = IsolatedTransport(args.bwrap, args.reader, candidate)
    generated = {}
    ordered = [prior.FULL_LOWERER, *(impl for impl in rows if impl != prior.FULL_LOWERER)]
    for impl in ordered:
        row = rows[impl]
        argv = projection(row, publication["operation"])
        out = transport.call(f"{label}-{impl[:8]}", candidate, *argv, stdin=row["frame"])
        exact_module(out, row["symbol"])
        if impl == prior.FULL_LOWERER:
            require(entry.checksum(out) == publication["rust_sha256"], "FullLowererEmissionDiffers")
        generated[impl] = out
    full = rows[prior.FULL_LOWERER]
    target = projection(full, publication["operation"])
    transport.call(f"{label}-truncated-full-lowerer", candidate, *target, stdin=full["frame"][:-1], status=1)
    invalid = bad_projection_signature(target)
    transport.call(f"{label}-wrong-full-lowerer-pin", candidate, *invalid, stdin=full["frame"], status=1)
    return generated, transport.commands


def runtime(args, candidate, fixtures, baseline):
    transport = IsolatedTransport(args.bwrap, args.reader, candidate)
    for name, (path, status, argv, expected) in fixtures.items():
        result = transport.call(name, candidate, *argv, stdin=path.read_bytes(), status=status)
        require(entry.checksum(result) == expected
                and transport.commands[-1]["stderr_sha256"] == baseline["outcomes"][name]["stderr_sha256"],
                f"{name}: compiler runtime result differs")
    return transport.commands


def native_link(args, run, prepared):
    """Consume the standalone authored producer's live output in a one-pass build."""
    previous, captured, link, base, functions, signatures, inventory, _, dependencies = prepared
    native = args.native_rewrite.resolve(strict=True)
    publication_path = native / "v24-full-lowerer-rewrite.json"
    pins_match(publication_path, args.native_rewrite_sha256, "standalone authored rewrite receipt")
    publication = json.loads(publication_path.read_bytes())
    require(publication["scope"] == NATIVE_SCOPE and publication["bundle_snapshot"] == prior.SNAPSHOT
            and publication["source"] == prior.SOURCE and publication["implementation"] == prior.FULL_LOWERER
            and publication["frame_bytes"] == 125128 and publication["frame_sha256"] == FULL_FRAME_SHA256
            and publication["authored_body_sha256"] == NATIVE_BODY_SHA256
            and publication["authored_entry"] == NATIVE_AUTHORED_ENTRY
            and publication["authored_rust_sha256"] == NATIVE_AUTHORED_RUST_SHA256
            and publication["sha256_source"] == NATIVE_SHA_SOURCE
            and publication["native_span_sha256"] == NATIVE_RUST_SHA256,
            "standalone authored rewrite does not match the published v24 source")
    reader = IsolatedTransport(args.bwrap, args.reader, args.reader)
    full, own, rewriter = (
        export_row(reader, args.reader, args.bundle, functions, signatures, impl, inventory)
        for impl in (prior.FULL_LOWERER, prior.ENTRY, REWRITER)
    )
    fixtures = closure.existing_fixtures(previous, base)
    args_for_full = ("lower-v24-full-lowerer", prior.SNAPSHOT, prior.PACKAGE, *full["pins"],
                     *prior.DEPENDENCIES.values())
    outputs, levels = [], {}
    for label in OPT_LEVELS:
        opt = int(label[1:])
        producer = executable(native / f"authored-rewrite-{label}")
        built = publication["levels"][label]
        pins_match(producer, built["artifact"]["sha256"], "standalone authored producer")
        transport = IsolatedTransport(args.bwrap, args.reader, producer)
        raw = transport.call(f"live-full-lowerer-{label}", producer, *args_for_full, stdin=full["frame"])
        require(len(raw) == NATIVE_RUST_BYTES and entry.checksum(raw) == built["rust_sha256"] == NATIVE_RUST_SHA256,
                "published and live full-lowerer Rust differ")
        exact_module(raw, full["symbol"])
        transport.call(f"live-full-lowerer-truncated-{label}", producer, *args_for_full,
                       stdin=full["frame"][:-1], status=1)
        transport.call(f"live-full-lowerer-wrong-pin-{label}", producer,
                       *args_for_full[:5], "0" * 64, *args_for_full[6:], stdin=full["frame"], status=1)
        substrate = captured / f"compiler-{label}.rs"
        pins_match(substrate, link["levels"][label]["rust_sha256"], "previous 31-definition link")
        prior_rust = substrate.read_bytes()
        start, _, end = closure.named_span(prior_rust, full["symbol"])
        # The published function includes one separator byte after its brace.
        require(raw.endswith(b" ") and prior_rust[end:end + 1] == b" ", "full lowerer assembly seam differs")
        source = run.root / f"live-native-linked-{label}.rs"
        source.write_bytes(prior_rust[:start] + raw + prior_rust[end + 1:])
        outputs.append(source.read_bytes())
        archive = args.captures / (prior.ARCHIVE + ("-opt.rlib" if opt == 3 else ".rlib"))
        pins_match(archive, link["levels"][label]["host_archive_sha256"], "host stdio archive")
        result = source.with_suffix("")
        prior.link(run, args, source, result, opt, archive)
        missing = run.root / f"omission-{label}.rs"
        missing.write_bytes(prior_rust[:start] + prior_rust[end + 1:])
        absent = missing.with_suffix("")
        denied = run.command(f"omit-native-full-{label}", args.rustc, "--edition=2021", "--target", TARGET,
                             "-C", f"opt-level={opt}", "--emit=metadata", "--error-format=short",
                             "--extern", f"llmlang_native={archive}", missing, "-o", absent, exit_status=1)
        require(not absent.exists() and any(
                    full["symbol"].encode() in line and b"E0425" in line for line in denied.stderr.splitlines()
                ), "omitting live full-lowerer result did not fail for its symbol")
        old_rows = link["levels"][label]["regenerated_and_linked"]
        omissions = closure.run_omissions(run, args, source.read_bytes(), archive, opt, old_rows)
        omissions[full["symbol"]] = "E0425"
        controls = IsolatedTransport(args.bwrap, args.reader, result)
        positive = controls.call("existing-rewriter-projection", result, *projection(rewriter, "project-launcher-projector"),
                                 stdin=rewriter["frame"])
        require(entry.checksum(positive) == "dfeb31d3c06ec53a7bb17f4077f4928ce874e23100d1f465f77513c104855f02",
                "linked compiler no longer projects the existing rewriter")
        for row in (own, full):
            controls.call(f"own-package-refusal-{row['implementation'][:8]}", result,
                          *projection(row, "project-launcher-projector"), stdin=row["frame"], status=1)
        levels[label] = {"native_producer": native_artifact(producer), "emission": transport.commands,
                         "linked_compiler": native_artifact(result), "linked_rust_sha256": digest(source),
                         "full_lowerer_rust_sha256": entry.checksum(raw), "omissions": omissions,
                         "runtime_cases": runtime(args, result, fixtures, base), "own_package_controls": controls.commands}
    require(outputs[0] == outputs[1], "one-pass linked Rust differs at O0 and O3")
    receipt = run.root / "v24-native-one-pass.json"
    receipt.write_text(json.dumps({
        "scope": "adr016-v24-native-full-lowerer-one-pass-link",
        "native_source_revision": NATIVE_REVISION, "native_receipt_sha256": args.native_rewrite_sha256,
        "source": prior.SOURCE, "snapshot": prior.SNAPSHOT, "entry": prior.ENTRY, "active_definition_count": 32,
        "earlier_definitions_receipt_sha256": CLOSURE_RECEIPT,
        "authored_snapshot": publication["authored_snapshot"], "authored_body_sha256": NATIVE_BODY_SHA256,
        "authored_emitter_rust_sha256": NATIVE_AUTHORED_RUST_SHA256, "sha256_source": NATIVE_SHA_SOURCE,
        "preparation_server_sha256": publication["server_sha256"],
        "full_lowerer": {key: value for key, value in full.items() if key != "frame"},
        "retained_runtime_dependency_implementations": dependencies,
        "reader_invocations": reader.commands, "levels": levels, "host_invocations": run.commands,
    }, indent=2, sort_keys=True) + "\n")
    return receipt


def verify(args):
    publication = None if args.preflight or args.native_rewrite else evidence(args)
    run = Run(args.output.resolve(), args.output.resolve())
    prepared = prepare(args)
    if args.preflight:
        return preflight(args, run, prepared)
    if args.native_rewrite:
        return native_link(args, run, prepared)
    previous, _, link, base, functions, signatures, inventory, host, dependencies = prepared
    transport = IsolatedTransport(args.bwrap, args.reader, args.reader)
    rows = {impl: export_row(transport, args.reader, args.bundle, functions, signatures, impl, inventory)
            for impl in sorted(inventory) if inventory[impl]["origin"] != "not_linked"}
    require(len(rows) == 32, "wrong linked package definition count")
    full = rows[prior.FULL_LOWERER]
    require(full["frame_sha256"] == publication["frame_sha256"] and full["frame_bytes"] == publication["row_bytes"],
            "published full-lowerer input differs from actual package")
    fixtures = closure.existing_fixtures(previous, base)
    previous_elfs = {level["elf"]["sha256"] for level in link["levels"].values()}
    previous_elfs.update(level["seed"]["sha256"] for level in base["levels"].values())
    expected, levels = None, {}
    for label in OPT_LEVELS:
        opt = int(label[1:])
        stage1 = executable(args.stage1.resolve(strict=True) / f"compiler-{label}")
        pins_match(stage1, publication["stage1_elf_sha256"][label], "published Stage 1 executable")
        require(digest(stage1) not in previous_elfs, "historical Stage 0 or hybrid executable cannot certify two stages")
        archive = args.captures / (prior.ARCHIVE + ("-opt.rlib" if opt == 3 else ".rlib"))
        pins_match(archive, link["levels"][label]["host_archive_sha256"], "host stdio archive")
        generation_inputs = stage1
        passes = []
        for name in ("stage1-output", "stage2-output"):
            generation = f"{name}-{label}"
            modules, commands = emit_all(args, generation_inputs, generation, rows, publication)
            raw = assemble(host, rows, modules)
            if expected is None:
                expected = modules, raw
            require(expected == (modules, raw), f"{generation}: raw module or assembled Rust differs")
            source = run.root / f"{generation}.rs"
            source.write_bytes(raw)
            result = source.with_suffix("")
            prior.link(run, args, source, result, opt, archive)
            omissions = omit_control(run, args, opt, generation, host, modules, rows, archive)
            passes.append({
                "generation": name, "producer": native_artifact(generation_inputs), "linked": native_artifact(result),
                "complete_rust_sha256": digest(source), "invocations": commands, "omissions": omissions,
                "modules": {impl: {"pins": row["pins"], "frame_sha256": row["frame_sha256"],
                                   "frame_bytes": row["frame_bytes"], "linked_symbol": row["symbol"],
                                   "rust_sha256": entry.checksum(modules[impl])} for impl, row in rows.items()},
                "runtime_cases": runtime(args, result, fixtures, base),
            })
            generation_inputs = result
        levels[label] = {"published_stage1_runtime_cases": runtime(args, stage1, fixtures, base),
                         "stdio_archive_sha256": digest(archive), "passes": passes}
    final = run.root / "v24-two-stage.json"
    final.write_text(json.dumps({
        "scope": "adr016-v24-two-generation-current-package",
        "package_source": prior.SOURCE, "snapshot": prior.SNAPSHOT, "bound_entry": prior.ENTRY,
        "dependencies": prior.DEPENDENCIES, "full_lowerer_evidence_sha256": args.full_lowerer_evidence_sha256,
        "host": {"scaffold_sha256": HOST_SHA256,
                 "file_dependencies": dependencies, "reader_elf_sha256": prior.PINS["reader"],
                 "frame_verification": "maintained reader and host SHA-256", "bwrap_sha256": BWRAP_SHA256,
                 "dynamic_runtime_sha256": dict(zip(RUNTIME_FILES, DYNAMIC_RUNTIME_SHA256, strict=True)),
                 "toolchain": {name: prior.PINS[name] for name in ("rustc", "linker")}},
        "reader_invocations": transport.commands, "levels": levels, "host_invocations": run.commands,
    }, indent=2, sort_keys=True) + "\n")
    return final


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "closure", "bundle", "captures", "reader", "rustc", "linker", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--bwrap", type=Path, default=Path("/usr/bin/bwrap"))
    parser.add_argument("--stage1", type=Path)
    parser.add_argument("--full-lowerer-evidence", type=Path)
    parser.add_argument("--full-lowerer-evidence-sha256")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--preflight", action="store_true")
    mode.add_argument("--native-rewrite", type=Path)
    parser.add_argument("--native-rewrite-sha256")
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
