"""Regenerate and exercise v24 row admission for the bound entry and full lowerer."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess

from bootstrap import hello_stage_cycle as hello, seed_suite
from bootstrap_conformance import Run, digest, executable, require

import v24_full_lowerer_admission as pins
import v24_own_package as own


OPERATION = "project-v24-module"
PROFILE = "bootstrap_v24_row_policy"
ENTRY = (own.ENTRY, "db81768e3d6e813f315bc28fb67fa8909a31cbbfdd7f181ddf5d7b968f63159d",
         "x86_64", "linux", "(args: LaunchArgs) -> ExitStatus", 4_625, 4_294,
         "16f376159a7b57430dc6d2b65d37105c6437243a7cca3db5e9594d04b468b2ec")
FULL = (pins.IMPLEMENTATION, pins.SIGNATURE, "", "", pins.SIGNATURE_TEXT,
        pins.ROW_BYTES, pins.BODY_BYTES, pins.ROW_SHA256)
ROWS = {"entry": ENTRY, "full-lowerer": FULL}
MODULE = b"""mod v24_row_policy {
    fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }
    pub(super) fn admit(input: &[u8]) -> Vec<u8> { lower_command_entry(input) }
"""

POLICY_SNAPSHOT = "5ad467db01b1d87969a5375cef8466e960402f1d86b3c8ad4b6b2c1dc2674aa4"
POLICY_IMPLEMENTATION = "ad46d2129bace8c369cc3e1f0aea2fca60e35f3bad0b51392b8bc5a7c8be6c11"
POLICY_FRAME_SHA256 = "89f542379c906b38bbdf350264beee5c97300fbe6060d1f92498ea371cef65ef"


def request(row):
    implementation, signature, *_ = row
    return (OPERATION, pins.SNAPSHOT, pins.PACKAGE, implementation, pins.CONTRACT, signature,
            *pins.DEPENDENCIES.values())


def oracle(bundle, row):
    implementation, signature, arch, os, signature_text, size, body_bytes, checksum = row
    package = bundle / pins.PACKAGE
    functions = json.loads((package / "functions.json").read_bytes())
    function, = (item for item in functions if item["implHash"] == implementation)
    signatures = json.loads((package / "function_signatures.json").read_bytes())
    canonical, = (item["functionSignatureContent"] for item in signatures if item["functionSignatureHash"] == signature)
    require((function["providedContractHash"], function["functionSignatureHash"], function["arch"],
             function["os"], canonical) == (pins.CONTRACT, signature, arch, os, signature_text),
            "wrong v24 debug row metadata")
    body = function["canonicalBody"].encode()
    parts = (implementation.encode(), body, pins.CONTRACT.encode(), signature.encode(),
             arch.encode(), os.encode(), signature.encode(), canonical.encode())
    frame = b"".join(len(part).to_bytes(4, "little") + part for part in parts)
    require(len(body) == body_bytes and len(frame) == size and sha256(frame).hexdigest() == checksum,
            "wrong frozen row bytes")
    return frame


def frozen_source(run, checkout):
    source = run.root / "source"
    for name, files in own.frozen_packages(run, checkout).items():
        for relative, content in files.items():
            path = source / seed_suite.PACKAGES / name / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(content)
    bundle = run.root / "bundle"
    seed_suite.write_bundle(bundle, source, pins.PACKAGE, seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {pins.PACKAGE: pins.SNAPSHOT})
    return source, bundle


def selected_policy(package, source, snapshot):
    metadata = json.loads((package / "package.json").read_bytes())
    manifest = json.loads((package / "manifest.json").read_bytes())
    dependencies = {
        name: json.loads((source / seed_suite.PACKAGES / name / "package.json").read_bytes())["selection"]["version"]
        for name in ("builtin", "stdlib")
    }
    require(metadata["name"] == PROFILE and metadata["snapshot_id"] == snapshot
            and manifest["profile"] == "llmlang.spg.tables.v15" and manifest["dependencies"] == dependencies,
            "wrong canonical policy package metadata")
    frame, _ = hello.selected_frame(package)
    require(sha256(frame).hexdigest() == POLICY_FRAME_SHA256, "wrong canonical policy frame")
    implementation, body, _, signature, arch, os, declared, signature_text = hello.split_frame(frame)
    require(implementation.decode() == POLICY_IMPLEMENTATION and not arch and not os
            and declared == signature and signature_text.decode() == hello.SIGNATURE,
            "wrong canonical policy implementation")
    return body


def policy_source(run, args, source):
    package = Path(__file__).with_name("v24-row-policy-spg")
    body = selected_policy(package, source, POLICY_SNAPSHOT)
    replay = None
    if args.server:
        args.server, args.z3 = map(executable, (args.server, args.z3))
        run.environment["Z3"] = str(args.z3)
        snapshot, implementation = hello.publish_portable(run, args, source, body.decode(), profile=PROFILE)
        recaptured = selected_policy(run.root / "portable-package", source, snapshot)
        require(implementation == POLICY_IMPLEMENTATION and recaptured == body,
                "MCP selected source differs from checked-in policy")
        replay = {"snapshot": snapshot, "server_sha256": digest(args.server), "z3_sha256": digest(args.z3)}
    path = run.root / "policy-body"
    path.write_bytes(body)
    return path, {"snapshot": POLICY_SNAPSHOT, "implementation": POLICY_IMPLEMENTATION,
                  "frame_sha256": POLICY_FRAME_SHA256, "mcp_replay": replay}


def controls(argv, expected, alternate):
    for index, label in enumerate(("operation", "snapshot", "package", "implementation", "contract",
                                  "signature", "builtin", "syscalls", "stdlib")):
        yield f"wrong-{label}", (*argv[:index], "wrong", *argv[index + 1:]), expected
    fields = hello.split_frame(expected)

    def frame(parts):
        return b"".join(len(part).to_bytes(4, "little") + part for part in parts)

    body = fields[1]
    changed = body[:12] + bytes((body[12] ^ 1,)) + body[13:]
    yield from (
        ("wrong-platform", argv, frame([*fields[:4], b"aarch64", b"linux", *fields[6:]])),
        ("same-pins-mutated-body", argv, frame([fields[0], changed, *fields[2:]])),
        ("missing-dependency", argv[:-1], expected),
        ("extra-arg", (*argv, "extra"), expected),
        ("dependency-order", (*argv[:6], *reversed(argv[6:])), expected),
        ("empty", argv, b""),
        ("truncated", argv, expected[:-1]),
        ("oversize", argv, expected.ljust(pins.ROW_BYTES + 1, b"\0")),
        ("invalid-field-length", argv, b"\xff" * 4 + expected[4:]),
        ("modified-signature-field", argv, expected[:-1] + b"x"),
        ("cross-row", argv, alternate),
    )


def pipe(run, label, producer, consumer, statuses):
    log = run.root / f"{label}.reader.stderr"
    with log.open("wb") as reader_err:
        upstream = subprocess.Popen(producer, cwd=run.root, env=run.environment,
                                    stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=reader_err)
        try:
            with upstream.stdout:
                result = subprocess.run(consumer, cwd=run.root, env=run.environment, stdin=upstream.stdout,
                                        capture_output=True, timeout=30)
            upstream.wait(timeout=30)
        finally:
            if upstream.poll() is None:
                upstream.kill()
                upstream.wait()
    actual = (upstream.returncode, result.returncode)
    require(actual == statuses and not log.stat().st_size and not result.stderr,
            f"{label}: unexpected pipeline statuses {actual} or diagnostics")
    run.commands.append({"name": label, "argv": [[str(arg) for arg in command] for command in (producer, consumer)],
                         "statuses": actual, "stdout_sha256": sha256(result.stdout).hexdigest()})
    return result.stdout


def derive_rewriter(args):
    receipt = json.loads(args.live_receipt.read_bytes())
    require(digest(args.live_receipt) == args.live_receipt_sha256, "wrong live receipt hash")
    step = receipt["levels"][args.capture_level]["passes"][args.capture_pass - 1]
    producer = step["producer"]
    captured = args.capture.read_bytes()
    require(step["generation"] == args.capture_pass
            and sha256(captured).hexdigest() == producer["assembled_rust_sha256"], "wrong producer capture")
    origin = producer["compiler_owned_inputs"]["lower_authenticated_source"]
    require(args.capture_pass == 2 and origin["origin"] == "producer_pass_1",
            "expected a rewriter regenerated by Pass 1")
    rust = own.exact_component(captured, b"fn lower_authenticated_source(", origin["rust_sha256"])
    return rust, origin


def prove(args):
    args.reader, args.rustc, args.linker = map(executable, (args.reader, args.rustc, args.linker))
    for name in ("checkout", "live_receipt", "capture", "crypto"):
        setattr(args, name, getattr(args, name).resolve(strict=True))
    require(digest(args.reader) == args.reader_sha256, "wrong maintained SPG exporter")
    require(digest(args.crypto) == args.crypto_sha256, "wrong SHA primitive")
    run = Run(args.output.resolve(), args.output.resolve())
    run.environment["RUSTC"] = str(args.rustc)
    rewriter_rust, origin = derive_rewriter(args)
    source, bundle = frozen_source(run, args.checkout)
    samples = {name: oracle(bundle, row) for name, row in ROWS.items()}
    body, publication = policy_source(run, args, source)
    host = Path(__file__).with_name("v24_row_policy_io.rs").read_bytes()
    results, expected_rust = {}, None
    for opt in (0, 3):
        label = f"O{opt}"
        rewriter = run.root / f"rewriter-{label}"
        source = rewriter.with_suffix(".rs")
        source.write_bytes(own.REWRITER_WRAPPER + rewriter_rust + b"\n")
        own.link(run, args, source, rewriter, opt)
        result = run.command(f"regenerate-{label}", rewriter, hello.SIGNATURE, stdin_path=body)
        require(not result.stderr and result.stdout.startswith(b"fn lower_command_entry("),
                "LLMLang rewriter did not produce a policy")
        module = MODULE + result.stdout + b"\n}\n"
        expected_rust = module if expected_rust is None else expected_rust
        require(module == expected_rust, "regenerated policy Rust differs across optimization")
        handoff = run.root / label
        handoff.mkdir()
        (handoff / "selected-row-provider.rs").write_bytes(module)
        adapter = run.root / f"gate-{label}.rs"
        adapter.write_bytes(host + b"\n" + module)
        gate = adapter.with_suffix("")
        flags = (args.rustc, "--edition=2021", "--target", own.TARGET, "-C", f"linker={args.linker}",
                 "-C", f"opt-level={opt}", "-C", "overflow-checks=yes", "-C", f"link-arg={args.crypto}")
        run.command(f"link-{label}", *flags, adapter, "-o", gate)
        linked = run.command(f"sha-provider-{label}", "/usr/bin/ldd", gate)
        mapped = [line.split("=>", 1)[1].strip().split()[0] for line in linked.stdout.decode().splitlines()
                  if line.strip().startswith("libcrypto.so.3 =>")]
        require(len(mapped) == 1 and Path(mapped[0]).resolve(strict=True) == args.crypto,
                "the test adapter did not load the pinned SHA primitive")
        omission = run.root / f"omit-{label}.rs"
        omission.write_bytes(host)
        missing = run.command(f"omit-{label}", *flags, omission, "-o", omission.with_suffix(""), exit_status=1)
        require(b"E0433" in missing.stderr and b"v24_row_policy" in missing.stderr
                and not omission.with_suffix("").exists(), "missing policy did not fail linkage")

        observations = {}
        for name, row in ROWS.items():
            argv = request(row)
            expected = samples[name]
            alternate, = (frame for other, frame in samples.items() if other != name)
            route = (args.reader, "bundle-fields", bundle, *argv[1:6])
            admitted = pipe(run, f"admit-{name}-{label}", route, (gate, *argv), (0, 0))
            require(admitted == expected, f"{name}: wrong authenticated bytes")
            wrong = (*route[:3], "0" * 64, *route[4:])
            require(not pipe(run, f"wrong-reader-snapshot-{name}-{label}", wrong, (gate, *argv), (1, 1)),
                    "wrong exporter snapshot emitted bytes")
            refusals = ["wrong-reader-snapshot"]
            for case, flags, payload in controls(argv, expected, alternate):
                fixture = run.root / f"{name}-{case}.input"
                fixture.write_bytes(payload)
                refused = run.command(f"{name}-{case}-{label}", gate, *flags, stdin_path=fixture, exit_status=1)
                require(not (refused.stdout or refused.stderr), f"{name}/{case}: refusal emitted bytes")
                refusals.append(case)
            observations[name] = {"row_bytes": len(admitted), "sha256": sha256(admitted).hexdigest(),
                                  "refusals": refusals}
        results[label] = {"rewriter_elf_sha256": digest(rewriter), "adapter_elf_sha256": digest(gate),
                          "omitting_policy_fails": True, "rows": observations}
    receipt = {"kind": "adr016-v24-authored-row-policy", "source": pins.SOURCE, "tree": pins.TREE,
               "snapshot": pins.SNAPSHOT, "ordered_dependencies": list(pins.DEPENDENCIES.items()),
               "command": OPERATION, "policy_publication": publication, "body_sha256": digest(body),
               "rust_sha256": sha256(expected_rust).hexdigest(),
               "producer": {"receipt_sha256": digest(args.live_receipt), "capture_sha256": digest(args.capture),
                            "level": args.capture_level, "pass": args.capture_pass, "rewriter": origin},
               "stage0_only_compiler_policy": {"spg_exporter": digest(args.reader)},
               "host_primitives": {"sha256": {"path": str(args.crypto), "sha256": digest(args.crypto)},
                                   "stdio": True},
               "tools": {"rustc": digest(args.rustc), "linker": digest(args.linker)},
               "levels": results, "commands": run.commands}
    (run.root / "v24-row-policy.json").write_text(json.dumps(receipt, indent=2) + "\n")
    print(f"Authored policy Rust {receipt['rust_sha256']} admitted both v24 rows at O0 and O3")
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
        parser.error("--server and --z3 must be supplied together for MCP publication")
    return prove(args)


if __name__ == "__main__":
    raise SystemExit(main())
