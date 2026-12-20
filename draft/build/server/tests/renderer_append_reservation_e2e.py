#!/usr/bin/env python3
"""Observe one refused allocation in the exact selected renderer append provider."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import resource
import signal
import subprocess
import sys


TARGET = ["x86_64", "linux"]
RUST_TARGET = "x86_64-unknown-linux-gnu"
RUSTC_HASH = "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed"
RUSTC_VERSION = "rustc 1.85.1 (4eb161250 2025-03-15)"
RENDERER = "fdf7a01c0ebfc89ade78d867b0b9ffbfe17ce8ea8915d6af9b28e7e9a16ef0c9"
APPEND = "9293088e7264fc9ac352b2c2a434e5e315c3ec8c8baec69b9550939b5456e6fc"
APPEND_CONTRACT = "c1a92bcb814947fea9a792e3da58c59f46d457ea22f7cb3419f28fca68a4a08c"
COHORT = "cdaa867f8a40c6f2deb3a5694cc699e6be7b764bcadfe4f89fc6af04816eb306"
STDLIB = "036018458e73a6ed74438e813fa84eae1bc1d6a85712c17b1efa301bb2fcaf28"
BUILTIN = "6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc"
SYSCALLS = "5740ad6ac92ab064dd72a45b9bd62bd767c55bd82beedb8b32e9c6b8eb421afe"
JOINT = "0857dcb3c54e1e7c821e351d8c139ff2127dfe4942f84c61da2f0754646b970a"
ASSEMBLED = "459d5e7cd6b4df37285962135bef7760e49beaab1273371bf10eec844d4fc499"
EXECUTABLE_SOURCE = "bd58af929ebb1735244d690f9d83977a46a56357e520b9b6d04a37b8b799356d"

DRIVER = Path(__file__).resolve().parent / "fixtures/renderer_append_reservation_driver.rs"
CAPTURE_ENV = "LLMLANG_RENDERER_APPEND_CAPTURE"
COMPILER_ENV = "LLMLANG_RENDERER_APPEND_RUSTC"


def digest(value):
    return hashlib.sha256(value).hexdigest()


def describe(path):
    return {"path": str(path), "sha256": digest(path.read_bytes())}


def run(command, check=True):
    return subprocess.run(command, capture_output=True, check=check, timeout=60)


def capture_rustc(directory, rustc, arguments):
    """Preserve ordinary Rust inputs without changing the original rustc invocation."""
    compiler = describe(Path(rustc).resolve())
    assert compiler["sha256"] == RUSTC_HASH
    for argument in arguments:
        source = Path(argument)
        if source.name != "package.rs" or not source.is_file():
            continue
        contents = source.read_bytes()
        if f"llmlang_source_{RENDERER}".encode() not in contents:
            continue
        profile = "o3" if "opt-level=3" in arguments else "o0"
        (directory / f"ordinary-{profile}.rs").write_bytes(contents)
        (directory / f"ordinary-{profile}-rustc.json").write_text(
            json.dumps({"arguments": arguments, "rustc": compiler}) + "\n", encoding="utf-8"
        )
    os.execv(rustc, [rustc, *arguments])


def read_receipt(path):
    label = "guarded_renderer_joint_preflight "
    report, = (
        json.loads(line[len(label):])
        for line in path.read_text(encoding="utf-8").splitlines()
        if line.startswith(label)
    )
    assert report["owner_inputs"] == {
        "version_hash": COHORT,
        "imports": {"stdlib:native_package": STDLIB},
    }
    context = report["ordinary_provider_context"]
    assert context["selected_stdlib"] == {
        "version_hash": STDLIB,
        "imports": {"builtin:native_package": BUILTIN, "syscalls:native_package": SYSCALLS},
    }
    assert report["status"] == "CHECKED_DETACHED_LOWERING_PUBLICATION_REFUSED"
    assert report["implementation_hash"] == RENDERER and report["target"] == TARGET
    assert report["query_hash"] == JOINT and report["assembled_rust_hash"] == ASSEMBLED
    assert report["execution"]["executable_rust_sha256"] == EXECUTABLE_SOURCE
    assert report["execution"]["compiler"] == RUSTC_VERSION
    edge, = (row for row in report["exact_guarded_call_edges"] if row["callee_impl_hash"] == APPEND)
    assert edge["required_contract_hash"] == APPEND_CONTRACT
    assert edge["binding"]["interface"]["name"] == "stdlib.extend_from_slice"
    assert edge["binding"]["interface"]["version_hash"] == STDLIB
    assert context["ordinary_provider_edges"][APPEND] == []
    return report


def prepare_library(capture, work, rustc, level):
    label = f"o{level}"
    captured = capture / f"ordinary-{label}.rs"
    invocation = capture / f"ordinary-{label}-rustc.json"
    metadata = json.loads(invocation.read_text(encoding="utf-8"))
    if isinstance(metadata, dict):
        assert metadata["rustc"]["sha256"] == RUSTC_HASH
        flags = metadata["arguments"]
    else:
        # The original ordinary Rust capture stored the argv list alone.
        flags = metadata
    assert flags[-3] == "-o" and Path(flags[-1]).name == "package.rs"
    common_flags = ["--edition=2021", "--target", RUST_TARGET, "--crate-name", "llmlang_native"]
    profile_flags = ["-C", "overflow-checks=yes", "-C", "target-cpu=x86-64"]
    optimization = ["-C", f"opt-level={level}"] if level else []
    library_flags = [*common_flags, "--crate-type", "rlib", *profile_flags, *optimization]
    executable_flags = [
        *common_flags, "--crate-type", "bin", *profile_flags, "-C", "debuginfo=2", *optimization,
    ]
    contents = captured.read_bytes()
    if flags[:-3] == executable_flags:
        # Authenticate the complete input before removing the append-only private
        # corpus driver. The result must match the separate checked assembly hash.
        assert digest(contents) == EXECUTABLE_SOURCE
        contents, separator, _ = contents.rpartition(b"\nfn main () {")
        assert separator, "missing exact detached corpus root"
    else:
        assert flags[:-3] == library_flags, "unexpected captured Rust flags"
    canonical = json.dumps(contents.decode("utf-8"), ensure_ascii=False, separators=(",", ":"))
    assert digest(canonical.encode("utf-8")) == ASSEMBLED, "changed detached native assembly"
    compiled_source = work / f"package-{label}.rs"
    compiled_source.write_bytes(contents)
    library = work / f"libllmlang_native_{label}.rlib"
    command = [str(rustc), *library_flags, "-o", str(library), str(compiled_source)]
    run(command)
    return library, {
        "captured_source": describe(captured),
        "captured_invocation": describe(invocation),
        "compiled_source": describe(compiled_source),
        "library": describe(library),
        "compile_library": command,
    }


def observe_library(rustc, library, work, level):
    """Link the existing probe to the supplied provider artifact without rebuilding it."""
    executable = work / f"probe-o{level}"
    command = [
        str(rustc), "--edition=2021", "--target", RUST_TARGET,
        "-C", "overflow-checks=yes", "-C", "target-cpu=x86-64", "-C", f"opt-level={level}",
        "--extern", f"llmlang_native={library}", "-o", str(executable), str(DRIVER),
    ]
    run(command)
    cases = {}
    for mode, wanted in (
        ("inactive", (0, "returned: len=35 requests=1 armed=false\n", "")),
        ("empty", (0, "returned: len=32 requests=0 armed=true\n", "")),
        ("deny", (-signal.SIGABRT, "", "memory allocation of 64 bytes failed\n")),
    ):
        child_command = [str(executable), mode]
        result = run(child_command, check=False)
        actual = result.returncode, result.stdout.decode("utf-8"), result.stderr.decode("utf-8")
        assert actual == wanted, (level, mode, actual, wanted)
        cases[mode] = dict(command=child_command, returncode=actual[0], stdout=actual[1], stderr=actual[2])
    return {"compile_driver": command, "executable": describe(executable), "cases": cases}


def observe(rustc, receipt_path, capture, work):
    report = read_receipt(receipt_path)
    assert platform.system() == "Linux" and platform.machine() == "x86_64"
    assert describe(rustc)["sha256"] == RUSTC_HASH
    version = run([str(rustc), "-vV"]).stdout.decode("utf-8").strip()
    assert version.splitlines()[0] == RUSTC_VERSION
    assert f"host: {RUST_TARGET}" in version.splitlines()

    work.mkdir()
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    results = {
        "receipt": describe(receipt_path),
        "owner_inputs": report["owner_inputs"],
        "stdlib_inputs": report["ordinary_provider_context"]["selected_stdlib"],
        "query_hash": JOINT,
        "assembled_native_json_string_sha256": ASSEMBLED,
        "append_impl_hash": APPEND,
        "required_contract_hash": APPEND_CONTRACT,
        "target": TARGET,
        "rustc": {**describe(rustc), "version": version},
        "driver": describe(DRIVER),
        "profiles": {},
    }
    for level in (0, 3):
        library, profile = prepare_library(capture, work, rustc, level)
        results["profiles"][f"O{level}"] = {
            **profile, **observe_library(rustc, library, work, level),
        }
    return results


def main():
    if CAPTURE_ENV in os.environ:
        capture_rustc(Path(os.environ[CAPTURE_ENV]), os.environ[COMPILER_ENV], sys.argv[1:])
        return
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("rustc", "receipt-log", "capture-dir", "work-dir"):
        parser.add_argument(f"--{option}", type=Path, required=True)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the observation requires Python assertions")
    result = observe(args.rustc.resolve(), args.receipt_log.resolve(),
                     args.capture_dir.resolve(), args.work_dir.resolve())
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
