"""Drive one measured v24 package projection through the bound command entry."""

import argparse
import json
from pathlib import Path
import subprocess
import sys

from bootstrap import v24_entry_rewrite as entry, v24_link_closure as closure, v24_own_package as prior
from bootstrap import v24_two_stage as stage
from bootstrap.native_source_seam import IsolatedTransport
from bootstrap_conformance import BootstrapError, Run, digest, executable, native_artifact, require


NATIVE_RECEIPT = "ab4a485edcc1e2365435aae2656f1cbade2ccc306fcbb75e34f0539b4b668f19"
FIELD_SIGNATURE = "6121931ff48bc84a61d2112fc1c9f15a84833e5cdd1c0beba44aa5454b336585"
OLD_FIELD_RUST = "6d43a1750d725a818e3a39513333304dad2d9819fcf658d21a53a99162b4016e"
MAXIMUM_FRAME = 125128


def authored_dispatch(canonical):
    """Extend the authenticated launcher with an exact package operation and the legacy field scanner route."""
    body = canonical.decode("ascii")
    operation = '        6 if &args[0][..] == b"project-launcher-projector" => 11,\n'
    body = closure.replace_once(body, operation, operation +
                                f'        9 if &args[0][..] == b"{stage.PACKAGE_OPERATION}" => 12,\n')
    conditions = (
        (1, prior.SNAPSHOT), (2, prior.PACKAGE), (6, prior.DEPENDENCIES["builtin"]),
        (7, prior.DEPENDENCIES["syscalls"]), (8, prior.DEPENDENCIES["stdlib"]),
    )
    gates = " || ".join(f'&args[{index}][..] != b"{value}"' for index, value in conditions)
    reads = '    let mut input = match stdlib :: io :: stdin'
    body = closure.replace_once(body, reads, f'    if mode == 12 && ({gates}) {{ return 1; }}\n' + reads)
    body = closure.replace_once(body, "[0_u8; 98305]", f"[0_u8; {MAXIMUM_FRAME + 1}]")
    body = closure.replace_once(body, "match mode { 11 => 98305,",
                                f"match mode {{ 12 => {MAXIMUM_FRAME + 1}, 11 => 98305,")
    first = "    if mode >= 4 {\n"
    # The existing compiler-owned projector authenticates the field scanner's
    # body and signature. The new entry supplies its v24 linkage name.
    namespace = f"llmlang_source_{entry.FIELD_END}"
    width = len("fn field_end(")
    builtin, stdlib = (prior.DEPENDENCIES[name] for name in ("builtin", "stdlib"))
    route = f'''    if mode == 12 {{
        if &args[3][..] != b"{entry.FIELD_END}" || &args[4][..] != b"{prior.PLAIN}"
            || &args[5][..] != b"{FIELD_SIGNATURE}" {{ return 1; }}
        let projected = call("{prior.FULL_CHECKER}", "{prior.PLAIN}", bytes,
                             &args[3][..], &args[4][..], &args[5][..], b"{builtin}{stdlib}", true);
        if slice::len(&projected[..]) <= {width} || &projected[..{width}] != b"fn field_end(" {{ return 1; }}
        let mut linked = stdlib::to_vec(b"fn {namespace}(");
        stdlib::extend_from_slice(linked, &projected[{width}..]);
        linked
    }} else if mode >= 4 {{
'''
    return closure.replace_once(body, first, route).encode("ascii")


def one_definition(source, symbol, rust):
    start, _, end = closure.named_span(source, symbol)
    return source[:start] + rust + source[end:]


def stage_live_full(transport, producer, row):
    argv = ("lower-v24-full-lowerer", prior.SNAPSHOT, prior.PACKAGE, *row["pins"], *prior.DEPENDENCIES.values())
    code = transport.call("native-live-full", producer, *argv, stdin=row["frame"])
    require(len(code) == stage.NATIVE_RUST_BYTES and entry.checksum(code) == stage.NATIVE_RUST_SHA256,
            "live standalone full lowerer differs")
    stage.exact_module(code, row["symbol"])
    return code


def compare_projection(args, binary, selected, own, full, guard):
    isolation = IsolatedTransport(args.bwrap, args.reader, binary)
    package = stage.projection(selected, stage.PACKAGE_OPERATION)
    prior_args = stage.projection(selected, "project-launcher-projector")
    legacy = isolation.call("legacy-field-projection", binary, *prior_args, stdin=selected["frame"])
    require(entry.checksum(legacy) == OLD_FIELD_RUST, "legacy field scanner Rust differs")
    generated = isolation.call("package-field-projection", binary, *package, stdin=selected["frame"])
    stage.exact_module(generated, selected["symbol"])
    prefix = b"fn field_end("
    require(legacy.startswith(prefix) and generated == b"fn " + selected["symbol"].encode() + b"(" + legacy[len(prefix):],
            "package field projection differs from the authored projector output")
    controls = {
        "wrong-signature": (stage.bad_projection_signature(package), selected["frame"]),
        "wrong-contract": ((*package[:4], "0" * 64, *package[5:]), selected["frame"]),
        "wrong-implementation": ((*package[:3], "0" * 64, *package[4:]), selected["frame"]),
        "wrong-snapshot": ((package[0], "0" * 64, *package[2:]), selected["frame"]),
        "wrong-package": ((*package[:2], "unsupported", *package[3:]), selected["frame"]),
        "wrong-dependency-order": ((*package[:6], *reversed(package[6:])), selected["frame"]),
        "unknown-operation": (("project-v24-unknown", *package[1:]), selected["frame"]),
        "truncated-frame": (package, selected["frame"][:-1]),
        "unsupported-own-entry": (stage.projection(own, stage.PACKAGE_OPERATION), own["frame"]),
        "unsupported-full-lowerer": (stage.projection(full, stage.PACKAGE_OPERATION), full["frame"]),
        "unsupported-but-legacy-projectable": (stage.projection(guard, stage.PACKAGE_OPERATION), guard["frame"]),
    }
    fields = prior.split_fields(selected["frame"])
    fields[1] = fields[1].replace(b"length + 1", b"length + 2", 1)
    altered = entry.frame(fields)
    require(altered != selected["frame"], "missing substantive same-pin mutation")
    controls["same-pin-mutated-field-body"] = (package, altered)
    controls["oversize-frame"] = (package, b"\0" * (MAXIMUM_FRAME + 1))
    for name, (argv, frame) in controls.items():
        isolation.call(name, binary, *argv, stdin=frame, status=1)
    return generated, isolation.commands


def verify(args):
    run = Run(args.output.resolve(), args.output.resolve())
    previous, captured, link, base, functions, signatures, inventory, _, runtime_functions = stage.prepare(args)
    reader = IsolatedTransport(args.bwrap, args.reader, args.reader)
    selected, own, full, guard = (
        stage.export_row(reader, args.reader, args.bundle, functions, signatures, impl, inventory)
        for impl in (entry.FIELD_END, prior.ENTRY, prior.FULL_LOWERER, prior.GUARD)
    )
    require(selected["pins"][2] == FIELD_SIGNATURE, "wrong field scanner signature")
    bad = (*selected["pins"][:2], "0" * 64)
    reader.call("wrong-reader-signature", args.reader, "bundle-fields", args.bundle, prior.SNAPSHOT, prior.PACKAGE,
                *bad, status=1)
    authored = run.root / "dispatch.body"
    authored.write_bytes(authored_dispatch(prior.split_fields(own["frame"])[1]))
    args.native = args.native.resolve(strict=True)
    producer_receipt = args.native / "v24-full-lowerer-rewrite.json"
    stage.pins_match(producer_receipt, NATIVE_RECEIPT, "recreated standalone authored lowerer receipt")
    producer_evidence = json.loads(producer_receipt.read_bytes())
    fixtures = closure.existing_fixtures(previous, base)
    results, expected = {}, None
    for level in stage.OPT_LEVELS:
        opt = int(level[1:])
        measured = link["levels"][level]
        scanner = executable(captured / f"scanner-{level}")
        stage.pins_match(scanner, measured["current_producer"]["sha256"], "authored dispatch scanner")
        emit = IsolatedTransport(args.bwrap, args.reader, scanner)
        signature = prior.split_fields(own["frame"])[-1].decode()
        dispatch = emit.call("regenerate-dispatch", scanner, signature, stdin=authored.read_bytes())
        stage.exact_module(dispatch, own["symbol"])
        standalone = executable(args.native / f"authored-rewrite-{level}")
        stage.pins_match(standalone, producer_evidence["levels"][level]["artifact"]["sha256"],
                         "recreated live standalone full-lowerer producer")
        native = IsolatedTransport(args.bwrap, args.reader, standalone)
        full_rust = stage_live_full(native, standalone, full)
        runtime_archive = args.captures / (prior.ARCHIVE + ("-opt.rlib" if opt == 3 else ".rlib"))
        stage.pins_match(runtime_archive, measured["host_archive_sha256"], "host archive")
        substrate = captured / f"compiler-{level}.rs"
        stage.pins_match(substrate, measured["rust_sha256"], "previous live package definitions")
        source = one_definition(substrate.read_bytes(), full["symbol"], full_rust)
        source = one_definition(source, own["symbol"], dispatch)
        producer_rust = run.root / f"package-dispatch-{level}.rs"
        producer_rust.write_bytes(source)
        producer = producer_rust.with_suffix("")
        prior.link(run, args, producer_rust, producer, opt, runtime_archive)
        generated, requests = compare_projection(args, producer, selected, own, full, guard)
        linked_rust = run.root / f"package-field-linked-{level}.rs"
        linked_rust.write_bytes(one_definition(source, selected["symbol"], generated))
        linked = linked_rust.with_suffix("")
        prior.link(run, args, linked_rust, linked, opt, runtime_archive)
        omission = run.root / f"omit-field-{level}.rs"
        omission.write_bytes(one_definition(source, selected["symbol"], b""))
        absent = omission.with_suffix("")
        denied = run.command(f"omit-field-{level}", args.rustc, "--edition=2021", "--target", stage.TARGET,
                             "--emit=metadata", "--error-format=short", "--extern", f"llmlang_native={runtime_archive}",
                             omission, "-o", absent, exit_status=1)
        require(not absent.exists() and any(selected["symbol"].encode() in line and b"E0425" in line
                    for line in denied.stderr.splitlines()), "fresh field definition omission did not fail")
        current = dispatch, full_rust, generated, source, linked_rust.read_bytes()
        if expected is None:
            expected = current
        require(expected == current, "package dispatch or linked Rust differs across optimization levels")
        results[level] = {
            "producer": native_artifact(producer), "linked_field_compiler": native_artifact(linked),
            "dispatch_rust_sha256": entry.checksum(dispatch), "field_rust_sha256": entry.checksum(generated),
            "full_lowerer_rust_sha256": entry.checksum(full_rust), "complete_linked_rust_sha256": digest(linked_rust),
            "field_omission": "E0425", "dispatcher_emitter": emit.commands,
            "standalone_full_lowerer_emitter": native.commands, "requests": requests,
            "runtime": stage.runtime(args, linked, fixtures, base),
        }
    receipt = run.root / "v24-package-dispatch.json"
    receipt.write_text(json.dumps({
        "scope": "adr016-v24-bound-package-dispatch-one-field",
        "package_source": prior.SOURCE, "snapshot": prior.SNAPSHOT, "actual_bound_entry": prior.ENTRY,
        "entry_extension_body_sha256": digest(authored), "previous_closure_receipt_sha256": stage.CLOSURE_RECEIPT,
        "standalone_full_lowerer_receipt_sha256": NATIVE_RECEIPT,
        "selected": {key: val for key, val in selected.items() if key != "frame"},
        "reader_invocations": reader.commands, "levels": results, "runtime_dependencies": runtime_functions,
        "host_invocations": run.commands,
    }, indent=2, sort_keys=True) + "\n")
    return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "closure", "bundle", "captures", "native", "reader", "rustc", "linker", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--bwrap", type=Path, default=Path("/usr/bin/bwrap"))
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
