"""Regenerate the authenticated v24 entry and full checker on a pinned hybrid substrate."""

import argparse
from hashlib import sha256
import io
import json
from pathlib import Path
import re
import subprocess
import sys
import tarfile

from bootstrap import v24_own_package as prior
from bootstrap_conformance import BootstrapError, Run, digest, executable, native_artifact, require


PRIOR_RECEIPT = "dbc32bcb8053a153bc06e1f7517541ccf34b7dd7b7f7c98e61d693c585384c6d"
REWRITER_SIGNATURE = "(input: ByteSlice, links: ByteSlice) -> ByteVec"
FIELD_END = "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc"
SEED_SPANS = {
    prior.ENTRY: ("llmlang_main", "llmlang_source_" + prior.GUARD,
                  "cc4ba1e82e02789cabab6225480389f78392a90cff6ba92af55b735655c4f187"),
    prior.FULL_CHECKER: ("llmlang_source_" + prior.FULL_CHECKER,
                         "llmlang_source_71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0",
                         "d6ec671df23405a58fbed2f3ee2807fb22d0e9b9536b68ae798372ab1540a8ef"),
}
CALLS = {
    prior.ENTRY: {
        prior.FULL_CHECKER, prior.LEGACY_CHECKER, prior.GUARD,
        "747fc02618aa2c07932188f96f05a74bb17533af69db641c7905717361ace868",
        "71620684a07e5aabc463499b09c4048c1665ab6b8ad08e82ab0d4312a60bf2e0",
        "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
    },
    prior.FULL_CHECKER: {
        "8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b",
        FIELD_END, prior.FULL_LOWERER,
    },
}
HOST_ABI = b"""
fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }
fn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }
"""


def checksum(data):
    return sha256(data).hexdigest()


def inventory(bundle):
    package = bundle / prior.PACKAGE
    functions = {row["implHash"]: row for row in json.loads((package / "functions.json").read_bytes())}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in json.loads((package / "function_signatures.json").read_bytes())}
    return functions, signatures


def fields(functions, signatures, impl):
    row = functions[impl]
    pin = row["functionSignatureHash"]
    return [value.encode() for value in (
        impl, row["canonicalBody"], row["providedContractHash"], pin, row["arch"], row["os"], pin, signatures[pin],
    )]


def frame(fields):
    return b"".join(len(field).to_bytes(4, "little") + field for field in fields)


def io_bindings(bundle):
    lib = bundle / "stdlib"
    names = {row["interfaceHash"]: row["name"] for row in json.loads((lib / "interfaces.json").read_bytes())}
    return {names[row["interfaceHash"]]: row["implHash"]
            for row in json.loads((lib / "bindings.json").read_bytes())
            if (row["arch"], row["os"]) == ("x86_64", "linux")}


def extend_rewriter(body, rows, functions, bundle):
    """Add the two signatures and exact token forms consumed by the existing authored scanner."""
    text = body.decode("ascii")
    headers = {
        prior.ENTRY: ("(args: LaunchArgs) -> ExitStatus", "fn llmlang_main(args: LaunchArgs) -> ExitStatus "),
        prior.FULL_CHECKER: (
            "(input: ByteSlice, implementation: ByteSlice, contract: ByteSlice, signature: ByteSlice, "
            "links: ByteSlice, full: Bool) -> ByteVec",
            f"fn llmlang_source_{prior.FULL_CHECKER}(input: &[u8], implementation: &[u8], contract: &[u8], "
            "signature: &[u8], links: &[u8], full: bool) -> Vec<u8> ",
        ),
    }
    clauses = []
    for impl, (signature, header) in headers.items():
        require(rows[impl]["signature"] == signature, f"{impl}: unexpected signature")
        clauses.append(f'links == b{json.dumps(signature)} {{\n        &b{json.dumps(header)}[..]\n    }} else if ')
    anchor = "    let header = if links == "
    require(text.count(anchor) == 1, "unexpected authored header table")
    text = text.replace(anchor, "    let header = if " + "".join(clauses) + "links == ", 1)
    operands = {
        "slice :: len (args)": "args.len()",
        "slice::len(args)": "args.len()",
        "slice :: len (": "<[_]>::len(",
        "bootstrap_scalar::run_frame(": f"llmlang_source_{prior.FRAME}(",
        "I32": "i32",
    }
    bindings = io_bindings(bundle)
    for name in ("stdin", "stdout", "read", "write_all"):
        operands[f"stdlib :: io :: {name} ("] = f"llmlang_source_{bindings['stdlib.io.' + name]}("
    for impl, expected in CALLS.items():
        source = rows[impl]["body"].read_text(encoding="ascii")
        matches = list(re.finditer(r'call\s*\(\s*"([0-9a-f]{64})"\s*,\s*"([0-9a-f]{64})"\s*,\s*', source))
        require({match[1] for match in matches} == expected and expected <= functions.keys(),
                f"{impl}: unexpected call graph")
        for match in matches:
            require(match[2] == functions[match[1]]["providedContractHash"] == prior.PLAIN, "wrong call contract")
            # The original scanner maps this exact spelling to the linked field_end.
            if match[1] == FIELD_END:
                require(json.dumps(match[0]) in text, "authored field_end mapping differs")
            else:
                operands[match[0]] = f"llmlang_source_{match[1]}("
    for table, values in (("operands", operands), ("lowered", operands.values())):
        marker = f"    let {table} = [\n"
        require(text.count(marker) == 1, f"unexpected authored {table} table")
        text = text.replace(marker, marker + "".join(f"        &b{json.dumps(item)}[..],\n" for item in values), 1)
    return text.encode("ascii")


def splice(hybrid, generated):
    for impl, (symbol, next_symbol, pin) in SEED_SPANS.items():
        start = hybrid.index(f"fn {symbol} (".encode())
        end = hybrid.index(f"fn {next_symbol} (".encode(), start)
        require(checksum(hybrid[start:end]) == pin, f"{impl}: wrong seed span")
        replacement = generated.get(impl, b"")
        require(not replacement or replacement.startswith(f"fn {symbol}(".encode()),
                f"{impl}: unexpected emitted Rust symbol")
        hybrid = hybrid[:start] + replacement + b"\n" + hybrid[end:]
    return hybrid + HOST_ABI


def semantic_fixtures(run, checkout):
    directory = "draft/build/server"
    paths = [f"{directory}/{name}" for name in ("tests", "mcp_client.py", "run_timing.py")]
    result = run.command("fixture-archive", "/usr/bin/git", "-C", checkout, "archive", prior.SOURCE, *paths)
    with tarfile.open(fileobj=io.BytesIO(result.stdout)) as archive:
        archive.extractall(run.root, filter="data")
    sys.path.insert(0, str(run.root / directory / "tests"))
    from bootstrap_scalar_own_launch_e2e import compiler_inputs

    fixtures = {}
    for index, (name, (data, status)) in enumerate(compiler_inputs().items()):
        path = run.root / f"semantic-{index:02}.frame"
        path.write_bytes(data)
        fixtures[name] = (path, status, (), None)
    require(len(fixtures) == 22, "unexpected semantic fixture count")
    return fixtures


def comparison(run, executables, fixtures):
    outcomes = {}
    for index, (name, (path, status, argv, output_pin)) in enumerate(fixtures.items()):
        oracle = None
        for role, binary in executables.items():
            proc = run.command(f"case-{index:02}-{role}", binary, *argv, stdin_path=path, exit_status=status)
            outcome = (proc.stdout, proc.stderr, proc.returncode)
            if oracle is None:
                oracle = outcome
            require(outcome == oracle and not proc.stderr and bool(proc.stdout) == (status == 0),
                    f"{name}: raw process outcome differs for {role}")
            require(output_pin is None or checksum(proc.stdout) == output_pin, f"{name}: wrong Rust")
        outcomes[name] = {"argv_tail": argv, "stdin_sha256": digest(path), "exit": status,
                          "stdout_sha256": checksum(oracle[0]), "stderr_sha256": checksum(oracle[1])}
    return outcomes


def verify(args):
    run = Run(args.output.resolve(), args.output.resolve())
    for name in ("reader", "rustc", "linker"):
        path = executable(getattr(args, name))
        require(digest(path) == prior.PINS[name], f"{name}: pinned input differs")
        setattr(args, name, path)
    before = args.prior.resolve(strict=True)
    old_receipt = before / "v24-own-package.json"
    require(digest(old_receipt) == PRIOR_RECEIPT, "prior v24 receipt differs")
    old = json.loads(old_receipt.read_bytes())
    require(digest(args.live_receipt) == prior.PINS["live_receipt"], "live receipt differs")
    live = json.loads(args.live_receipt.read_bytes())
    args.dependencies = before / "v24-bundle"
    args.package = args.dependencies / prior.PACKAGE
    bundle = prior.seal_bundle(run, args, prior.frozen_packages(run, args.checkout))
    prior.indexed_bindings(bundle / prior.PACKAGE)
    rows = prior.export_rows(run, args, bundle)
    functions, signatures = inventory(bundle)
    for impl, row in rows.items():
        require(frame(fields(functions, signatures, impl)) == row["frame"].read_bytes(), "wrong frame encoding")
    origin = live["authenticated_source_rows"]["checker-rewriter"]
    pins = origin["pins"]
    original = run.command("rewriter-fields", args.reader, "bundle-fields",
                           bundle, prior.SNAPSHOT, prior.PACKAGE, *pins[:3])
    require(not original.stderr and checksum(original.stdout) == origin["framed_row_sha256"]
            and original.stdout == frame(fields(functions, signatures, pins[0])), "authored rewriter row differs")
    original_fields = prior.split_fields(original.stdout)
    require(original_fields[-1] == REWRITER_SIGNATURE.encode(), "wrong authored rewriter signature")
    extended = run.root / "extended-rewriter.body"
    extended.write_bytes(extend_rewriter(original_fields[1], rows, functions, bundle))
    seed_source = before / "seed-v24.rs"
    require(digest(seed_source) == prior.BASE_RUST, "bad Stage 0 source pin")
    seed_rust = seed_source.read_bytes()
    modules = {}
    for impl in sorted(functions):
        row = frame(fields(functions, signatures, impl))
        symbol = b"fn llmlang_source_" + impl.encode() + b" ("
        linked = symbol in seed_rust or impl == prior.ENTRY
        producer = ("regenerated" if impl in (*SEED_SPANS, prior.LEGACY_CHECKER)
                    else "retained_stage0_rust" if linked else "not_linked")
        modules[impl] = {"frame_bytes": len(row), "frame_sha256": checksum(row), "origin": producer}
    fixtures = semantic_fixtures(run, args.checkout)
    for name, mode, row, argv, expected in (
        ("legacy guard", "project-projector", rows[prior.GUARD]["frame"],
         (*rows[prior.GUARD]["pins"], *pins[3:]), prior.GUARD_RUST),
        ("full rewriter", "project-launcher-projector", run.root / "rewriter-fields.stdout", pins,
         live["levels"]["O0"]["passes"][0]["producer"]["compiler_owned_inputs"]["lower_authenticated_source"]["rust_sha256"]),
    ):
        fixtures[name] = (row, 0, (mode, *argv), expected)
        truncated = run.root / f"{mode}-truncated.frame"
        truncated.write_bytes(row.read_bytes()[:-1])
        fixtures[name + " truncated"] = (truncated, 1, (mode, *argv), None)
    empty_pin = ("0" * 64, *pins[1:])
    fixtures["wrong selected implementation"] = (
        run.root / "rewriter-fields.stdout", 1, ("project-launcher-projector", *empty_pin), None,
    )
    executables, levels, expected = {}, {}, None
    for opt in (0, 3):
        label = f"O{opt}"
        previous = old["levels"][label]
        base = before / f"own-v24-{label}.rs"
        rewriter = executable(before / f"rewriter-{label}")
        seed = executable(before / f"seed-v24-{label}")
        require(digest(base) == previous["hybrid_rust_sha256"]
                and digest(rewriter) == previous["rewriter"]["sha256"]
                and digest(seed) == previous["seed"]["sha256"], f"{label}: prior build differs")
        compiled = run.command(f"compile-rewriter-{label}", rewriter, REWRITER_SIGNATURE, stdin_path=extended)
        require(not compiled.stderr and compiled.stdout.startswith(b"fn lower_authenticated_source("),
                f"{label}: rewriter did not emit the authored extension")
        scanner_source = run.root / f"scanner-{label}.rs"
        scanner_source.write_bytes(prior.REWRITER_WRAPPER + compiled.stdout)
        scanner = scanner_source.with_suffix("")
        prior.link(run, args, scanner_source, scanner, opt)
        rejected = run.command(f"unsupported-signature-{label}", scanner, "() -> ByteVec",
                               stdin_path=rows[prior.ENTRY]["body"], exit_status=1)
        require(not (rejected.stdout or rejected.stderr), f"{label}: unsupported signature emitted bytes")
        generated = {}
        for impl in SEED_SPANS:
            row = rows[impl]
            result = run.command(f"regenerate-{impl[:8]}-{label}", scanner, row["signature"], stdin_path=row["body"])
            require(result.stdout and not result.stderr, f"{impl}: empty regeneration or diagnostics")
            generated[impl] = result.stdout
        raw = base.read_bytes()
        hybrid = splice(raw, generated)
        current = compiled.stdout, generated, hybrid
        if expected is None:
            expected = current
        require(expected == current, f"{label}: raw generated Rust differs")
        archive = args.captures / (prior.ARCHIVE + ("-opt.rlib" if opt == 3 else ".rlib"))
        require(digest(archive) == live["levels"][label]["host_link_inputs"]["stdio_archive_sha256"],
                f"{label}: wrong host archive")
        source = run.root / f"compiler-{label}.rs"
        source.write_bytes(hybrid)
        binary = source.with_suffix("")
        prior.link(run, args, source, binary, opt, archive)
        missing_module = b"\nmod regenerated_v24 {"
        require(raw.count(missing_module) == 1, "missing prior regenerated module")
        controls = {}
        for impl in (*SEED_SPANS, prior.LEGACY_CHECKER):
            remaining = {key: value for key, value in generated.items() if key != impl}
            substrate = raw.split(missing_module)[0] if impl == prior.LEGACY_CHECKER else raw
            omitted = run.root / f"without-{impl[:8]}-{label}.rs"
            omitted.write_bytes(splice(substrate, remaining))
            output = omitted.with_suffix("")
            diagnostic = prior.link(run, args, omitted, output, opt, archive, exit_status=1)
            code, symbol = ("E0433", "regenerated_v24") if impl == prior.LEGACY_CHECKER else ("E0425", SEED_SPANS[impl][0])
            require(not output.exists() and code.encode() in diagnostic.stderr and symbol.encode() in diagnostic.stderr,
                    f"{impl}: omission did not fail for the expected symbol")
            controls[impl] = code
        executables.update({f"seed-{label}": seed, f"hybrid-{label}": binary})
        levels[label] = {
            "seed_oracle": native_artifact(seed), "hybrid": native_artifact(binary),
            "compiler_rust_sha256": digest(source), "input_rewriter": native_artifact(rewriter),
            "extended_scanner_rust_sha256": digest(scanner_source), "scanner": native_artifact(scanner),
            "host": {"archive_sha256": digest(archive), "abi_sha256": checksum(HOST_ABI)},
            "regenerated": {
                **{impl: {"rust_sha256": checksum(code), "producer_elf_sha256": digest(scanner)}
                   for impl, code in generated.items()},
                prior.LEGACY_CHECKER: {
                    "rust_sha256": previous["regenerated_557e_rust_sha256"], "prior_receipt": PRIOR_RECEIPT,
                    "producer_elf_sha256": digest(rewriter),
                },
            },
            "omissions": controls,
        }
    outcomes = comparison(run, executables, fixtures)
    receipt = run.root / "v24-entry-rewrite.json"
    receipt.write_text(json.dumps({
        "scope": "v24-exact-entry-and-two-checkers-linked-with-stage0-substrate",
        "package_source": prior.SOURCE, "snapshot": prior.SNAPSHOT, "entry": prior.ENTRY,
        "stage0_rust_sha256": prior.BASE_RUST, "stage0_producer_sha256": prior.PINS["stage0"],
        "prior_receipt_sha256": PRIOR_RECEIPT, "source_row": origin,
        "extended_authored_body_sha256": digest(extended), "levels": levels, "outcomes": outcomes,
        "all_v24_rows": modules, "removed_seed_spans": {impl: item[2] for impl, item in SEED_SPANS.items()},
        "dependency_snapshots": prior.DEPENDENCIES, "commands": run.commands,
    }, indent=2, sort_keys=True) + "\n")
    return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "prior", "captures", "live-receipt", "reader", "rustc", "linker", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError, tarfile.TarError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
