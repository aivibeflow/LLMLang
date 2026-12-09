"""Authenticate and forward the exact bound v24 full-lowerer row with an authored gate."""

import argparse
from hashlib import sha256
import json
import shutil
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch


SUPPORT = "d083ad2854822d63fdd47c87dd30e4514d8c1f13"
CLOSURE = "d68eee40e6d28a584a179c262a72ebd24f170bf0"
SOURCE = "37f892bddf5784d157f67dae25dbc2eda120424a"
TREE = "94f63ff4fc52da2d74bb5c09c2524a22435120d8"
SNAPSHOT = "47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37"
PACKAGE = "bootstrap_scalar"
PROFILE = "v24_full_lowerer_admission"
IMPLEMENTATION = "820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1"
CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
SIGNATURE = "15acc87a87fde3998edeb17a6516cf0cd363323cdbe628b681ee2c8d64b8ee72"
SIGNATURE_TEXT = ("(input: ByteSlice, source_signature: ByteSlice, implementation: ByteSlice, "
                  "signature: ByteSlice, links: ByteSlice, full: Bool) -> ByteVec")
ROW_BYTES = 125_128
BODY_BYTES = 124_703
ROW_SHA256 = "9dc5d186bc943a610e932125837d3b9d5eebbf6e8da59056247f752106141681"
BODY_SHA256 = "ff24bc6a65b356c65953503509ae6d8e03d5c5039cebcd94298b3fff64d68ec7"
DEPENDENCIES = {
    "builtin": "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f",
    "syscalls": "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
    "stdlib": "8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c",
}
EXPORT = ("bundle-fields", SNAPSHOT, PACKAGE, IMPLEMENTATION, CONTRACT, SIGNATURE)
ADMIT = ("admit-v24-full-lowerer", *EXPORT[1:], *DEPENDENCIES.values())


def source_frame(bundle, require):
    """Build an independent byte oracle from the pinned Git debug rows."""
    package = bundle / PACKAGE
    functions = json.loads((package / "functions.json").read_bytes())
    function, = (item for item in functions if item["implHash"] == IMPLEMENTATION)
    signatures = json.loads((package / "function_signatures.json").read_bytes())
    signature, = (item["functionSignatureContent"] for item in signatures
                  if item["functionSignatureHash"] == SIGNATURE)
    require((function["providedContractHash"], function["functionSignatureHash"],
             function["arch"], function["os"], signature) == (CONTRACT, SIGNATURE, "", "", SIGNATURE_TEXT),
            "wrong v24 full-lowerer function metadata")
    body = function["canonicalBody"].encode()
    require(len(body) == BODY_BYTES and sha256(body).hexdigest() == BODY_SHA256,
            "wrong v24 full-lowerer body")
    parts = (IMPLEMENTATION.encode(), body, CONTRACT.encode(), SIGNATURE.encode(), b"", b"",
             SIGNATURE.encode(), signature.encode())
    framed = b"".join(len(part).to_bytes(4, "little") + part for part in parts)
    require(len(framed) == ROW_BYTES and sha256(framed).hexdigest() == ROW_SHA256,
            "wrong v24 full-lowerer frame")
    return framed


def prove(args):
    # The shared writer and authored read-loop template remain on their exact
    # v22 support revision. The override applies only while publishing v24.
    support = args.support_checkout.resolve(strict=True)
    if subprocess.check_output(["/usr/bin/git", "-C", support, "rev-parse", "HEAD"],
                               text=True).strip() != SUPPORT:
        raise ValueError("wrong admission support checkout")
    if subprocess.check_output(["/usr/bin/git", "-C", support, "status", "--porcelain"]):
        raise ValueError("admission support checkout differs from its pinned tree")
    sys.path.insert(0, str(support / "tools"))
    from bootstrap import seed_suite
    from bootstrap import stage0_v22_authored_input as v22
    from bootstrap.stage0_v14_artifacts import REVISIONS, SNAPSHOTS, elf_receipt
    from bootstrap.stage0_v14_launcher import pinned_file, receipt, save_receipt
    from bootstrap.stage0_v17_launcher import link
    from bootstrap.stage0_v21_portable_observer import ObserverProfile
    from bootstrap.stage0_v22_runtime_handoff import pipe_projection, source_bundle
    from bootstrap_conformance import Run, digest, executable, input_files, require

    checkout, output = args.checkout.resolve(strict=True), args.output.resolve()
    require(not output.is_relative_to(checkout) and not output.is_relative_to(support),
            "output directory must be outside both checkouts")
    tools_path = args.tool_receipt.resolve(strict=True)
    tools = receipt(tools_path, args.tool_receipt_sha256, "adr016-v17-public-source-command-handoff")
    for name in ("seed", "reader"):
        require(tools["revisions"][name]["revision"] == REVISIONS[name], f"wrong {name} source revision")
    seed = pinned_file(tools_path.with_name("llmlang-stage0"), tools["stage0"]["sha256"])
    reader = pinned_file(tools_path.with_name("reader"), tools["reader"]["sha256"])
    server, rustc, linker, z3 = map(executable, (args.server, args.rustc, args.linker, args.z3))
    pins = {server: args.server_sha256, **{path: tools["tools"]["sha256"][str(path)] for path in (rustc, linker, z3)}}
    for path, pin in pins.items():
        pinned_file(path, pin)

    run = Run(output, output)
    run.environment.update(RUSTC=str(rustc), Z3=str(z3))
    git, readelf = map(Path, ("/usr/bin/git", "/usr/bin/readelf"))
    require(run.command("bound-closure", git, "-C", checkout, "rev-parse", f"{CLOSURE}^{{commit}}").stdout.strip().decode()
            == CLOSURE, "missing pinned v24 closure")
    bundle = source_bundle(run, checkout, git, "bound-v24", SOURCE, TREE, SNAPSHOT)
    manifest = json.loads((bundle / "stage0-bundle.json").read_bytes())
    require(manifest["dependencies"] == [{"path": key, "snapshot_id": value} for key, value in DEPENDENCIES.items()],
            "wrong v24 bundle order or dependencies")
    direct = json.loads((bundle / PACKAGE / "manifest.json").read_bytes())["dependencies"]
    require(direct == {name: json.loads((bundle / name / "package.json").read_bytes())["selection"]["version"]
                       for name in ("builtin", "stdlib")}, "wrong v24 direct dependency selection")
    fingerprint = input_files(bundle)
    expected = source_frame(bundle, require)
    export = (reader, EXPORT[0], bundle, *EXPORT[1:])
    reference = run.command("reader-reference", *export)
    require(reference.stdout == expected and not reference.stderr, "authenticated reader differs from v24 source rows")

    # v22's original publisher imports its dependencies from run.root/source.
    source = run.root / "source"
    (source / seed_suite.PACKAGES).mkdir(parents=True)
    for name in DEPENDENCIES:
        shutil.copytree(bundle / name, source / seed_suite.PACKAGES / name)
    profile = ObserverProfile(SOURCE, TREE, SNAPSHOT, IMPLEMENTATION, ROW_SHA256, ROW_BYTES)
    default = v22.PROFILE
    with patch.object(v22, "PROFILE", profile), patch.object(v22, "PACKAGE", PROFILE):
        body = v22.entry_body(ADMIT)
        snapshot, material, entry = v22.publish(run, support, server, body, v22.hash_body(run, checkout))
    require(v22.PROFILE == default and default.row_bytes == 91_675, "default v22 limit changed")
    authored = output / "authored-bundle"
    seed_suite.write_bundle(authored, material, PROFILE, seed_suite.HOSTED,
                            snapshots=SNAPSHOTS | {PROFILE: snapshot})
    (output / "entry-body.txt").write_text(body, encoding="utf-8")
    compiled = output / "authored.rs"
    run.emit("stage0-authored-admission", seed, authored, compiled)

    # Fixtures are derived from independently selected canonical bytes.
    changed = 8 + len(IMPLEMENTATION)
    fixtures = {
        "empty": b"",
        "truncated": expected[:-1],
        "overflow": expected + b"\0",
        "malformed": b"\xff" * 4 + expected[4:],
        "wrong-body": expected[:changed] + bytes([expected[changed] ^ 1]) + expected[changed + 1:],
    }
    flags = {
        "wrong-mode": ("observe-fields", *ADMIT[1:]),
        "wrong-snapshot": (ADMIT[0], default.snapshot, *ADMIT[2:]),
        "wrong-package": (*ADMIT[:2], "stdlib", *ADMIT[3:]),
        "wrong-implementation": (*ADMIT[:3], default.implementation, *ADMIT[4:]),
        "wrong-contract": (*ADMIT[:4], "0" * 64, *ADMIT[5:]),
        "wrong-signature": (*ADMIT[:5], "0" * 64, *ADMIT[6:]),
        "wrong-dependency": (*ADMIT[:-1], "0" * 64),
        "reordered-dependencies": (*ADMIT[:-3], *reversed(ADMIT[-3:])),
        "missing-dependency": ADMIT[:-1],
    }
    paths = {}
    for name, data in (("canonical", expected), *fixtures.items()):
        paths[name] = output / f"control-{name}.frame"
        paths[name].write_bytes(data)
    results = {}
    for optimization in (0, 3):
        label = f"O{optimization}"
        name = f"full-lowerer-admission-{label}"
        gate = link(run, rustc, linker, compiled, name, optimization)
        accept = (gate, *ADMIT)
        forwarded = pipe_projection(run, f"direct-{label}", (export, accept), ((0, 0),))
        require(forwarded == expected, f"{label}: forwarded row differs from canonical bytes")
        (output / f"forwarded-{label}.frame").write_bytes(forwarded)
        wrong_export = (reader, EXPORT[0], bundle, default.snapshot, *EXPORT[2:])
        rejected = pipe_projection(run, f"upstream-wrong-snapshot-{label}", (wrong_export, accept), ((1, 1),))
        require(not rejected, f"{label}: invalid upstream snapshot emitted bytes")
        for name, argv in flags.items():
            refused = run.command(f"{name}-{label}", gate, *argv, stdin_path=paths["canonical"], exit_status=1)
            require(not (refused.stdout or refused.stderr), f"{label}: wrong pins emitted bytes")
        for name in fixtures:
            refused = run.command(f"{name}-{label}", *accept, stdin_path=paths[name], exit_status=1)
            require(not (refused.stdout or refused.stderr), f"{label}: wrong frame emitted bytes")
        results[label] = {
            "admission": elf_receipt(run, readelf, label, gate),
            "forwarded_sha256": sha256(forwarded).hexdigest(),
            "refusals": [*flags, *fixtures, "upstream-wrong-snapshot"],
        }

    require(input_files(bundle) == fingerprint, "bound v24 bundle changed during proof")
    for path, pin in pins.items():
        pinned_file(path, pin)
    pinned_file(reader, tools["reader"]["sha256"])
    pinned_file(seed, tools["stage0"]["sha256"])
    return save_receipt(run, "v24-full-lowerer-admission.json", {
        "scope": "adr016-v24-bound-full-lowerer-authored-admission",
        "bound_closure": CLOSURE, "source": profile.source_pin, "implementation": IMPLEMENTATION,
        "signature": SIGNATURE, "signature_text": SIGNATURE_TEXT, "contract": CONTRACT,
        "row_bytes": ROW_BYTES, "row_sha256": ROW_SHA256, "body_bytes": BODY_BYTES,
        "overflow_probe_bytes": ROW_BYTES + 1, "ordered_dependencies": list(DEPENDENCIES.items()),
        "authored_package": PROFILE, "authored_snapshot": snapshot, "authored_entry": entry,
        "authored_body_sha256": sha256(body.encode()).hexdigest(), "emitted_rust_sha256": digest(compiled),
        "sha256_source": {"revision": REVISIONS["reader"], "implementation": v22.SHA_IMPL},
        "support_checkout": SUPPORT, "reader_sha256": digest(reader), "stage0_sha256": digest(seed),
        "tool_receipt_sha256": args.tool_receipt_sha256, "host_tools": {str(path): value for path, value in pins.items()},
        "levels": results,
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "support-checkout", "output", "tool-receipt", "server", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("tool-receipt", "server"):
        parser.add_argument(f"--{name}-sha256", required=True)
    try:
        print(prove(parser.parse_args()))
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
