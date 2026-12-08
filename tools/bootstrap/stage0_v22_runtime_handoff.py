"""Exercise the exact v22 SPG reader-to-rewriter stdin handoff.

Connect maintained `bundle-fields` stdout to authored `observe-fields` stdin,
then connect the authored gate's stdout to the producer's stdin. Both stream
links carry the canonical eight-field frame unchanged. In the producer, call
`v22_runtime_input::is_request` before the legacy bounded read. Pass its selected
request to `project` with the hash callback and `lower_authenticated_source`;
route the remaining requests through the existing transport.

This proof links one producer per optimization level. Its authored SHA-256
comes from the pinned reader receipt and its LLMLang rewriter comes from a fresh
projection by the hash-pinned Stage 0-produced launcher. Generation linking and
its legacy request suite are exercised by the separate native harness.
"""

import argparse
from contextlib import ExitStack
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap import seed_suite
from bootstrap.native_provider_proof import archive
from bootstrap.stage0_current_entry_diagnostic import BODY_SIGNATURE, CONTRACT, DEPENDENCIES, KERNEL, PROJECT, SYSTEM
from bootstrap.stage0_recursive_entry_gate import export_fields, stage0_target
from bootstrap.stage0_v14_artifacts import SNAPSHOTS, elf_receipt
from bootstrap.stage0_v14_launcher import pinned_file, receipt, save_receipt
from bootstrap.stage0_v17_launcher import link
from bootstrap.stage0_v22_authored_input import PROFILE, OTHER, SHA_IMPL
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, require

REWRITER_REVISION = "c4fcd134c24bfb78ab421ee99313b4bfae37500d"
REWRITER_TREE = "8aaa3463ae61216aff6f4948d3b9c5941eec5dc0"
REWRITER_SNAPSHOT = "47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37"
REWRITER_MAIN = "d96ac9d1c2a6cf8c525d8747241dd1a0ac84ea2a63bccd6877d026688a5ab0bb"
REWRITER_IMPL = "184ee0382ceda231744b3f3fe8e0b4f7876466bf3461b099bec057ba1a61acb9"
REWRITER_SIGNATURE = "aa692fb90f330a226df6c99df76f001d692f21f6b4b58f7cfbd1a3faee5b41f5"
REWRITER_ROW = "f3fe209f3e79c20edfa22745e08af301403fda5a04f33933457d981eece3661b"
REWRITER_RUST = "dfeb31d3c06ec53a7bb17f4077f4928ce874e23100d1f465f77513c104855f02"
PRODUCT_RUST = "8f2e3b70d032529ac2df2b4535dd0fc09a4f307fbb49789cfddcca2f420aae54"
TRANSPORT = Path(__file__).with_name("v22_runtime_input.rs")
PROJECT_ARGS = (PROJECT, PROFILE.implementation, CONTRACT, BODY_SIGNATURE, *DEPENDENCIES)
READER_ARGS = ("observe-fields", PROFILE.snapshot, KERNEL, *PROJECT_ARGS[1:])

# This test main supplies only the adapter and the rewriter's host byte helpers.
PRODUCER_MAIN = b"""
use std::io::Write;
use std::os::unix::ffi::OsStringExt;

fn projector_bytes(input: &[u8]) -> Vec<u8> { input.to_vec() }
fn projector_append(output: &mut Vec<u8>, input: &[u8]) { output.extend_from_slice(input); }

fn main() {
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(OsStringExt::into_vec).collect();
    let result = if v22_runtime_input::is_request(&args) {
        v22_runtime_input::project(&args, std::io::stdin().lock(),
                                   llmlang_native::authenticated_sha256, lower_authenticated_source)
    } else {
        Ok(None)
    };
    let status = match result {
        Ok(Some(bytes)) => if std::io::stdout().lock().write_all(&bytes).is_ok() { 0 } else { 2 },
        Ok(None) => 1,
        Err(_) => 2,
    };
    std::process::exit(status);
}
"""


def source_bundle(run, checkout, git, label, revision, tree, snapshot):
    actual = run.command(f"tree-{label}", git, "-C", checkout, "rev-parse",
                         f"{revision}^{{tree}}").stdout.decode().strip()
    require(actual == tree, f"{label}: unexpected Git tree")
    source = run.root / f"source-{label}"
    source.mkdir()
    archive(run, git, checkout, label, revision, source, (*SYSTEM, seed_suite.PACKAGES / KERNEL))
    bundle = run.root / f"bundle-{label}"
    seed_suite.write_bundle(bundle, source, KERNEL, seed_suite.HOSTED, snapshots=SNAPSHOTS | {KERNEL: snapshot})
    return bundle


def authored_sha_archive(run, rustc, source, level):
    """Expose the exact SHA-256 already emitted for the authored reader."""
    wrapper = run.root / f"authored-hash-O{level}.rs"
    wrapper.write_bytes(source.read_bytes() + f"""
pub fn authenticated_sha256(input: &[u8], output: &mut [u8]) -> bool {{
    llmlang_source_{SHA_IMPL}(input, output)
}}
""".encode())
    library = run.root / f"libauthored_hash_O{level}.rlib"
    run.command(f"link-authored-hash-O{level}", rustc, "--edition=2021", "--target", TARGET,
                "--crate-name", "llmlang_native", "--crate-type", "rlib", "-C", "overflow-checks=yes",
                "-C", f"opt-level={level}", wrapper, "-o", library)
    return library


def pipe_projection(run, label, commands, expected):
    """Connect the executables directly and release output after every stage passes."""
    with ExitStack() as stack:
        children, logs, previous = [], [], subprocess.DEVNULL
        try:
            for index, command in enumerate(commands):
                log = stack.enter_context(tempfile.TemporaryFile())
                child = subprocess.Popen(command, stdin=previous, stdout=subprocess.PIPE, stderr=log,
                                         cwd=run.root, env=run.environment)
                children.append(child)
                logs.append(log)
                if index:
                    previous.close()
                previous = child.stdout
            stdout = children[-1].communicate(timeout=30)[0]
            for child in reversed(children[:-1]):
                child.wait(timeout=30)
            statuses = tuple(child.returncode for child in children)
            require(statuses in expected, f"{label}: pipeline returned {statuses}, expected {expected}")
            require(all(log.tell() == 0 for log in logs), f"{label}: runtime pipeline emitted diagnostics")
            run.commands.append({"name": label, "pipeline": [[str(arg) for arg in argv] for argv in commands],
                                 "statuses": statuses, "stdout_sha256": sha256(stdout).hexdigest()})
            return stdout
        finally:
            for child in reversed(children):
                if child.poll() is None:
                    child.kill()
                child.wait()
                child.stdout.close()


def verify(args):
    checkout, output = args.checkout.resolve(strict=True), args.output.resolve()
    require(not output.is_relative_to(checkout), "test output must be outside the checkout")
    tools_path, entry_path = args.tool_receipt.absolute(), args.authored_receipt.absolute()
    tools = receipt(tools_path, args.tool_receipt_sha256, "adr016-v17-public-source-command-handoff")
    entry = receipt(entry_path, args.authored_receipt_sha256, "adr016-v22-llmlang-authored-field-framing")
    require(entry["source"] == PROFILE.source_pin and tuple(entry["invocation"]) == READER_ARGS
            and entry["maximum_bytes"] == PROFILE.row_bytes and entry["overflow_probe_bytes"] == PROFILE.row_bytes + 1
            and entry["reader_sha256"] == tools["reader"]["sha256"]
            and entry["tool_receipt_sha256"] == args.tool_receipt_sha256, "authored reader inputs differ")
    reader = pinned_file(tools_path.with_name("reader"), entry["reader_sha256"])
    authored = pinned_file(entry_path.with_name("authored.rs"), entry["emitted_rust_sha256"])
    seed = pinned_file(args.stage0.absolute(), args.stage0_sha256)
    rustc, linker, z3 = map(executable, (args.rustc, args.linker, args.z3))
    for tool in (rustc, linker, z3):
        pinned_file(tool, tools["tools"]["sha256"][str(tool)])

    run = Run(output, output)
    run.environment["Z3"] = str(z3)
    git, readelf = (executable(Path(path)) for path in ("/usr/bin/git", "/usr/bin/readelf"))
    bundle = source_bundle(run, checkout, git, "v22", PROFILE.commit, PROFILE.tree, PROFILE.snapshot)
    rewriter_bundle = source_bundle(run, checkout, git, "rewriter", REWRITER_REVISION, REWRITER_TREE, REWRITER_SNAPSHOT)
    rewriter_row, _ = export_fields(run, reader, "rewriter", rewriter_bundle, REWRITER_SNAPSHOT,
                                    REWRITER_IMPL, REWRITER_SIGNATURE, REWRITER_ROW)
    initial_rust, _ = stage0_target(run, seed, rewriter_bundle, "rewriter-source", REWRITER_MAIN)
    initial = link(run, rustc, linker, initial_rust, "rewriter-projector", 0)
    rewriter = run.command("emit-rewriter", initial, PROJECT, REWRITER_IMPL, CONTRACT, REWRITER_SIGNATURE,
                           *DEPENDENCIES, stdin_path=rewriter_row)
    require(not rewriter.stderr and sha256(rewriter.stdout).hexdigest() == REWRITER_RUST, "unexpected LLMLang rewriter Rust")
    (output / TRANSPORT.name).write_bytes(TRANSPORT.read_bytes())
    source = output / "producer.rs"
    source.write_bytes(b"mod v22_runtime_input;\n" + rewriter.stdout + PRODUCER_MAIN)
    export = (reader, "bundle-fields", bundle, PROFILE.snapshot, KERNEL, *PROJECT_ARGS[1:4])
    # Obtain bytes separately after arranging the direct route. They are used
    # solely as a negative-case input and an independent byte measurement.
    canonical = run.command("reference-frame", *export)
    data = canonical.stdout
    require(not canonical.stderr and len(data) == PROFILE.row_bytes and sha256(data).hexdigest() == PROFILE.fields_sha256,
            "canonical reader bytes differ from v22 pin")
    malformed = b"\xff" * 4 + data[4:]
    controls = {
        "empty": (PROJECT_ARGS, b""),
        "truncated": (PROJECT_ARGS, data[:-1]),
        "overflow": (PROJECT_ARGS, data + b"\x00"),
        "malformed": (PROJECT_ARGS, malformed),
        "altered-body": (PROJECT_ARGS, data[:100] + bytes([data[100] ^ 1]) + data[101:]),
        "wrong-mode": (("project-projector", *PROJECT_ARGS[1:]), data),
        "wrong-implementation": ((PROJECT, OTHER.implementation, *PROJECT_ARGS[2:]), data),
        "wrong-contract": ((*PROJECT_ARGS[:2], "0" * 64, *PROJECT_ARGS[3:]), data),
        "wrong-signature": ((*PROJECT_ARGS[:3], "0" * 64, *PROJECT_ARGS[4:]), data),
        "wrong-dependency": ((*PROJECT_ARGS[:-1], "0" * 64), data),
        "reordered-dependencies": ((*PROJECT_ARGS[:-2], *reversed(PROJECT_ARGS[-2:])), data),
        "missing-dependency": (PROJECT_ARGS[:-1], data),
    }
    levels = {}
    for level in (0, 3):
        label = f"O{level}"
        reader_pin = entry["levels"][label]["authored"]
        gate = pinned_file(entry_path.with_name(Path(reader_pin["path"]).name), reader_pin["sha256"])
        library = authored_sha_archive(run, rustc, authored, level)
        producer = link(run, rustc, linker, source, f"producer-{label}", level, library=library)
        stream = ((gate, *READER_ARGS), (producer, *PROJECT_ARGS))
        product = pipe_projection(run, f"live-projection-{label}", (export, *stream), ((0, 0, 0),))
        require(sha256(product).hexdigest() == PRODUCT_RUST, f"{label}: projection differs from pinned Rust")
        (output / f"projected-{label}.rs").write_bytes(product)
        upstream_controls = {
            "wrong-snapshot": ((reader, "bundle-fields", bundle, OTHER.snapshot, *export[4:]), *stream),
            "wrong-gate-pins": (export, (gate, *READER_ARGS[:-2], *reversed(READER_ARGS[-2:])), stream[-1]),
        }
        for name, commands in upstream_controls.items():
            # An early gate refusal can close the pipe while the reader is writing.
            statuses = ((1, 1, 1),) if name == "wrong-snapshot" else ((0, 1, 1), (2, 1, 1))
            refused = pipe_projection(run, f"{name}-{label}", commands, statuses)
            require(not refused, f"{label}: {name} emitted bytes")
        for name, (argv, payload) in controls.items():
            frame = output / f"{name}.frame"
            frame.write_bytes(payload)
            result = run.command(f"{name}-{label}", producer, *argv, stdin_path=frame, exit_status=1)
            require(not (result.stdout or result.stderr), f"{label}: {name} emitted bytes")
        levels[label] = {"authored_reader": reader_pin["sha256"], "hash_archive": digest(library),
                         "producer": elf_receipt(run, readelf, label, producer), "output_sha256": sha256(product).hexdigest(),
                         "controls": [*controls, *upstream_controls]}
    return save_receipt(run, "v22-runtime-handoff.json", {
        "scope": "adr016-v22-runtime-handoff",
        "source": PROFILE.source_pin, "frame_bytes": PROFILE.row_bytes, "frame_sha256": PROFILE.fields_sha256,
        "ordered_dependency_snapshots": DEPENDENCIES, "argv": PROJECT_ARGS,
        "rewriter_source": REWRITER_REVISION, "rewriter_rust_sha256": REWRITER_RUST,
        "stage0_sha256": args.stage0_sha256, "authored_receipt_sha256": args.authored_receipt_sha256,
        "reader_sha256": entry["reader_sha256"], "transport_sha256": digest(TRANSPORT), "levels": levels,
    })


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "tool-receipt", "authored-receipt", "stage0", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    for name in ("tool-receipt", "authored-receipt", "stage0"):
        parser.add_argument(f"--{name}-sha256", required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        raise SystemExit(str(error)) from error
