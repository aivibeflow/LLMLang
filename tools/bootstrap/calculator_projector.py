"""Project the authenticated Calculator closure with a dedicated authored compiler.

The bounded projector consumes the canonical closure-fields stream. A lexical
pass lowers the pinned entry's stdlib operations, resolves each SPG call to
an authenticated checked-I64 leaf, and preserves source control flow and literals.
The comparison uses the pinned native-seed receipt and all committed cases.
"""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import tempfile

from bootstrap import calculator_fields as calc, hello_world_fields as reader, seed_suite
from bootstrap.hello_world_projector import READ
from bootstrap.native_example_cases import observe_cases, read_cases
from bootstrap_conformance import BootstrapError, Run, digest, executable, require

PROFILE = "bootstrap_calculator_projector"
CLOSURE_SIZE = 5525
ENTRY_SIZE = 4157
CLOSURE_SHA = "171a3257a916c64ff03a5fdc282ebf74d960fc1a27fbd6f168c2b473c84871db"
DEPS = tuple(seed_suite.SNAPSHOTS[name] for name in seed_suite.DEPENDENCIES)
PROJECT = ("project-calculator-entry", calc.SNAPSHOT, calc.ENTRY_ID, reader.PLAIN, calc.ENTRY_SIGNATURE, *DEPS)
RUNTIME = Path(__file__).with_name("calculator_runtime.rs")

# Bridge canonical LLMLang spellings to Rust expressions and primitive effects.
# The closure carries the arithmetic bodies and the exact call targets.
TOKENS = {
    "stdlib :: io :: stdin": "calc_io::stdin",
    "stdlib :: io :: read": "calc_io::read",
    "stdlib :: io :: stdout": "calc_io::stdout",
    "stdlib :: io :: stderr": "calc_io::stderr",
    "stdlib :: io :: write_all": "calc_io::write_all",
    "Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47 :: ": "calc_io::ReadOutcome::",
    "Err (Constant_1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7 :: Interrupted)":
        "Err (cause) if cause.kind() == std::io::ErrorKind::Interrupted",
    'stdlib::to_vec (b"")': "Vec::new()",
    "stdlib::position(chunk, ": "chunk.iter().position(",
    "stdlib::extend_from_slice (record , ": "record.extend_from_slice(",
    "stdlib::filter (stdlib::split (record , ": "record.split(",
    ") , | token | ! stdlib :: is_empty (token))": ").filter(|token| !token.is_empty())",
    "stdlib::next (tokens)": "tokens.next()",
    "stdlib::zip (stdlib::iter_mut (operands) , ": "operands.iter_mut().zip(",
    "stdlib :: is_empty (digits)": "digits.is_empty()",
    "stdlib :: is_ascii_digit (byte)": "byte.is_ascii_digit()",
    "stdlib :: and_then (stdlib::checked_mul (operand , 10) , ": "operand.checked_mul(10).and_then(",
    "stdlib::checked_sub (prefix , ": "prefix.checked_sub(",
    "stdlib::checked_add (prefix , ": "prefix.checked_add(",
    "LlmlangError :: ": "ArithmeticError::",
    "stdlib :: ok (value)": "value.ok()",
    "stdlib::unsigned_abs(value)": "value.unsigned_abs()",
    "slice::len (decimal)": "decimal.len()",
    "Usize": "usize",
}

RESOLVE = r'''
    if used != @CLOSURE_SIZE@ { return 1; }
    let mut digest = [0_u8; 32];
    if !call("@SHA@", "@PLAIN@", &input[..used], &mut digest[..])
        || &digest[..] != @CLOSURE_DIGEST@ { return 1; }
    let mut starts = [0usize; 40];
    let mut ends = [0usize; 40];
    let mut offset: Usize = 0;
    let mut cell: Usize = 0;
    while cell < 40 {
        if offset + 4 > used { return 1; }
        let bytes = (input[offset] as Usize) | ((input[offset + 1] as Usize) << 8)
            | ((input[offset + 2] as Usize) << 16) | ((input[offset + 3] as Usize) << 24);
        offset += 4;
        if bytes > used - offset { return 1; }
        starts[cell] = offset;
        offset += bytes;
        ends[cell] = offset;
        cell += 1;
    }
    if offset != used || ends[7] != @ENTRY_SIZE@ || &input[starts[0]..ends[0]] != &args[2][..]
        || &input[starts[2]..ends[2]] != &args[3][..]
        || &input[starts[3]..ends[3]] != &args[4][..] { return 1; }
    let implementations = [@IMPLEMENTATIONS@];
    let contracts = [@CONTRACTS@];
    let mut row: Usize = 0;
    while row < 5 {
        let base = row * 8;
        let expected_signature = if row == 0 { &args[4][..] } else { &b"@BINARY_SIGNATURE@"[..] };
        let expected_type = if row == 0 { &b"() -> ExitStatus"[..] } else { &b"(left: I64, right: I64) -> I64"[..] };
        if &input[starts[base]..ends[base]] != implementations[row]
            || &input[starts[base + 2]..ends[base + 2]] != contracts[row]
            || &input[starts[base + 3]..ends[base + 3]] != expected_signature
            || starts[base + 4] != ends[base + 4] || starts[base + 5] != ends[base + 5]
            || &input[starts[base + 6]..ends[base + 6]] != expected_signature
            || &input[starts[base + 7]..ends[base + 7]] != expected_type { return 1; }
        row += 1;
    }
    let mut output = stdlib::to_vec(@RUNTIME@);
    stdlib::extend_from_slice(output, b"\n#[derive(Debug)]\n#[allow(dead_code)]\nenum ArithmeticError { Overflow, DivisionByZero, InvalidInput }\n");
    let mut operators: U8 = 0;
    let mut callee_ops = [0_u8; 5];
    row = 1;
    while row < 5 {
@LOWER_LEAVES@
        row += 1;
    }
    if operators != 15 { return 1; }
'''

TRANSLATE = r'''
    let source = &input[starts[1]..ends[1]];
    let prefixes = [@PREFIXES@];
    let lowered = [@LOWERED@];
    let mut matched = [0_u8; @RULES@];
    let mut call_mask: U8 = 0;
    stdlib::extend_from_slice(output, b"\nfn calculator_entry() -> i32 ");
    let mut cursor: Usize = 0;
    let length = slice::len(source);
    while cursor < length {
        let byte = source[cursor];
        let rest = &source[cursor..];
        if slice::len(rest) >= 7 && &rest[..7] == b"call (\"" {
            let id_start = cursor + 7;
            let contract_start = id_start + 69;
            let end = contract_start + 68;
            if end > length || &source[id_start + 64..contract_start] != b"\" , \""
                || &source[contract_start + 64..end] != b"\" , " { return 1; }
            let mut callee: Usize = 1;
            while callee < 5 {
                if &source[id_start..id_start + 64] == implementations[callee]
                    && &source[contract_start..contract_start + 64] == contracts[callee] { break; }
                callee += 1;
            }
            if callee == 5 { return 1; }
            let bit = 1u8 << (callee - 1);
            if (call_mask & bit) != 0 { return 1; }
            call_mask |= bit;
            let name = match callee_ops[callee] {
                b'+' => &b"calculator_add("[..], b'-' => &b"calculator_sub("[..],
                b'*' => &b"calculator_mul("[..], b'/' => &b"calculator_div("[..], _ => return 1,
            };
            stdlib::extend_from_slice(output, name);
            cursor = end;
            continue;
        }
        let mut rule: Usize = 0;
        while rule < slice::len(prefixes) {
            let width = slice::len(prefixes[rule]);
            if width <= slice::len(rest) && &rest[..width] == prefixes[rule] {
                stdlib::extend_from_slice(output, lowered[rule]);
                matched[rule] = 1;
                cursor += width;
                break;
            }
            rule += 1;
        }
        if rule != slice::len(prefixes) { continue; }
        if slice::len(rest) >= 2 && byte == b'b' && (rest[1] == 34 || rest[1] == 39) {
            let quote = rest[1];
            let start = cursor;
            cursor += 2;
            while cursor < length && source[cursor] != quote {
                if source[cursor] == 92 { cursor += 1; }
                cursor += 1;
            }
            if cursor >= length { return 1; }
            cursor += 1;
            stdlib::extend_from_slice(output, &source[start..cursor]);
            continue;
        }
        if byte == 34 { return 1; }
        stdlib::push_value(output, byte);
        cursor += 1;
    }
    let mut rule: Usize = 0;
    while rule < slice::len(matched) {
        if matched[rule] == 0 { return 1; }
        rule += 1;
    }
    if call_mask != 15 { return 1; }
    stdlib::push_value(output, 10u8);
    call("@WRITE@", "@PLAIN@", &output[..])
}
'''


def build_entry(rows, pins):
    # The source grammar for the arithmetic leaves is the one already tested
    # by the package-directory reader. Keep the operation-to-emitter mapping.
    leaves = calc.OPERATIONS.replace("&exported[72..next]", "&input[starts[row * 8 + 1]..ends[row * 8 + 1]]")
    leaves = leaves.replace("operators |= bit;", "operators |= bit;\n                            callee_ops[row] = operator;")
    values = {
        "CLOSURE_SIZE": CLOSURE_SIZE, "ENTRY_SIZE": ENTRY_SIZE, "BINARY_SIGNATURE": calc.BINARY_SIGNATURE,
        "CLOSURE_DIGEST": reader.literal(bytes.fromhex(CLOSURE_SHA)), "PLAIN": reader.PLAIN,
        "IMPLEMENTATIONS": ", ".join(f'&b"{row[0]}"[..]' for row in pins),
        "CONTRACTS": ", ".join(f'&b"{row[1]}"[..]' for row in pins),
        "RUNTIME": f"&b{json.dumps(RUNTIME.read_text())}[..]", "LOWER_LEAVES": leaves,
        "PREFIXES": ", ".join(f"&b{json.dumps(token)}[..]" for token in TOKENS),
        "LOWERED": ", ".join(f"&b{json.dumps(token)}[..]" for token in TOKENS.values()),
        "RULES": len(TOKENS),
    }
    for name in ("SHA", "WRITE"):
        values[name], = (key for key, (sig, _) in rows.items() if sig == reader.HELPERS[name])
    checks = f"    if slice::len(args) != {len(PROJECT)} {{ return 1; }}\n" + "".join(
        f'    if &args[{i}][..] != b"{pin}" {{ return 1; }}\n' for i, pin in enumerate(PROJECT))
    body = "{\n" + checks + READ.replace("540", str(CLOSURE_SIZE + 1)) + RESOLVE + TRANSLATE
    for tag, value in values.items():
        body = body.replace(f"@{tag}@", str(value))
    return body


def pinned_native(args, cases, run):
    pin = args.native_receipt.resolve(strict=True)
    require(digest(pin) == args.native_receipt_sha256, "native receipt differs from pin")
    baseline = json.loads(pin.read_bytes())
    require(baseline["source_revision"] == reader.SOURCE and baseline["source_tree"] == reader.TREE
            and baseline["scope"] == "native-seed-runtime-baseline", "native baseline uses different sources")
    record = baseline["programs"][calc.NAME]
    require(record["build_request"] == {"optimize": False, "snapshot_id": calc.SNAPSHOT, "target": "linux-x86_64"},
            "native build selection differs")
    measured = record["cases"]
    require(len(measured) == len(cases) and all(case["matched"] for case in measured)
            and {"T-0003-05", "T-0003-06", "T-0003-08"} <= {case["case"] for case in measured},
            "native receipt is missing a required Calculator observation")
    if args.native_elf:
        artifact = executable(args.native_elf)
        require(digest(artifact) == record["artifact"]["sha256"], "native seed ELF differs from receipt")
        require(observe_cases(artifact, cases, run.root) == measured, "native replay differs from receipt")
    return {"receipt_sha256": args.native_receipt_sha256, "artifact_sha256": record["artifact"]["sha256"],
            "replayed": bool(args.native_elf), "cases": measured}


def project_live(run, argv, projector, label):
    with tempfile.TemporaryFile() as log:
        export = subprocess.Popen(argv, cwd=run.root, env=run.environment, stdout=subprocess.PIPE, stderr=log)
        try:
            with export.stdout:
                projected = subprocess.run([projector, *PROJECT], cwd=run.root, env=run.environment,
                                           stdin=export.stdout, capture_output=True, timeout=20)
            require(export.wait(timeout=20) == 0 and log.tell() == 0, "authored exporter refused Calculator package")
            require(projected.returncode == 0 and projected.stdout and not projected.stderr,
                    "authored projector refused the authenticated closure")
        finally:
            if export.poll() is None:
                export.kill()
                export.wait()
    run.commands.append({"name": f"live-projection-{label}", "reader": list(map(str, argv)),
                         "projector": [str(projector), *PROJECT], "pipeline_status": [0, 0],
                         "stdout_sha256": sha256(projected.stdout).hexdigest()})
    return projected.stdout


def refusal_controls(run, label, projector, frame, closure):
    controls = {
        "entry-only": (PROJECT, frame[:ENTRY_SIZE]),
        "short-closure": (PROJECT, frame[:-1]),
        "oversized-closure": (PROJECT, frame + b"\0"),
        "malformed-prefix": (PROJECT, b"\xff" * 4 + frame[4:]),
        "altered-entry": (PROJECT, frame[:230] + bytes([frame[230] ^ 1]) + frame[231:]),
        "altered-callee": (PROJECT, frame[:-1] + bytes([frame[-1] ^ 1])),
        "reordered-pairs": (PROJECT, frame[ENTRY_SIZE:] + frame[:ENTRY_SIZE]),
    }
    for name, position, value in (
        ("unknown-mode", 0, "project-launcher-projector"), ("wrong-snapshot", 1, "0" * 64),
        ("wrong-implementation", 2, "0" * 64), ("wrong-contract", 3, "0" * 64),
        ("wrong-signature", 4, "0" * 64), ("wrong-syscalls-snapshot", 6, "0" * 64),
    ):
        controls[name] = ((*PROJECT[:position], value, *PROJECT[position + 1:]), frame)
    controls["missing-dependency"] = (PROJECT[:-1], frame)
    controls["reordered-dependencies"] = ((*PROJECT[:-3], *reversed(DEPS)), frame)
    for name, (argv, payload) in controls.items():
        fixture = closure
        if payload != frame:
            fixture = run.root / f"{name}.frame"
            fixture.write_bytes(payload)
        result = run.command(f"{name}-{label}", projector, *argv, stdin_path=fixture, exit_status=1)
        require(not (result.stdout or result.stderr), f"{name}: rejected input emitted bytes")
    return list(controls)


def verify(args):
    args.checkout = args.checkout.resolve(strict=True)
    output = args.output.resolve()
    require(not output.is_relative_to(args.checkout), "proof output must be outside the checkout")
    run = Run(output, output)
    tools = ("stage0", "server", "rustc", "linker", "z3")
    for name in tools:
        tool = executable(getattr(args, name))
        require(digest(tool) == getattr(args, f"{name}_sha256"), f"{name} differs from pin")
        setattr(args, name, tool)
    run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    upstream = args.reader_receipt.resolve(strict=True)
    require(digest(upstream) == args.reader_receipt_sha256, "reader receipt differs from pin")
    receipt = json.loads(upstream.read_bytes())
    require(receipt["scope"] == "stage0-produced-calculator-admission-and-arithmetic-leaves"
            and (receipt["source"], receipt["source_tree"], receipt["package_snapshot"])
            == (reader.SOURCE, reader.TREE, calc.SNAPSHOT)
            and tuple(receipt["ordered_dependency_snapshots"]) == DEPS, "reader receipt uses different source inputs")
    git = executable(Path("/usr/bin/git"))
    tree = run.command("source-tree", git, "-C", args.checkout, "rev-parse", f"{reader.SOURCE}^{{tree}}")
    require(tree.stdout.strip().decode() == reader.TREE, "unexpected source tree")
    source = output / "source"
    source.mkdir()
    reader.archive(args.checkout, reader.SOURCE, [calc.EXAMPLE,
        *(seed_suite.PACKAGES / name for name in seed_suite.DEPENDENCIES)], source)
    reader.archive(args.checkout, reader.READER, [seed_suite.PACKAGES / "bootstrap_spg_framing"], source)
    package = source / calc.EXAMPLE
    pins = calc.package_rows(package)
    require(tuple(tuple(record["pins"]) for record in receipt["native_observer_rows"]) == tuple(pins),
            "reader receipt uses different entry or callee pins")
    helpers = reader.reader_rows(source)
    body = build_entry(helpers, pins)
    packages, snapshot = reader.publish(run, args.checkout, args.server, source, body, helpers, profile=PROFILE)
    bundle = output / "projector-bundle"
    seed_suite.write_bundle(bundle, packages, PROFILE, seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {PROFILE: snapshot})
    rust = output / "authored-calculator-projector.rs"
    run.emit("emit-calculator-projector", args.stage0, bundle, rust)

    cases = read_cases(package)
    native = pinned_native(args, cases, run)
    outputs, common = {}, None
    for level in (0, 3):
        label = f"O{level}"
        binary = executable(upstream.with_name(f"calculator-reader-{label}"))
        require(receipt["levels"][label]["closure_sha256"] == CLOSURE_SHA and
                digest(binary) == receipt["levels"][label]["reader_elf_sha256"], "wrong authored reader artifact")
        argv = (binary, "closure-fields", package, f"{calc.NAME}.main", calc.SNAPSHOT, *pins[0],
                source / seed_suite.PACKAGES)
        projector = output / f"calculator-projector-{label}"
        calc.link(run, args, rust, projector, level)
        emitted = project_live(run, argv, projector, label)
        if common is None:
            common = emitted
        require(emitted == common, "O0/O3 Calculator Rust differs")
        product = output / f"calculator-{label}.rs"
        product.write_bytes(emitted)
        program = product.with_suffix("")
        calc.link(run, args, product, program, level)
        observed = observe_cases(program, cases, output)
        require(observed == native["cases"], f"{label}: Calculator streams/status differ from pinned native seed")
        reference = run.command(f"closure-control-{label}", *argv)
        require(not reference.stderr and len(reference.stdout) == CLOSURE_SIZE
                and sha256(reference.stdout).hexdigest() == CLOSURE_SHA, "reader closure differs")
        refusals = refusal_controls(run, label, projector, reference.stdout, output / f"closure-control-{label}.stdout")
        outputs[label] = {"projected_rust_sha256": digest(product), "projector_elf_sha256": digest(projector),
                          "program_elf_sha256": digest(program), "cases": observed, "refusals": refusals}
    report = output / "calculator-projector.json"
    report.write_text(json.dumps({"scope": "stage0-produced-authored-calculator-entry-projector",
                                  "reader_receipt_sha256": args.reader_receipt_sha256, "package_snapshot": calc.SNAPSHOT,
                                  "source": reader.SOURCE, "ordered_dependency_snapshots": DEPS,
                                  "closure_bytes": CLOSURE_SIZE, "closure_sha256": CLOSURE_SHA,
                                  "entry_bytes": ENTRY_SIZE, "entry_sha256": calc.ENTRY_FIELDS,
                                  "projector_snapshot": snapshot, "authored_rust_sha256": digest(rust),
                                  "host_stream_runtime_sha256": digest(RUNTIME), "native": native, "levels": outputs,
                                  "tools": {name: digest(getattr(args, name)) for name in tools},
                                  "commands": run.commands}, indent=2) + "\n")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("checkout", "output"):
        parser.add_argument(f"--{arg}", type=Path, required=True)
    for arg in ("reader-receipt", "native-receipt", "stage0", "server", "rustc", "linker", "z3"):
        parser.add_argument(f"--{arg}", type=Path, required=True)
        parser.add_argument(f"--{arg}-sha256", required=True)
    parser.add_argument("--native-elf", type=Path)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        raise SystemExit(str(error)) from error
