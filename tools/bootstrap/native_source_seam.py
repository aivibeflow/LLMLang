"""Check native source projection from a saved executable without a seed fallback."""

import argparse
from contextlib import contextmanager
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from bootstrap.native_launch_producer import READER_REVISION, READER_SNAPSHOT
from bootstrap.native_launch_proof import verify_producer, verify_reader
from bootstrap.native_package_to_rust import PIN, select_fields, sha256
from bootstrap.native_provider_proof import RECORD_FIXTURE
from bootstrap.native_saved_projector_producer import RECURSIVE_REVISION, RECURSIVE_TREE
from bootstrap.native_source_bundle import KERNEL, RECURSIVE_SNAPSHOT, verify_bundle
from bootstrap.native_validator import EMITTER_DEPENDENCIES, fixture_pins, projection_args
from bootstrap.seed_suite import SNAPSHOTS
from bootstrap_conformance import BootstrapError, digest, executable, input_files, native_artifact, require


RUNTIME_FILES = (
    "/usr/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2",
    "/usr/lib/x86_64-linux-gnu/libc.so.6",
    "/usr/lib/x86_64-linux-gnu/libgcc_s.so.1",
)
GUEST_RUNTIME = (
    "/lib64/ld-linux-x86-64.so.2",
    "/lib/x86_64-linux-gnu/libc.so.6",
    "/lib/x86_64-linux-gnu/libgcc_s.so.1",
)
READER_OPERATIONS = ("package", "snapshot", "resolve", "selected-fields", "bundle-fields")
SOURCE_PINS = ("implementation_pin", "contract_pin", "signature_pin")
EXECUTABLE = "/program"
SILENT = sha256(b"")


@contextmanager
def no_sockets():
    # Linux sock_filter, confined to the x86-64 syscall table. Stdio remains inherited.
    instructions = (
        (0x20, 0, 0, 4),          # seccomp_data.arch
        (0x15, 1, 0, 0xC000003E), # AUDIT_ARCH_X86_64
        (0x06, 0, 0, 0x80000000), # SECCOMP_RET_KILL_PROCESS
        (0x20, 0, 0, 0),          # seccomp_data.nr
        (0x45, 0, 1, 0x40000000), # Reject the x32 syscall table.
        (0x06, 0, 0, 0x80000000),
        (0x15, 1, 0, 41),         # socket
        (0x15, 0, 1, 53),         # socketpair
        (0x06, 0, 0, 0x00050001), # SECCOMP_RET_ERRNO | EPERM
        (0x06, 0, 0, 0x7FFF0000), # SECCOMP_RET_ALLOW
    )
    rules = b"".join(struct.pack("=HBBI", *instruction) for instruction in instructions)
    with tempfile.TemporaryFile() as program:
        program.write(rules)
        program.seek(0)
        yield program.fileno(), sha256(rules)


class IsolatedTransport:
    def __init__(self, bwrap, reader, candidate, *, extra_runtime=()):
        self.bwrap = bwrap
        self.reader = reader
        self.candidate = candidate
        self.extra_runtime = tuple(extra_runtime)
        self.commands = []

    def call(self, stage, path, *args, stdin=b"", status=0):
        require(path in (self.reader, self.candidate), "unexpected producer executable")
        command = [
            str(self.bwrap), "--unshare-pid", "--unshare-ipc", "--unshare-uts", "--die-with-parent",
            "--clearenv", "--setenv", "LC_ALL", "C", "--ro-bind", str(path), EXECUTABLE,
        ]
        for host, guest in (*zip(RUNTIME_FILES, GUEST_RUNTIME, strict=True), *self.extra_runtime):
            command.extend(["--ro-bind", host, guest])
        guest_args = list(map(str, args))
        if path == self.reader:
            require(len(guest_args) >= 2 and guest_args[0] in READER_OPERATIONS, "unexpected reader operation")
            command.extend(["--ro-bind", guest_args[1], "/package"])
            guest_args[1] = "/package"
        with no_sockets() as (fd, filter_hash):
            invocation = [*command, "--seccomp", str(fd), "--remount-ro", "/", EXECUTABLE, *guest_args]
            result = subprocess.run(invocation, input=stdin, capture_output=True, timeout=30, pass_fds=(fd,))
        self.commands.append({
            "name": stage, "executable": native_artifact(path), "argv": [str(path), *map(str, args)],
            "sandbox_argv": invocation, "seccomp_sha256": filter_hash, "exit": result.returncode,
            "stdin_sha256": sha256(stdin),
            "stdout_sha256": sha256(result.stdout), "stderr_sha256": sha256(result.stderr),
        })
        if result.returncode == 1 and not result.stdout and not result.stderr and status == 0:
            raise BootstrapError(f"{stage}: refused input")
        require(result.returncode == status and not result.stderr, f"{stage}: unexpected isolated process result")
        require(status == 0 or not result.stdout, f"{stage}: rejected input emitted output")
        return result.stdout


def verify_candidate(candidate, path):
    receipt = json.loads(path.read_bytes())
    if receipt["scope"] == "native-projected-launch-production":
        launcher, _, _ = verify_producer(path)
        require(launcher == candidate, "candidate is not the tested projected launcher")
        return {"revision": receipt["launch_revision"], "native_builds": receipt["native_builds"],
                "links": receipt["links"]}
    require(receipt["scope"] == "recursive-emitter-projector-production"
            and receipt["revision"] == RECURSIVE_REVISION and receipt["source_tree"] == RECURSIVE_TREE
            and receipt["reader_revision"] == READER_REVISION,
            "unsupported saved executable producer receipt")
    require(all(files == input_files(Path(path)) for path, files in receipt["source_inputs"].items()),
            "recursive projector producer inputs changed")
    saved = receipt["artifacts"]["3"]
    require(native_artifact(candidate) == saved["artifact"] and digest(candidate.with_suffix(".rs")) == saved["source_sha256"],
            "candidate differs from the generated O3 projector")
    upstream_path = Path(receipt["upstream"]["path"])
    require(digest(upstream_path) == receipt["upstream"]["sha256"], "producer upstream receipt differs")
    upstream = json.loads(upstream_path.read_bytes())
    result = upstream["levels"]["O3"]
    require(upstream["reader_snapshot"] == READER_SNAPSHOT
            and upstream["dependencies"] == {dep: SNAPSHOTS[dep] for dep in EMITTER_DEPENDENCIES},
            "recursive projector producer dependency snapshots differ")
    require(result["seed_executables_removed_before_projection"]
            and result["executed_projector_sha256"] == saved["artifact"]["sha256"]
            and all(level["native_seed_sha256"] != saved["artifact"]["sha256"]
                    for level in upstream["levels"].values()),
            "producer did not verify the saved projector")
    require(any(call["argv"][1] == "project-projector" and call["status"] == 0
                and call["executable"]["sha256"] == result["native_seed_sha256"] for call in receipt["calls"]),
            "producer did not record actual O3 seed invocations")
    canonical = result["projections"]["canonical"]
    pins = fixture_pins()["roles"]["emit"]
    require(canonical["stdin_sha256"] == pins["fields_sha256"]
            and canonical["stdout_sha256"] == pins["rust_sha256"] and canonical["result_status"] == 0
            and canonical["argv"] == projection_args(candidate, "emit", {"emit": pins})[1:],
            "recursive projector producer used different source bytes or pins")
    return {"revision": receipt["revision"], "source_tree": receipt["source_tree"], "invocations": receipt["calls"],
            "dependencies": upstream["dependencies"], "kernel_snapshot": upstream["kernel_snapshot"]}


def configured_source(args):
    if args.profile == "own-emitter":
        require(args.package and args.source_snapshot, "own-emitter requires --package and --source-snapshot")
        pins = fixture_pins(args.source_snapshot)["roles"]["emit"]
        return args.package.resolve(strict=True), pins, 12288
    require(args.package is None and args.source_snapshot is None, "record-offset uses its committed fixture")
    return RECORD_FIXTURE / "package", json.loads((RECORD_FIXTURE / "pins.json").read_bytes()), 1284


def bundle_fields(transport, reader, bundle, snapshot, package, pins, limit):
    identity = [pins[key] for key in SOURCE_PINS]
    command = ["bundle-fields", bundle, snapshot, package, *identity]
    fields = transport.call("bundle-fields", reader, *command)
    require(0 < len(fields) <= limit and sha256(fields) == pins["fields_sha256"],
            "authenticated source fields differ from pinned fixture")
    return fields, command


def check_bundle_rejections(transport, reader, command):
    for label, index in (("wrong-bundle-snapshot", 2), ("wrong-bundle-implementation", 4)):
        rejected = command.copy()
        rejected[index] = "0" * 64
        transport.call(label, reader, *rejected, status=1)


def prove(args):
    producer_path = args.producer_receipt.resolve(strict=True)
    reader_path = (args.bundle_receipt or args.reader_receipt).resolve(strict=True)
    receipts = {str(path): digest(path) for path in (producer_path, reader_path)}
    bundle = None
    if args.bundle_receipt:
        require(args.profile == "own-emitter" and not args.package and not args.source_snapshot,
                "the authenticated bundle supplies the own-emitter source and snapshot")
        reader, bundle, provenance = verify_bundle(reader_path)
        require(provenance["kernel_revision"] == RECURSIVE_REVISION
                and provenance["kernel_tree"] == RECURSIVE_TREE
                and provenance["kernel_snapshot"] == RECURSIVE_SNAPSHOT,
                "own-emitter proof requires the published recursive compiler bundle")
    else:
        reader = verify_reader(reader_path)
    candidate = args.candidate.resolve(strict=True)
    artifact = native_artifact(candidate)
    require(PIN.fullmatch(args.candidate_sha256) and artifact["sha256"] == args.candidate_sha256,
            "candidate executable differs from its declared SHA-256")
    require(artifact["sha256"] != digest(reader), "reader and candidate must be distinct")
    producer_calls = verify_candidate(candidate, producer_path)
    bwrap = executable(args.bwrap)
    hashes = {str(path): digest(Path(path)) for path in (bwrap, *RUNTIME_FILES, reader, candidate)}
    require(PIN.fullmatch(args.bwrap_sha256) and hashes[str(bwrap)] == args.bwrap_sha256,
            "bubblewrap executable differs from its declared SHA-256")
    if bundle is None:
        package, pins, limit = configured_source(args)
    else:
        package, pins, limit = bundle, fixture_pins()["roles"]["emit"], 12288
    output = args.output.resolve()
    output.mkdir(mode=0o700)
    transport = IsolatedTransport(bwrap, reader, candidate)
    try:
        if bundle is None:
            fields, selection = select_fields(transport, reader, package, pins["interface"], pins["snapshot_id"],
                                              pins["signature_pin"], pins["fields_sha256"], limit)
            require(all(selection[key] == pins[key] for key in SOURCE_PINS), "reader resolved different source pins")
            package_hashes = selection["package_files"]
        else:
            package_hashes = provenance["source_inputs"][str(bundle)]
            fields, command = bundle_fields(transport, reader, bundle, RECURSIVE_SNAPSHOT, KERNEL, pins, limit)
            check_bundle_rejections(transport, reader, command)
            selection = {
                "package": KERNEL, "bundle": str(bundle), "root_snapshot_id": RECURSIVE_SNAPSHOT,
                "bundle_files": package_hashes, "dependencies": provenance["dependencies"],
                "kernel_revision": provenance["kernel_revision"], "kernel_tree": provenance["kernel_tree"],
                "reader_revision": provenance["reader_revision"], "reader_tree": provenance["reader_tree"],
                "reader_snapshot": provenance["reader_snapshot"],
                **{key: pins[key] for key in SOURCE_PINS},
            }
        if args.profile == "own-emitter":
            projection = projection_args(candidate, "emit", {"emit": pins})[1:]
        else:
            projection = ["project-guard", *(pins[key] for key in SOURCE_PINS)]
        try:
            rust = transport.call("source-project", candidate, *projection, stdin=fields)
        except BootstrapError:
            last = transport.commands[-1]
            refused = (last["name"] == "source-project" and last["exit"] == 1
                       and last["stderr_sha256"] == last["stdout_sha256"] == SILENT)
            require(refused, "source projector did not return a clean refusal")
            require(args.expect_unavailable, "SourceProjectionUnavailable: saved executable refused the exact source")
            scope = "verified-saved-source-projector-unavailable"
        else:
            require(not args.expect_unavailable, "saved executable unexpectedly supports source projection")
            repeated = transport.call("source-project-repeat", candidate, *projection, stdin=fields)
            require(rust == repeated, "isolated source projection is not repeatable")
            if args.profile == "record-offset":
                require(sha256(rust) == pins["lsx_sha256"], "isolated LSX differs from fixture")
                rust = transport.call("emit-rust", candidate, stdin=rust)
            require(sha256(rust) == pins["rust_sha256"], "isolated Rust bytes differ from fixture")
            changed = projection.copy()
            changed[-1] = "0" * 64
            transport.call("wrong-projection-pin", candidate, *changed, stdin=fields, status=1)
            scope = "isolated-saved-source-projector-proof"
        require(hashes == {path: digest(Path(path)) for path in hashes}, "execution input changed")
        require(receipts == {path: digest(Path(path)) for path in receipts}, "source provenance receipt changed")
        require(package_hashes == input_files(package), "canonical package or bundle changed")
        evidence = {
            "scope": scope, "profile": args.profile, "selection": selection, "pins": pins,
            "host_files": hashes, "receipts": receipts, "artifact_production_before_isolation": producer_calls,
            "commands": transport.commands,
        }
        name = "unavailable.json" if args.expect_unavailable else "evidence.json"
        if not args.expect_unavailable:
            (output / "projected.rs").write_bytes(rust)
        (output / name).write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        return scope, output / name
    finally:
        (output / "invocations.json").write_text(json.dumps(transport.commands, indent=2) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=("record-offset", "own-emitter"), required=True)
    for name in ("candidate", "producer-receipt", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    reader = parser.add_mutually_exclusive_group(required=True)
    reader.add_argument("--reader-receipt", type=Path)
    reader.add_argument("--bundle-receipt", type=Path)
    parser.add_argument("--package", type=Path)
    parser.add_argument("--source-snapshot")
    parser.add_argument("--candidate-sha256", required=True)
    parser.add_argument("--bwrap", type=Path, default=Path("/usr/bin/bwrap"))
    parser.add_argument("--bwrap-sha256", required=True)
    parser.add_argument("--expect-unavailable", action="store_true")
    try:
        scope, path = prove(parser.parse_args())
    except (BootstrapError, OSError, KeyError, ValueError, subprocess.TimeoutExpired) as exc:
        print(exc, file=sys.stderr)
        return 1
    print(f"{scope}. Evidence: {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
