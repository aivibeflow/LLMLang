"""Prove a regenerated, exact-profile v24 SPG package exporter."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil

from bootstrap import hello_stage_cycle as hello, hello_world_fields as fields
from bootstrap_conformance import Run, digest, executable, require

import v24_full_lowerer_admission as pins
import v24_own_package as own
import v24_row_policy as policy


PROFILE = "bootstrap_v24_spg_export"
EXPECTED_FRAME_SET = "5b7d1e0b2d4dcc4147955e8ed3d88be96411f4018649b71fb373c05b1be307d6"
FILE_BOUND = 1_048_576
HISTORICAL_REWRITER = "184ee0382ceda231744b3f3fe8e0b4f7876466bf3461b099bec057ba1a61acb9"
OPERATION = "bundle-fields"

POLICY_SNAPSHOT = "85c84c4b772cc49cd6a7c79c95da56b9e89ef2d571dea93827b6ecf136b79dcb"
POLICY_IMPLEMENTATION = "007cf0386cdbe058a864468195f69ce1ac4c9fb2980da5e7ff6acfad7e1b46f0"
POLICY_FRAME = "ca375036fd158b1204ce858b0138c7cb586d3918a3c339c9bbaffde1e0e3e607"
EXPECTED_AUTHORITY = "9f12ce86a799c4ae1404aaf47b505e85e36421fdc4d89910949006d59ae7351e"


def inventory(bundle):
    files = [bundle / "stage0-bundle.json"]
    for name in (pins.PACKAGE, *pins.DEPENDENCIES):
        files.extend(fields.authoritative(bundle / name))
    return files


def authority(files):
    checksum = sha256()
    for path in files:
        content = path.read_bytes()
        require(len(content) <= FILE_BOUND, "v24 file exceeds proof I/O limit")
        checksum.update(len(content).to_bytes(4, "little"))
        checksum.update(content)
    return checksum.hexdigest()


def selected_source(package, source, snapshot):
    metadata = json.loads((package / "package.json").read_bytes())
    manifest = json.loads((package / "manifest.json").read_bytes())
    dependencies = {
        name: json.loads((source / "draft/packages" / name / "package.json").read_bytes())["selection"]["version"]
        for name in ("builtin", "stdlib")
    }
    require(metadata["name"] == PROFILE and metadata["snapshot_id"] == snapshot
            and manifest["profile"] == "llmlang.spg.tables.v15" and manifest["dependencies"] == dependencies,
            "wrong exporter policy package metadata")
    frame, _ = hello.selected_frame(package)
    require(sha256(frame).hexdigest() == POLICY_FRAME, "wrong canonical exporter frame")
    implementation, body, _, signature, arch, os, declared, signature_text = hello.split_frame(frame)
    require(implementation.decode() == POLICY_IMPLEMENTATION and not arch and not os
            and declared == signature and signature_text.decode() == hello.SIGNATURE,
            "wrong canonical exporter implementation")
    return body


def requests(bundle):
    rows = json.loads((bundle / pins.PACKAGE / "functions.json").read_bytes())
    omitted = [row for row in rows if row["implHash"] == HISTORICAL_REWRITER]
    require(len(rows) == 33 and len(omitted) == 1, "unexpected v24 reference inventory")
    for row in sorted(rows, key=lambda row: row["implHash"]):
        if row != omitted[0]:
            yield (pins.SNAPSHOT, pins.PACKAGE, row["implHash"], row["providedContractHash"],
                   row["functionSignatureHash"])


def exercise(run, gate, bundle, selectors, references, label):
    emitted = {}
    for selector in selectors:
        impl = selector[2]
        result = run.command(f"{label}-{impl[:8]}", gate, OPERATION, bundle, *selector)
        require(not result.stderr and result.stdout == references[impl], f"{impl}: exporter output differs")
        emitted[impl] = sha256(result.stdout).hexdigest()
    first = selectors[0]
    changed = {}
    for index, name in enumerate(("snapshot", "package", "implementation", "contract", "signature")):
        changed[name] = (bundle, (*first[:index], "0" * 64, *first[index + 1:]))
    for relative in ("bootstrap_scalar/functions.dump", "bootstrap_scalar/functions.index.json",
                     "bootstrap_scalar/function_signatures.index.json", "bootstrap_scalar/package.json",
                     "bootstrap_scalar/bindings.index.json", "builtin/package.json",
                     "syscalls/manifest.json", "stdlib/functions.dump", "stage0-bundle.json"):
        name = relative.replace("/", "-")
        target = run.root / f"{label}-{name}"
        shutil.copytree(bundle, target)
        path = target / relative
        data = path.read_bytes()
        path.write_bytes(data[:-1] + bytes((data[-1] ^ 1,)))
        changed[name] = (target, first)
    for name, (root, selector) in changed.items():
        result = run.command(f"{label}-refuse-{name}", gate, OPERATION, root, *selector, exit_status=1)
        require(not (result.stdout or result.stderr), f"{name}: nonempty refusal")
    return emitted, list(changed)


def verify(args):
    args.reader, args.rustc, args.linker = map(executable, (args.reader, args.rustc, args.linker))
    for name in ("checkout", "live_receipt", "capture", "crypto"):
        setattr(args, name, getattr(args, name).resolve(strict=True))
    require(digest(args.reader) == args.reader_sha256 and digest(args.crypto) == args.crypto_sha256,
            "wrong maintained reader or host SHA primitive")
    run = Run(args.output.resolve(), args.output.resolve())
    run.environment["RUSTC"] = str(args.rustc)
    rewriter_source, origin = policy.derive_rewriter(args)
    source, bundle = policy.frozen_source(run, args.checkout)
    files = inventory(bundle)
    selectors = list(requests(bundle))
    expected = {}
    for selector in selectors:
        impl = selector[2]
        result = run.command(f"reference-{impl[:8]}", args.reader, OPERATION, bundle, *selector)
        require(not result.stderr and result.stdout, f"{impl}: maintained exporter failed")
        parts = hello.split_frame(result.stdout)
        require((parts[0].decode(), parts[2].decode(), parts[3].decode(), parts[6].decode())
                == (impl, selector[3], selector[4], selector[4]), f"{impl}: wrong maintained exporter identity")
        expected[impl] = result.stdout
    frame_set = sha256(b"".join(expected.values())).hexdigest()
    require(frame_set == EXPECTED_FRAME_SET, "maintained exporter differs from the frozen ordered v24 frame set")
    authority_sha256 = authority(files)
    require(authority_sha256 == EXPECTED_AUTHORITY, "frozen file authority differs from authored profile")
    body = selected_source(Path(__file__).with_name("v24-spg-export-spg"), source, POLICY_SNAPSHOT)
    authored = run.root / "authored-exporter-body"
    authored.write_bytes(body)
    publication = {"snapshot": POLICY_SNAPSHOT, "implementation": POLICY_IMPLEMENTATION,
                   "frame_sha256": POLICY_FRAME}
    if args.server:
        args.server, args.z3 = map(executable, (args.server, args.z3))
        run.environment["Z3"] = str(args.z3)
        snapshot, implementation = hello.publish_portable(run, args, source, body.decode(), profile=PROFILE)
        replayed = selected_source(run.root / "portable-package", source, snapshot)
        require(implementation == POLICY_IMPLEMENTATION and replayed == body,
                "MCP publication differs from the stored exporter implementation")
        publication["mcp_replay"] = {"snapshot": snapshot, "server_sha256": digest(args.server),
                                     "z3_sha256": digest(args.z3)}

    names = ", ".join(json.dumps(path.relative_to(bundle).as_posix()) for path in files)
    prefix = f"const FILES: &[&str] = &[{names}];\nconst FILE_BOUND: u64 = {FILE_BOUND};\n".encode()
    host = Path(__file__).with_name("v24_spg_export_io.rs").read_bytes()
    results, emitted_rust = {}, None
    for optimization in (0, 3):
        label = f"O{optimization}"
        source_file = run.root / f"rewriter-{label}.rs"
        source_file.write_bytes(own.REWRITER_WRAPPER + rewriter_source + b"\n")
        rewriter = source_file.with_suffix("")
        own.link(run, args, source_file, rewriter, optimization)
        result = run.command(f"emit-{label}", rewriter, hello.SIGNATURE, stdin_path=authored)
        require(not result.stderr and result.stdout.startswith(hello.HEADER), "authored emitter refused exporter body")
        if emitted_rust is None:
            emitted_rust = result.stdout
        require(result.stdout == emitted_rust, "authored SPG export Rust differs across levels")
        gate_source = run.root / f"spg-export-{label}.rs"
        gate_source.write_bytes(prefix + host + b"\n" + result.stdout + b"\n")
        gate = gate_source.with_suffix("")
        run.command(f"link-{label}", args.rustc, "--edition=2021", "--target", own.TARGET,
                    "-C", f"linker={args.linker}", "-C", f"opt-level={optimization}",
                    "-C", "overflow-checks=yes", "-C", f"link-arg={args.crypto}", gate_source, "-o", gate)
        linked = run.command(f"sha-provider-{label}", "/usr/bin/ldd", gate)
        mapped = [line.split("=>", 1)[1].strip().split()[0] for line in linked.stdout.decode().splitlines()
                  if line.strip().startswith("libcrypto.so.3 =>")]
        require(len(mapped) == 1 and Path(mapped[0]).resolve(strict=True) == args.crypto,
                "the test adapter did not load the pinned SHA primitive")
        rows, refusals = exercise(run, gate, bundle, selectors, expected, label)
        results[label] = {"rows": rows, "refusals": refusals, "elf_sha256": digest(gate),
                          "rewriter_elf_sha256": digest(rewriter)}
    receipt = {"kind": "adr016-v24-authored-spg-export", "source": pins.SOURCE, "tree": pins.TREE,
               "snapshot": pins.SNAPSHOT, "ordered_dependency_pins": list(pins.DEPENDENCIES.items()),
               "authority_sha256": authority_sha256, "inventory": [p.relative_to(bundle).as_posix() for p in files],
               "published_policy": publication, "authored_body_sha256": digest(authored),
               "exporter_rust_sha256": sha256(emitted_rust).hexdigest(),
               "frame_set_sha256": frame_set,
               "reference_exporter_sha256": digest(args.reader),
               "producer": {"receipt_sha256": digest(args.live_receipt), "capture_sha256": digest(args.capture),
                            "rewriter": origin},
               "host_tools": {"sha256": digest(args.crypto), "rustc": digest(args.rustc), "linker": digest(args.linker)},
               "levels": results, "commands": run.commands}
    (run.root / "v24-spg-export.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(f"{len(expected)} SPG rows matched the maintained exporter at O0 and O3")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "live-receipt", "capture", "reader", "rustc", "linker", "crypto"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("live-receipt-sha256", "reader-sha256", "crypto-sha256"):
        parser.add_argument(f"--{name}", required=True)
    parser.add_argument("--capture-level", choices=("O0", "O3"), required=True)
    parser.add_argument("--capture-pass", type=int, choices=(2,), required=True)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--z3", type=Path)
    args = parser.parse_args()
    if bool(args.server) != bool(args.z3):
        parser.error("--server and --z3 are paired")
    return verify(args)


if __name__ == "__main__":
    raise SystemExit(main())
