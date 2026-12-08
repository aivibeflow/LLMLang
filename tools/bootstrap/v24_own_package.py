"""Admit the actual bound v24 compiler package and re-link one authored helper."""

import argparse
from hashlib import sha256
import io
import json
import re
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile

from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, native_artifact, require


SOURCE = "37f892bddf5784d157f67dae25dbc2eda120424a"
TREE = "94f63ff4fc52da2d74bb5c09c2524a22435120d8"
SNAPSHOT = "47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37"
PACKAGE = "bootstrap_scalar"
DEPENDENCIES = {
    "builtin": "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f",
    "syscalls": "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
    "stdlib": "8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c",
}
PLAIN = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
ENTRY = "d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb"
FRAME = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
LEGACY_CHECKER = "557e374a4116e4ea642faab3c1331f35a464d8e485bd735aaa5701b08bcf66b0"
FULL_CHECKER = "6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3"
FULL_LOWERER = "820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1"
LEGACY_LOWERER = "b87a1e99ce4336b67880c8366f529f220cc03775eec60615f076523aff0448af"
GUARD = "3f6971a5ebc9e96b7cc94b585a44592ab9b6feea39e5c503915f3ecedaae50d5"
REACHABLE = {
    ENTRY: (LEGACY_CHECKER, FULL_CHECKER), LEGACY_CHECKER: (LEGACY_LOWERER,),
    FULL_CHECKER: (FULL_LOWERER,), FULL_LOWERER: (), LEGACY_LOWERER: (),
}
PINS = {
    "live_receipt": "4cd57125356589ce831352be8be2728652fda1f4223dfdc734ebb5f06e7210ba",
    "stage0": "d5d91894afd9332fd5b0dc45293824f580d8245f9a9239d4d3e63bb222145804",
    "reader": "8eb5932d3dc835688a7132e600ec86c42845c7d8d81d435c5638024b865fea93",
    "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
    "linker": "a23ecab8ff08f09ad8c80602c2c5df7f49e09c25905cb8975902e101bf72635f",
    "z3": "1cc0766515f49af2b79d2243685f496814b0feb9ceab28744cfecdbf7c5f5d9c",
}
BASE_RUST = "c17c045497153c94a63bd86e3123687d35a43034f676a11b161b80303058cb93"
REMOVED = "02896c271df5a3f6b3831108a310e99948e04363e9eec4a2a18342afe9f81efa"
GUARD_RUST = "7652d29b8e6c282757e93ae6512905289c358832ec60e6e4e88d59fdc8412101"
ARCHIVE = "libllmlang_8467d0fcc441b3e7a60b61736a57c534afb80b3106d6abaeaa74947af2cd668f"
REWRITER_WRAPPER = b"""
use std::io::{Read, Write};
fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }
fn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }
fn main() -> std::process::ExitCode {
    let mut args = std::env::args_os().skip(1);
    let Some(signature) = args.next() else { return 1.into() };
    if args.next().is_some() { return 1.into(); }
    let mut body = Vec::new();
    if std::io::stdin().take(131_073).read_to_end(&mut body).is_err() { return 2.into(); }
    if body.len() > 131_072 { return 1.into(); }
    let rust = lower_authenticated_source(&body, signature.as_encoded_bytes());
    if rust.is_empty() { return 1.into(); }
    if std::io::stdout().write_all(&rust).is_err() { return 2.into(); }
    0.into()
}
"""


def frozen_packages(run, checkout):
    require(run.command("source-tree", "/usr/bin/git", "-C", checkout, "rev-parse",
                        f"{SOURCE}^{{tree}}").stdout.strip().decode() == TREE, "wrong pinned v24 Git tree")
    paths = [f"draft/packages/{name}" for name in (PACKAGE, *DEPENDENCIES)]
    archive = run.command("archive-packages", "/usr/bin/git", "-C", checkout, "archive", SOURCE, *paths)
    with tarfile.open(fileobj=io.BytesIO(archive.stdout)) as tar:
        return {name: {Path(item.name).relative_to(root).as_posix(): tar.extractfile(item).read()
                       for item in tar.getmembers() if item.isfile() and Path(item.name).is_relative_to(root)}
                for name, root in zip((PACKAGE, *DEPENDENCIES), map(Path, paths), strict=True)}


def seal_package(root, official, destination):
    require(root.is_absolute() and root.is_dir() and not root.is_symlink(), f"{root}: expected an absolute package")
    entries = list(root.rglob("*"))
    require(all(not path.is_symlink() for path in entries), f"{root}: package contains a symlink")
    require({path.relative_to(root).as_posix() for path in entries if not path.is_dir()} == official.keys(),
            f"{root}: exact package inventory differs")
    matched = {}
    for name, expected in official.items():
        path = root / name
        require(path.is_file() and not path.is_symlink(), f"{path}: expected a regular file")
        with path.open("rb") as stream:
            actual = stream.read(len(expected) + 1)
        require(actual == expected, f"{path}: package bytes differ")
        matched[name] = actual
    destination.mkdir()
    for name, actual in matched.items():
        path = destination / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(actual)


def seal_bundle(run, args, frozen):
    bundle = run.root / "v24-bundle"
    bundle.mkdir()
    for name, official in frozen.items():
        original = args.package if name == PACKAGE else args.dependencies / name
        seal_package(original, official, bundle / name)
    metadata = json.loads((bundle / PACKAGE / "package.json").read_bytes())
    require(metadata["snapshot_id"] == SNAPSHOT, "unexpected v24 snapshot")
    paths = {name: {"path": name, "snapshot_id": pin} for name, pin in DEPENDENCIES.items()}
    (bundle / "stage0-bundle.json").write_text(json.dumps({
        "profile": "llmlang.stage0.linux-x86_64.v1", "package": {"path": PACKAGE, "snapshot_id": SNAPSHOT},
        "dependencies": list(paths.values()),
    }) + "\n")
    return bundle


def indexed_bindings(package):
    interfaces = {item["interfaceHash"]: item["name"] for item in json.loads((package / "interfaces.json").read_bytes())}
    bindings = {interfaces[item["interfaceHash"]]: item["implHash"]
                for item in json.loads((package / "bindings.json").read_bytes())
                if (item["arch"], item["os"]) == ("x86_64", "linux")}
    expected = {"bootstrap_scalar.main": ENTRY, "bootstrap_scalar.run_frame": FRAME}
    require(bindings == expected, "wrong native v24 binding table")
    return {"entry_point": "bootstrap_scalar.main", "bindings": [
        {"interface": name, "implementation": impl, "required_contract": PLAIN}
        for name, impl in expected.items()
    ]}


def split_fields(data):
    fields = []
    for _ in range(8):
        require(len(data) >= 4, "short selected-field header")
        size = int.from_bytes(data[:4], "little")
        require(size <= len(data) - 4, "truncated selected-field body")
        fields.append(data[4:4 + size])
        data = data[4 + size:]
    require(not data, "trailing selected-field data")
    return fields


def export_rows(run, args, bundle):
    package = bundle / PACKAGE
    funcs = {row["implHash"]: row for row in json.loads((package / "functions.json").read_bytes())}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in json.loads((package / "function_signatures.json").read_bytes())}
    rows = {}
    for impl in (*REACHABLE, GUARD):
        body = funcs[impl]
        signature = body["functionSignatureHash"]
        pins = impl, PLAIN, signature
        text = signatures[signature]
        args_for_row = (args.reader, "bundle-fields", bundle, SNAPSHOT, PACKAGE, *pins)
        result = run.command(f"fields-{impl[:8]}", *args_for_row)
        proposed = [impl, body["canonicalBody"], PLAIN, signature, body["arch"], body["os"], signature, text]
        require(not result.stderr and split_fields(result.stdout) == [item.encode() for item in proposed],
                f"{impl}: reader did not export the exact authenticated row")
        path = run.root / f"{impl[:8]}.body"
        path.write_bytes(proposed[1].encode())
        rows[impl] = {"pins": pins, "signature": text, "frame_sha256": sha256(result.stdout).hexdigest(),
                      "frame_bytes": len(result.stdout), "body": path, "frame": run.root / f"fields-{impl[:8]}.stdout"}
        if impl in REACHABLE:
            calls = [callee for callee in REACHABLE if f'call("{callee}"' in proposed[1]]
            require(set(calls) == set(REACHABLE[impl]), f"{impl}: unexpected reached compiler helper")
    wrong = run.command("wrong-reader-pin", args.reader, "bundle-fields", bundle, SNAPSHOT, PACKAGE,
                        ENTRY, PLAIN, "0" * 64, exit_status=1)
    require(not (wrong.stdout or wrong.stderr), "wrong field pin emitted bytes")
    return rows


def stage0_entry(run, args, bundle):
    spec = indexed_bindings(bundle / PACKAGE)
    path = run.root / "selection.json"
    path.write_text(json.dumps(spec) + "\n")
    command = (args.stage0, bundle, "--binding-selection")
    first = run.command("stage0-v24", *command, path)
    second = run.command("stage0-v24-repeat", *command, path)
    require(first.stdout == second.stdout and not (first.stderr or second.stderr)
            and sha256(first.stdout).hexdigest() == BASE_RUST, "v24 bound Stage 0 Rust differs")
    original = run.root / "seed-v24.rs"
    original.write_bytes(first.stdout)
    bad = run.root / "wrong-selection.json"
    spec["bindings"][0]["implementation"] = FRAME
    bad.write_text(json.dumps(spec) + "\n")
    require(not run.command("stage0-wrong-binding", *command, bad, exit_status=1).stdout,
            "wrong native binding emitted Rust")
    return original


def exact_component(capture, needle, checksum):
    matches = list(re.finditer(rb"(?m)^" + re.escape(needle), capture))
    require(len(matches) == 1, "ambiguous recorded component")
    tail = capture[matches[0].start():]
    for end, byte in enumerate(tail):
        if byte == 10 and sha256(tail[:end]).hexdigest() == checksum:
            return tail[:end]
    raise BootstrapError("captured component differs from its emitted Rust pin")


def reuse_measured_components(captures, level, proof):
    measured = {}
    origins = []
    for step in proof["passes"]:
        generation = step["generation"]
        source = captures / f"producer-{level}-{generation}.rs"
        raw = source.read_bytes()
        require(sha256(raw).hexdigest() == step["producer"]["assembled_rust_sha256"], "producer capture differs")
        inputs = step["producer"]["compiler_owned_inputs"]
        pins = {}
        for name in ("field_end", "lower_authenticated_source"):
            info = inputs[name]
            code = exact_component(raw, f"fn {name}(".encode(), info["rust_sha256"])
            require(code == measured.setdefault(name, code), f"{name} differs by measured generation")
            pins[name] = info
        origins.append({"generation": generation, "producer_rust_sha256": digest(source), "components": pins})
    require([item["generation"] for item in origins] == [1, 2], "expected both measured producer captures")
    return measured, origins


def link(run, args, source, elf, level, archive=None, *, exit_status=0):
    extern = ("--extern", f"llmlang_native={archive}") if archive else ()
    return run.command(f"link-{elf.name}", args.rustc, "--edition=2021", "--target", TARGET,
                       "-C", f"linker={args.linker}", "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
                       *extern, source, "-o", elf, exit_status=exit_status)


def splice(original, generated, field):
    start = original.index(f"fn llmlang_source_{LEGACY_CHECKER} (".encode())
    stop = original.index(f"pub fn llmlang_source_{FRAME} (".encode(), start)
    require(sha256(original[start:stop]).hexdigest() == REMOVED, "wrong seed helper span")
    adapter = Path(__file__).with_name("v24_own_package_abi.rs").read_bytes()
    marker = b"    // @REGENERATED_557E@"
    require(adapter.count(marker) == 1 and generated.count(b"fn project_command_entry(") == 1,
            "wrong regenerated helper form")
    wrapper, module = adapter.split(b"\nmod regenerated_v24 {", 1)
    remainder = original[:start] + wrapper + original[stop:] + b"\n" + field + b"\n"
    module = b"\nmod regenerated_v24 {" + module.replace(marker, generated, 1)
    return remainder + module, remainder


def check_route(run, bundle, frozen):
    # Byte drift in the selected binding or a transitive dependency fails
    # before an emitter can consume the staged package.
    for name, filename in ((PACKAGE, "bindings.index.json"), ("syscalls", "manifest.json")):
        altered = run.root / f"wrong-{name}"
        shutil.copytree(bundle / name, altered)
        path = altered / filename
        path.write_bytes(path.read_bytes() + b" ")
        try:
            seal_package(altered, frozen[name], run.root / f"unexpected-{name}")
        except BootstrapError as error:
            require("package bytes differ" in str(error), f"{name}: wrong rejection")
        else:
            raise BootstrapError(f"{name}: accepted changed package bytes")


def verify(args):
    run = Run(args.output.resolve(), args.output.resolve())
    for name, pin in PINS.items():
        path = getattr(args, name).resolve(strict=True) if name == "live_receipt" else executable(getattr(args, name))
        require(digest(path) == pin, f"{name}: pinned input differs")
        setattr(args, name, path)
    args.captures = args.captures.resolve(strict=True)
    run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    official = frozen_packages(run, args.checkout)
    bundle = seal_bundle(run, args, official)
    check_route(run, bundle, official)
    rows = export_rows(run, args, bundle)
    stage0 = stage0_entry(run, args, bundle)
    proof = json.loads(args.live_receipt.read_bytes())
    guard = rows[GUARD]
    request = ("project-projector", *guard["pins"], DEPENDENCIES["builtin"], DEPENDENCIES["stdlib"])
    short = run.root / "truncated-guard.frame"
    short.write_bytes(guard["frame"].read_bytes()[:-1])
    results, expected_rust = {}, None
    for opt in (0, 3):
        label = f"O{opt}"
        level = proof["levels"][label]
        code, origins = reuse_measured_components(args.captures, label, level)
        rewritten = run.root / f"rewriter-{label}.rs"
        rewritten.write_bytes(REWRITER_WRAPPER + code["lower_authenticated_source"] + b"\n")
        rewriter = rewritten.with_suffix("")
        link(run, args, rewritten, rewriter, opt)
        emitted = None
        for impl in REACHABLE:
            row = rows[impl]
            result = run.command(f"lower-{impl[:8]}-{label}", rewriter, row["signature"], stdin_path=row["body"],
                                 exit_status=0 if impl == LEGACY_CHECKER else 1)
            require(not result.stderr, "rewriter wrote diagnostics")
            if impl == LEGACY_CHECKER:
                require(result.stdout, "rewriter omitted the measured helper")
                emitted = result.stdout
            else:
                require(not result.stdout, "unsupported signature emitted Rust")
        if expected_rust is None:
            expected_rust = emitted
        require(emitted == expected_rust and emitted, "regenerated 557e Rust differs")

        hybrid, missing = splice(stage0.read_bytes(), emitted, code["field_end"])
        hybrid_source = run.root / f"own-v24-{label}.rs"
        hybrid_source.write_bytes(hybrid)
        missing_source = run.root / f"without-557e-{label}.rs"
        missing_source.write_bytes(missing)
        stdio = args.captures / (ARCHIVE + ("-opt.rlib" if opt == 3 else ".rlib"))
        require(digest(stdio) == level["host_link_inputs"]["stdio_archive_sha256"], "wrong pinned runtime archive")
        seed = run.root / f"seed-v24-{label}"
        compiler = hybrid_source.with_suffix("")
        link(run, args, stage0, seed, opt, stdio)
        link(run, args, hybrid_source, compiler, opt, stdio)
        miss = missing_source.with_suffix("")
        failed = link(run, args, missing_source, miss, opt, stdio, exit_status=1)
        require(not miss.exists() and b"regenerated_v24" in failed.stderr and b"E0433" in failed.stderr,
                "regenerated helper omission did not fail")
        for name, candidate in (("seed", seed), ("hybrid", compiler)):
            result = run.command(f"{name}-guard-{label}", candidate, *request, stdin_path=guard["frame"])
            require(not result.stderr and sha256(result.stdout).hexdigest() == GUARD_RUST,
                    "bound legacy-projector output differs")
            refused = run.command(f"{name}-truncate-{label}", candidate, *request, stdin_path=short, exit_status=1)
            require(not (refused.stdout or refused.stderr), "truncated frame emitted output")
        results[label] = {
            "captured_component_origins": origins, "rewriter": native_artifact(rewriter),
            "seed": native_artifact(seed), "hybrid": native_artifact(compiler),
            "hybrid_rust_sha256": digest(hybrid_source), "regenerated_557e_rust_sha256": sha256(emitted).hexdigest(),
            "retained_seed_compiler_rows_in_audited_closure": [impl for impl in REACHABLE if impl != LEGACY_CHECKER],
            "omission": "E0433", "legacy_guard_rust_sha256": GUARD_RUST,
        }
    evidence = run.root / "v24-own-package.json"
    evidence.write_text(json.dumps({
        "scope": "exact-bound-v24-package-stage0-and-one-regenerated-helper",
        "source": SOURCE, "snapshot": SNAPSHOT, "bound_entry": ENTRY, "compiler_abi_rows": REACHABLE,
        "stage0_rust_sha256": BASE_RUST, "removed_seed_helper_rust_sha256": REMOVED,
        "link_adapter_sha256": digest(Path(__file__).with_name("v24_own_package_abi.rs")),
        "rows": {impl: {k: v for k, v in row.items() if k not in ("body", "frame")} for impl, row in rows.items()},
        "levels": results, "commands": run.commands,
    }, indent=2, sort_keys=True) + "\n")
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "package", "dependencies", "output", "captures", *PINS):
        parser.add_argument(f"--{name.replace('_', '-')}", type=Path, required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError, tarfile.TarError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
