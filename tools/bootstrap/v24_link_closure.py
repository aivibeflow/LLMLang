"""Regenerate the 27 historically measured definitions in the actual bound v24 package."""

import argparse
import json
from pathlib import Path
import re
import subprocess
import sys

from bootstrap import v24_entry_rewrite as entry, v24_own_package as prior
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, native_artifact, require


BASE_RECEIPT = "e7124cfa15fd528741c8e33ebceefc78837acb4f9f54869c6cc2d407781a557d"
LITERALS = rb"""//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|'(?:\\(?:x[0-9A-Fa-f]{2}|.)|[^'\\\n])'"""
BLOCK_TOKENS = re.compile(LITERALS + rb"|[{}]", re.S)
CALL = rb'(?<!\w)call\s*\(\s*"([0-9a-f]{64})"\s*,\s*"([0-9a-f]{64})"\s*,\s*'
SOURCE_TOKENS = re.compile(CALL + rb"|" + LITERALS, re.S)


def block_span(source, declaration):
    tokens = re.compile(LITERALS + rb"|(?P<declaration>" + declaration.removeprefix(b"(?m)") + rb")", re.S | re.M)
    matches = [token for token in tokens.finditer(source) if token["declaration"] is not None]
    require(len(matches) == 1, "expected exactly one definition for " + declaration.decode())
    start = matches[0].start()
    brace = source.index(b"{", matches[0].end())
    depth = 0
    for token in BLOCK_TOKENS.finditer(source, brace):
        depth += (token[0] == b"{") - (token[0] == b"}")
        if not depth:
            return start, brace, token.end()
    raise BootstrapError("unterminated definition for " + declaration.decode())


def named_span(source, symbol):
    return block_span(source, rb"(?<!\w)(?:pub )?fn " + symbol.encode() + rb" *\(")


def exact_bytes(source, span):
    return source[span[0]:span[2]]


def replace_once(text, old, new):
    require(text.count(old) == 1, "unexpected authenticated scanner shape")
    return text.replace(old, new, 1)


def scanner_text(base, source, rows, inventory):
    clauses, wrappers, operands = [], [], {}
    for impl, row in rows.items():
        symbol = "llmlang_source_" + impl
        start, brace, _ = named_span(source, symbol)
        header = source[start:brace].decode("ascii")
        if "LlmlangError" in header:
            require(row["role"] in ("capacity", "offset"), "unexpected fallible ABI")
            # Their exact bodies return i32. Offset bounds its input to 0..255
            # before arithmetic, so both functions return success for every i32.
            header += "{ Ok((|| -> i32 "
            wrappers.append(row["selector"])
        clauses.append(f'links == b{json.dumps(row["selector"])} {{\n'
                       f'        &b{json.dumps(header)}[..]\n    }} else if ')
        for token in SOURCE_TOKENS.finditer(row["body"].read_bytes()):
            if token[1] is None:
                continue
            callee, contract = token[1].decode(), token[2].decode()
            require(inventory[callee]["providedContractHash"] == contract, "authenticated call contract mismatch")
            operands[token[0].decode()] = "llmlang_source_" + callee + "("
    operands.update({
        "stdlib :: extend_from_slice (": "projector_append(&mut ",
        "I64": "i64",
        "U64": "u64",
        "slice::len(tokens)": "tokens.len()",
    })
    base = replace_once(base, "    let header = if links == ",
                        "    let header = if " + "".join(clauses) + "links == ")
    for table, values in (("operands", operands), ("lowered", operands.values())):
        marker = f"    let {table} = [\n"
        base = replace_once(base, marker, marker + "".join(f"        &b{json.dumps(v)}[..],\n" for v in values))
    require(len(wrappers) == 2, "expected the two fallible Rust ABI headers")
    condition = " || ".join("links == b" + json.dumps(key) for key in wrappers)
    return replace_once(base, "    output\n}", f'    if {condition} {{\n'
                        '        stdlib::extend_from_slice(output, b")()) }");\n    }\n    output\n}')


def selected_rows(run, reader, bundle, previous, functions, signatures):
    rows = {}
    for impl, history in previous["historical_coverage"].items():
        if history["match"] != "exact_frame_and_identity":
            require(impl == prior.FULL_LOWERER, f"unexpected unmatched definition {impl}")
            continue
        expected = entry.fields(functions, signatures, impl)
        pins = tuple(expected[index].decode() for index in (0, 2, 3))
        output = run.command(f"select-{impl[:8]}", reader, "bundle-fields", bundle, prior.SNAPSHOT, prior.PACKAGE, *pins)
        require(not output.stderr and prior.split_fields(output.stdout) == expected
                and entry.checksum(output.stdout) == previous["all_v24_rows"][impl]["frame_sha256"],
                f"{impl}: current authenticated fields differ")
        body = run.root / f"{impl[:8]}.body"
        body.write_bytes(expected[1])
        rows[impl] = {"pins": pins, "frame_sha256": entry.checksum(output.stdout), "frame_bytes": len(output.stdout),
                      "role": history["role"], "selector": impl + " " + expected[-1].decode(), "body": body}
    require(len(rows) == 27, "expected all 27 matched rows")
    impl = next(iter(rows))
    invalid = run.command("bad-selected-signature", reader, "bundle-fields", bundle, prior.SNAPSHOT,
                          prior.PACKAGE, *rows[impl]["pins"][:2], "0" * 64, exit_status=1)
    require(not (invalid.stdout or invalid.stderr), "invalid source pin emitted selected fields")
    return rows


def assemble(original, generated):
    spans = [(named_span(original, "llmlang_source_" + impl), code) for impl, code in generated.items()]
    # The full checker still calls the short historical name. Give it the
    # current authenticated definition too, without retaining a second body.
    field_symbol = "llmlang_source_" + entry.FIELD_END
    require(entry.FIELD_END in generated, "missing regenerated field scanner")
    field_alias = f"use self::{field_symbol} as field_end;".encode()
    spans.append((block_span(original, rb"(?m)^fn field_end\("), field_alias))
    for (start, _, end), code in sorted(spans, reverse=True):
        original = original[:start] + b"\n" + code + b"\n" + original[end:]
    return original


def run_omissions(run, args, source, archive, opt, rows):
    omissions = {"llmlang_source_" + impl: "E0425" for impl in rows}
    omissions.update({"llmlang_main": "E0425", "regenerated_v24": "E0433",
                      "llmlang_source_" + prior.FULL_CHECKER: "E0425",
                      "llmlang_source_" + prior.LEGACY_LOWERER: "E0425"})
    result = {}
    scratch = run.root / "omitted.rs"
    for index, (symbol, diagnostic) in enumerate(omissions.items()):
        span = (block_span(source, rb"(?m)^mod regenerated_v24") if symbol == "regenerated_v24"
                else named_span(source, symbol))
        scratch.write_bytes(source[:span[0]] + source[span[2]:])
        output = run.root / f"omission-O{opt}-{index:02}.rmeta"
        got = run.command(f"omit-O{opt}-{index:02}", args.rustc, "--edition=2021", "--target", TARGET,
                          "-C", f"opt-level={opt}", "-C", "overflow-checks=yes", "--emit=metadata",
                          "--error-format=short", "--extern", f"llmlang_native={archive}",
                          scratch, "-o", output, exit_status=1)
        require(not output.exists() and any(
                    diagnostic.encode() in line and symbol.encode() in line for line in got.stderr.splitlines()
                ), f"{symbol}: omission did not fail for the expected symbol")
        result[symbol] = diagnostic
    scratch.unlink()
    return result


def existing_fixtures(previous_root, receipt):
    commands = {item["name"]: item for item in receipt["commands"]}
    result = {}
    for name, row in receipt["outcomes"].items():
        # Names in the sorted receipt differ from their original execution order.
        matching = [
            item for item in commands.values()
            if re.fullmatch(r"case-\d{2}-seed-O0", item["name"])
            and item["argv"][1:] == row["argv_tail"] and item["stdin"]["sha256"] == row["stdin_sha256"]
        ]
        require(len(matching) == 1, f"{name}: ambiguous prior fixture")
        path = previous_root / Path(matching[0]["stdin"]["path"]).name
        require(digest(path) == row["stdin_sha256"], f"{name}: prior fixture changed")
        result[name] = (path, row["exit"], tuple(row["argv_tail"]), row["stdout_sha256"])
    require(len(result) == 27, "unexpected prior fixture count")
    return result


def verify(args):
    run = Run(args.output.resolve(), args.output.resolve())
    for name in ("reader", "rustc", "linker"):
        binary = executable(getattr(args, name))
        require(digest(binary) == prior.PINS[name], f"{name}: wrong pinned executable")
        setattr(args, name, binary)
    root = args.previous.resolve(strict=True)
    previous_file = root / "v24-entry-rewrite.json"
    require(digest(previous_file) == BASE_RECEIPT, "incorrect baseline receipt")
    previous = json.loads(previous_file.read_bytes())
    require(previous["package_source"] == prior.SOURCE and previous["snapshot"] == prior.SNAPSHOT
            and previous["entry"] == prior.ENTRY, "incorrect baseline package")
    base_text = root / "extended-rewriter.body"
    require(digest(base_text) == previous["extended_authored_body_sha256"], "incorrect authored scanner input")
    bundle = root / "v24-bundle"
    prior.indexed_bindings(bundle / prior.PACKAGE)
    functions, signatures = entry.inventory(bundle)
    rows = selected_rows(run, args.reader, bundle, previous, functions, signatures)
    fixtures = existing_fixtures(root, previous)
    levels, executables, expected = {}, {}, None
    for opt in (0, 3):
        label = f"O{opt}"
        baseline = previous["levels"][label]
        source = root / f"compiler-{label}.rs"
        require(digest(source) == baseline["compiler_rust_sha256"], "incorrect baseline Rust")
        original = source.read_bytes()
        rewriter = executable(args.rewriters / f"rewriter-{label}")
        require(digest(rewriter) == baseline["input_rewriter"]["sha256"], "incorrect input rewriter")
        archive = args.captures / (prior.ARCHIVE + ("-opt.rlib" if opt == 3 else ".rlib"))
        require(digest(archive) == baseline["host"]["archive_sha256"], "incorrect host stdio archive")
        authored = run.root / f"scanner-{label}.body"
        authored.write_text(scanner_text(base_text.read_text(encoding="ascii"), original, rows, functions),
                            encoding="ascii")
        rendered = run.command(f"make-scanner-{label}", rewriter, entry.REWRITER_SIGNATURE, stdin_path=authored)
        require(not rendered.stderr and rendered.stdout.startswith(b"fn lower_authenticated_source("),
                "authored scanner generation failed")
        scanner_source = authored.with_suffix(".rs")
        scanner_source.write_bytes(prior.REWRITER_WRAPPER + rendered.stdout)
        scanner = authored.with_suffix("")
        prior.link(run, args, scanner_source, scanner, opt)
        first = next(iter(rows.values()))
        invalid = run.command(f"wrong-scanner-selector-{label}", scanner, "0" * 64 + first["selector"][64:],
                              stdin_path=first["body"], exit_status=1)
        require(not (invalid.stdout or invalid.stderr), "unknown scanner selector emitted Rust")
        generated, linked = {}, {}
        for impl, row in rows.items():
            symbol = "llmlang_source_" + impl
            result = run.command(f"lower-{impl[:8]}-{label}", scanner, row["selector"], stdin_path=row["body"])
            emitted = result.stdout
            require(not result.stderr and exact_bytes(emitted, named_span(emitted, symbol)) == emitted.strip(),
                    f"{impl}: emitted Rust differs from its expected definition")
            generated[impl] = emitted
            linked[impl] = {key: row[key] for key in ("pins", "frame_sha256", "frame_bytes", "role")}
            linked[impl].update({"linked_symbol": symbol, "rust_sha256": entry.checksum(emitted),
                                 "removed_rust_sha256": entry.checksum(exact_bytes(original, named_span(original, symbol)))})
        combined = assemble(original, generated)
        for impl, emitted in generated.items():
            require(exact_bytes(combined, named_span(combined, "llmlang_source_" + impl)) == emitted.strip(),
                    f"{impl}: emitted definition did not enter the compiler")
        stable = ["llmlang_main", *("llmlang_source_" + impl for impl in (
            prior.FULL_CHECKER, prior.LEGACY_CHECKER, prior.LEGACY_LOWERER, prior.FULL_LOWERER))]
        for symbol in stable:
            require(exact_bytes(original, named_span(original, symbol))
                    == exact_bytes(combined, named_span(combined, symbol)), f"{symbol}: baseline definition drift")
        wrapper = rb"(?m)^mod regenerated_v24"
        require(exact_bytes(original, block_span(original, wrapper)) == exact_bytes(combined, block_span(combined, wrapper)),
                "baseline legacy checker drift")
        current = authored.read_bytes(), rendered.stdout, generated, combined
        if expected is None:
            expected = current
        require(expected == current, "complete raw Rust differs across optimization levels")
        rust = run.root / f"compiler-{label}.rs"
        rust.write_bytes(combined)
        binary = rust.with_suffix("")
        prior.link(run, args, rust, binary, opt, archive)
        baseline_elf = executable(root / f"compiler-{label}")
        require(digest(baseline_elf) == baseline["hybrid"]["sha256"], "incorrect baseline executable")
        executables.update({f"baseline-{label}": baseline_elf, f"linked-{label}": binary})
        levels[label] = {
            "input_rewriter": native_artifact(rewriter), "current_producer": native_artifact(scanner),
            "authored_scanner_sha256": digest(authored), "producer_rust_sha256": digest(scanner_source),
            "rust_sha256": digest(rust), "elf": native_artifact(binary), "host_archive_sha256": digest(archive),
            "regenerated_and_linked": linked, "omissions": run_omissions(run, args, combined, archive, opt, rows),
        }
    outcomes = entry.comparison(run, executables, fixtures)
    require(json.dumps(outcomes, sort_keys=True) == json.dumps(previous["outcomes"], sort_keys=True),
            "current raw outcomes differ from pinned prior evidence")
    receipt = run.root / "v24-link-closure.json"
    receipt.write_text(json.dumps({
        "scope": "v24-27-current-package-rows-regenerated-and-linked",
        "source": prior.SOURCE, "snapshot": prior.SNAPSHOT, "entry": prior.ENTRY, "baseline_receipt_sha256": BASE_RECEIPT,
        "previous_regenerated": {label: previous["levels"][label]["regenerated"] for label in levels},
        "abi_aliases": {"field_end": "llmlang_source_" + entry.FIELD_END},
        "stage0_retained": {prior.FULL_LOWERER: previous["all_v24_rows"][prior.FULL_LOWERER]},
        "levels": levels, "outcomes": outcomes, "commands": run.commands,
    }, indent=2, sort_keys=True) + "\n")
    return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("previous", "rewriters", "captures", "reader", "rustc", "linker", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
