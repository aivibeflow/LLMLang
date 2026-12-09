"""Lower the authenticated bound v24 full-lowerer row to its native Rust span."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import subprocess
import sys
from unittest.mock import patch

import v24_full_lowerer_admission as admission


PROFILE = "v24_full_lowerer_rewrite"
SOURCE_RUST_SHA256 = "c17c045497153c94a63bd86e3123687d35a43034f676a11b161b80303058cb93"
NATIVE_SPAN_SHA256 = "77c5ad8e6a9ba3578f177a597dd587baa2f14f8376cbfb38de00fe046245176a"
NATIVE_NEXT = "8b99b6dbe6fb0ccaaf7d5271ec30c056cb8a42b4eb4ac134fec212b1266a94e4"
NATIVE_ENTRY = "d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb"
STD_VEC = "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832"
STD_EXTEND = "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1"
ARGS = ("lower-v24-full-lowerer", *admission.ADMIT[1:])

# The authenticated body has no unquoted calls except to_vec, extend_from_slice
# and slice::len. Calls take either one slice operand or a mutable local and a
# slice operand. The ordinary grammar uses ASCII words, byte literals,
# delimiters and the fixed operator set. Quoted literal bytes are preserved.
LOWER = r'''
    let mut starts = [0 as Usize; 8];
    let mut ends = [0 as Usize; 8];
    let mut field: Usize = 0;
    let mut at: Usize = 0;
    while field < 8 {
        if used - at < 4 { return 1; }
        let size = (input[at] as Usize) + 256 * (input[at + 1] as Usize)
                   + 65536 * (input[at + 2] as Usize) + 16777216 * (input[at + 3] as Usize);
        at += 4;
        if size > used - at { return 1; }
        starts[field] = at;
        at += size;
        ends[field] = at;
        field += 1;
    }
    if at != used || &input[starts[0]..ends[0]] != &args[3][..]
        || &input[starts[2]..ends[2]] != &args[4][..]
        || &input[starts[3]..ends[3]] != &args[5][..]
        || starts[4] != ends[4] || starts[5] != ends[5]
        || &input[starts[6]..ends[6]] != &args[5][..]
        || &input[starts[7]..ends[7]] != b@SIGNATURE@ {
        return 1;
    }
    let source = &input[starts[1]..ends[1]];
    let length = slice::len(source);
    let mut output = stdlib::to_vec(b"fn llmlang_source_");
    stdlib::extend_from_slice(output, &input[starts[0]..ends[0]]);
    stdlib::extend_from_slice(output, b" (input : & [u8] , source_signature : & [u8] , implementation : & [u8] , signature : & [u8] , links : & [u8] , full : bool) -> Vec < u8 > ");
    let mut stack = [0_u8; 64];
    let mut depth: Usize = 0;
    let mut cursor: Usize = 0;
    let mut space = false;
    let mut call_depth: Usize = 0;
    let mut root = false;
    let calls = [&b"stdlib::to_vec("[..], &b"stdlib::extend_from_slice("[..], &b"slice::len("[..]];
    let targets = [&b"llmlang_source_@VEC@ (& ("[..], &b"llmlang_source_@EXTEND@ (& mut (output) , & ("[..],
                   &b"< [_] > :: len (& ("[..]];
    while cursor < length {
        let byte = source[cursor];
        if byte == 32 || byte == 9 || byte == 10 || byte == 13 { cursor += 1; continue; }
        if root && depth == 0 { return 1; }
        if !root && byte != b'{' { return 1; }
        root = true;
        let mut which: Usize = 0;
        while which < 3 {
            let prefix = calls[which];
            let width = slice::len(prefix);
            if width <= length - cursor && &source[cursor..cursor + width] == prefix { break; }
            which += 1;
        }
        if which < 3 {
            if call_depth != 0 || depth == 64 { return 1; }
            if space { stdlib::extend_from_slice(output, b" "); }
            stdlib::extend_from_slice(output, targets[which]);
            cursor += slice::len(calls[which]);
            if which == 1 {
                if length - cursor < 7 || &source[cursor..cursor + 7] != b"output," { return 1; }
                cursor += 7;
            }
            stack[depth] = b')';
            depth += 1;
            call_depth = depth;
            space = false;
            continue;
        }
        let start = cursor;
        cursor += 1;
        let quote = if byte == b'b' && cursor < length && (source[cursor] == 34 || source[cursor] == 39) {
            let marker = source[cursor];
            cursor += 1;
            marker
        } else { 0_u8 };
        if quote != 0 {
            while cursor < length && source[cursor] != quote {
                if source[cursor] == b'\\' {
                    cursor += 1;
                    if cursor == length { return 1; }
                }
                cursor += 1;
            }
            if cursor == length { return 1; }
            cursor += 1;
        } else if (byte >= b'a' && byte <= b'z') || (byte >= b'A' && byte <= b'Z')
               || (byte >= b'0' && byte <= b'9') || byte == b'_' {
            while cursor < length {
                let next = source[cursor];
                if !((next >= b'a' && next <= b'z') || (next >= b'A' && next <= b'Z')
                    || (next >= b'0' && next <= b'9') || next == b'_') { break; }
                cursor += 1;
            }
        } else if cursor < length && ((byte == b'.' && source[cursor] == b'.')
              || (byte == b'&' && source[cursor] == b'&') || (byte == b'|' && source[cursor] == b'|')
              || ((byte == b'=' || byte == b'!' || byte == b'<' || byte == b'>' || byte == b'+')
                  && source[cursor] == b'=') || (byte == b'=' && source[cursor] == b'>')) {
            cursor += 1;
        } else if byte != b'{' && byte != b'}' && byte != b'(' && byte != b')'
                 && byte != b'[' && byte != b']' && byte != b',' && byte != b';'
                 && byte != b':' && byte != b'=' && byte != b'!' && byte != b'&'
                 && byte != b'+' && byte != b'-' && byte != b'<' && byte != b'>' {
            return 1;
        }
        if quote == 0 && cursor == start + 1 {
            if byte == b')' || byte == b']' || byte == b'}' {
                if depth == 0 || stack[depth - 1] != byte { return 1; }
                if depth == call_depth {
                    if !space { return 1; }
                    stdlib::extend_from_slice(output, b") [..])");
                    call_depth = 0;
                    depth -= 1;
                    continue;
                }
                depth -= 1;
            } else if byte == b'(' || byte == b'[' || byte == b'{' {
                if depth == 64 { return 1; }
                stack[depth] = if byte == b'(' { b')' } else if byte == b'[' { b']' } else { b'}' };
                depth += 1;
            }
            if space && byte != b')' && byte != b']' { stdlib::extend_from_slice(output, b" "); }
            space = byte != b'(' && byte != b'[';
        } else {
            if space { stdlib::extend_from_slice(output, b" "); }
            space = true;
        }
        stdlib::extend_from_slice(output, &source[start..cursor]);
    }
    if !root || depth != 0 || call_depth != 0 { return 1; }
    stdlib::extend_from_slice(output, b" ");
'''


def authored_body(template, profile):
    with patch.object(template, "PROFILE", profile):
        base = template.entry_body(ARGS)
    marker = "    let mut stdout ="
    if base.count(marker) != 1 or base.count("write_all(&mut stdout, &input[..used])") != 1:
        raise ValueError("authored admission template changed")
    code = LOWER.replace("@SIGNATURE@", json.dumps(admission.SIGNATURE_TEXT))
    code = code.replace("@VEC@", STD_VEC).replace("@EXTEND@", STD_EXTEND)
    return base.replace(marker, code + marker).replace("write_all(&mut stdout, &input[..used])",
                                                        "write_all(&mut stdout, &output[..])")


def prove(args):
    support, checkout, output = (path.resolve() for path in (args.support_checkout, args.checkout, args.output))
    git = Path("/usr/bin/git")
    if subprocess.check_output([git, "-C", support, "rev-parse", "HEAD"], text=True).strip() != admission.SUPPORT:
        raise ValueError("wrong admission support revision")
    if subprocess.check_output([git, "-C", support, "status", "--porcelain"]):
        raise ValueError("modified admission support checkout")
    sys.path.insert(0, str(support / "tools"))
    from bootstrap import seed_suite
    from bootstrap import stage0_v22_authored_input as template
    from bootstrap.stage0_recursive_entry_gate import stage0_target
    from bootstrap.stage0_v14_artifacts import REVISIONS, SNAPSHOTS, elf_receipt
    from bootstrap.stage0_v14_launcher import pinned_file, receipt, save_receipt
    from bootstrap.stage0_v17_launcher import link
    from bootstrap.stage0_v21_portable_observer import ObserverProfile
    from bootstrap.stage0_v22_runtime_handoff import pipe_projection, source_bundle
    from bootstrap_conformance import Run, digest, executable, require

    require(not output.is_relative_to(checkout) and not output.is_relative_to(support),
            "output must be outside both checkouts")
    tools_path = args.tool_receipt.resolve(strict=True)
    tools = receipt(tools_path, args.tool_receipt_sha256, "adr016-v17-public-source-command-handoff")
    for name in ("seed", "reader"):
        require(tools["revisions"][name]["revision"] == REVISIONS[name], f"wrong {name} revision")
    seed = pinned_file(tools_path.with_name("llmlang-stage0"), tools["stage0"]["sha256"])
    reader = pinned_file(tools_path.with_name("reader"), tools["reader"]["sha256"])
    server, rustc, linker, z3 = map(executable, (args.server, args.rustc, args.linker, args.z3))
    pinned_file(server, args.server_sha256)
    for item in (rustc, linker, z3):
        pinned_file(item, tools["tools"]["sha256"][str(item)])
    run = Run(output, output)
    run.environment.update(RUSTC=str(rustc), Z3=str(z3))
    bundle = source_bundle(run, checkout, git, "bound-v24", admission.SOURCE, admission.TREE, admission.SNAPSHOT)
    manifest = json.loads((bundle / "stage0-bundle.json").read_bytes())
    require(manifest["dependencies"] == [{"path": k, "snapshot_id": v} for k, v in admission.DEPENDENCIES.items()],
            "wrong bound v24 bundle order")
    stdlib = bundle / "stdlib"
    interfaces = {row["interfaceHash"]: row["name"]
                  for row in json.loads((stdlib / "interfaces.json").read_bytes())}
    symbols = {"stdlib.to_vec": STD_VEC, "stdlib.extend_from_slice": STD_EXTEND}
    bound = [(interfaces[row["interfaceHash"]], row["implHash"], row["arch"], row["os"])
             for row in json.loads((stdlib / "bindings.json").read_bytes())
             if interfaces[row["interfaceHash"]] in symbols]
    require(sorted(bound) == sorted((name, impl, "", "") for name, impl in symbols.items()),
            "wrong portable stdlib bindings for v24 lowering")
    canonical = admission.source_frame(bundle, require)
    export = (reader, admission.EXPORT[0], bundle, *admission.EXPORT[1:])

    # Native Rust is an independent oracle only; no emitted oracle bytes are
    # linked into the LLMLang gate or used to generate its body.
    oracle, _ = stage0_target(run, seed, bundle, "frozen-native", NATIVE_ENTRY)
    require(digest(oracle) == SOURCE_RUST_SHA256, "wrong frozen native translation")
    complete = oracle.read_bytes()
    start = complete.index(f"fn llmlang_source_{admission.IMPLEMENTATION} (".encode())
    stop = complete.index(f"fn llmlang_source_{NATIVE_NEXT} (".encode(), start)
    expected = complete[start:stop]
    require(sha256(expected).hexdigest() == NATIVE_SPAN_SHA256, "wrong native lowerer span")
    (output / "native-lowerer.rs").write_bytes(expected)
    source = output / "source" / seed_suite.PACKAGES
    source.mkdir(parents=True)
    for name in admission.DEPENDENCIES:
        shutil.copytree(bundle / name, source / name)
    profile = ObserverProfile(admission.SOURCE, admission.TREE, admission.SNAPSHOT, admission.IMPLEMENTATION,
                              admission.ROW_SHA256, admission.ROW_BYTES)
    body = authored_body(template, profile)
    (output / "authored-body.txt").write_text(body, encoding="utf-8")
    with patch.object(template, "PACKAGE", PROFILE):
        snapshot, material, entry = template.publish(run, support, server, body, template.hash_body(run, checkout))
    authored = output / "authored-bundle"
    seed_suite.write_bundle(authored, material, PROFILE, seed_suite.HOSTED, snapshots=SNAPSHOTS | {PROFILE: snapshot})
    emitted = output / "authored-lowerer.rs"
    run.emit("emit-authored-lowerer", seed, authored, emitted)
    # This fixture flips the meaning of the guard condition. It is never
    # accepted by the frozen gate or presented as an original SPG row.
    body_start = 8 + len(admission.IMPLEMENTATION)
    body_stop = body_start + admission.BODY_BYTES
    original_body = canonical[body_start:body_stop]
    old = b"\n    let legacy_guard = !full && is_guard;\n"
    new = b"\n    let legacy_guard = full && is_guard;\n"
    require(original_body.count(old) == 1, "unexpected mutation seam")
    changed_body = original_body.replace(old, new)
    mutant = (canonical[:body_start - 4] + len(changed_body).to_bytes(4, "little")
              + changed_body + canonical[body_stop:])
    old_rust = b"let legacy_guard = ! full && is_guard ;"
    require(expected.count(old_rust) == 1, "unexpected native mutation seam")
    expected_mutation = expected.replace(old_rust, b"let legacy_guard = full && is_guard ;")
    mutation = Run(output / "mutation-control", output)
    mutation.environment.update(RUSTC=str(rustc), Z3=str(z3))
    shutil.copytree(output / "source", mutation.root / "source")
    mutation_profile = ObserverProfile(admission.SOURCE, admission.TREE, admission.SNAPSHOT,
                                       admission.IMPLEMENTATION, sha256(mutant).hexdigest(), len(mutant))
    with patch.object(template, "PACKAGE", PROFILE + "_fixture"):
        mutation_snapshot, mutation_material, _ = template.publish(
            mutation, support, server, authored_body(template, mutation_profile), template.hash_body(mutation, checkout),
        )
    mutation_bundle = mutation.root / "fixture-bundle"
    seed_suite.write_bundle(mutation_bundle, mutation_material, PROFILE + "_fixture", seed_suite.HOSTED,
                            snapshots=SNAPSHOTS | {PROFILE + "_fixture": mutation_snapshot})
    mutation_rust = mutation.root / "authored-mutation.rs"
    mutation.emit("emit-test-fixture", seed, mutation_bundle, mutation_rust)
    mutant_path = output / "mutation.frame"
    mutant_path.write_bytes(mutant)
    fixtures = {"truncated": canonical[:-1], "overflow": canonical + b"\0",
                "malformed": b"\xff" * 4 + canonical[4:], "mutation": mutant}
    for name, payload in fixtures.items():
        (output / f"{name}.frame").write_bytes(payload)
    frame = output / "canonical.frame"
    frame.write_bytes(canonical)
    levels = {}
    for level in (0, 3):
        label = f"O{level}"
        binary = link(run, rustc, linker, emitted, f"authored-rewrite-{label}", level)
        command = (binary, *ARGS)
        lowered = pipe_projection(run, f"direct-{label}", (export, command), ((0, 0),))
        (output / f"lowered-{label}.rs").write_bytes(lowered)
        require(lowered == expected, f"{label}: authored Rust differs from the exact native span")
        flags = {
            "wrong-signature": (*ARGS[:5], "0" * 64, *ARGS[6:]),
            "wrong-snapshot": (ARGS[0], template.PROFILE.snapshot, *ARGS[2:]),
            "reordered-dependencies": (*ARGS[:-3], *reversed(ARGS[-3:])),
        }
        for name, argv in flags.items():
            wrong = run.command(f"{name}-{label}", binary, *argv, stdin_path=frame, exit_status=1)
            require(not (wrong.stdout or wrong.stderr), f"{label}: wrong selectors emitted bytes")
        for name in fixtures:
            wrong = run.command(f"{name}-{label}", *command, stdin_path=output / f"{name}.frame", exit_status=1)
            require(not (wrong.stdout or wrong.stderr), f"{label}: bad frame emitted bytes")
        mutant_binary = link(mutation, rustc, linker, mutation_rust, f"rewrite-fixture-{label}", level)
        changed = mutation.command(f"semantic-mutation-{label}", mutant_binary, *ARGS, stdin_path=mutant_path)
        require(not changed.stderr and changed.stdout == expected_mutation and changed.stdout != lowered,
                f"{label}: authored lowering missed the valid source mutation")
        levels[label] = {"artifact": elf_receipt(run, Path("/usr/bin/readelf"), label, binary),
                         "rust_sha256": sha256(lowered).hexdigest(), "refusals": [*flags, *fixtures],
                         "fixture_rust_sha256": sha256(changed.stdout).hexdigest()}
    return save_receipt(run, "v24-full-lowerer-rewrite.json", {
        "scope": "adr016-v24-bound-full-lowerer-authored-rewrite", "source": admission.SOURCE,
        "implementation": admission.IMPLEMENTATION, "signature": admission.SIGNATURE,
        "frame_sha256": admission.ROW_SHA256, "frame_bytes": admission.ROW_BYTES,
        "native_translation_sha256": SOURCE_RUST_SHA256, "native_span_sha256": NATIVE_SPAN_SHA256,
        "bundle_snapshot": admission.SNAPSHOT, "authored_snapshot": snapshot, "authored_entry": entry,
        "authored_body_sha256": sha256(body.encode()).hexdigest(), "authored_rust_sha256": digest(emitted),
        "support": admission.SUPPORT, "tool_receipt_sha256": args.tool_receipt_sha256,
        "stdlib_bindings": symbols, "reader_sha256": digest(reader), "stage0_sha256": digest(seed),
        "sha256_source": {"revision": REVISIONS["reader"], "implementation": template.SHA_IMPL},
        "server_sha256": args.server_sha256, "levels": levels,
        "mutation_control": {"origin": "test-only-repinned-frame", "frame_sha256": digest(mutant_path),
                             "snapshot": mutation_snapshot, "commands": mutation.commands},
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "support-checkout", "output", "tool-receipt", "server", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("tool-receipt", "server"):
        parser.add_argument(f"--{name}-sha256", required=True)
    print(prove(parser.parse_args()))


if __name__ == "__main__":
    main()
