"""Exercise native RAII and Wasm explicit cleanup against the same effect protocol."""

import argparse
from hashlib import file_digest, sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
SOURCES = ("protocol.json", "native-core.cpp", "native-host.c", "wasm-core.c", "wasm-host.mjs", "check.py")
TOOLS = ("cc", "cxx", "clang", "wasm_ld", "node", "readelf")
PINS = ("draft/adr/052-ownership-and-memory-model.md", "draft/adr/063-structure-cleanup.md",
        "draft/adr/070-scheduling-effect-contracts.md", "draft/adr/076-target-profile-capability-bitset.md",
        "research/compiler-and-translation/RT-13/RT-13-JS-HOST-DESCRIPTOR.md",
        "research/compiler-and-translation/RT-13/RT-13-ORDERED-ROLLBACK-CROSS-BACKEND-2026-11-25.md")


def identity(path):
    """Identify the exact host tools, source inputs and linked artifacts."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def run(args, input=None):
    """Run and capture one bounded ordinary tool or native specimen."""
    return subprocess.run(args, input=input, capture_output=True, text=True,
                          env={**os.environ, "LC_ALL": "C"}, timeout=25)


def normal(args, input=None):
    """Require no lost diagnostics on the preserving tool path."""
    observed = run(args, input)
    assert observed.returncode == 0 and not observed.stderr, (args, observed)
    return observed.stdout


def oracle(case):
    """Use a separate transition table for the allowed body and cleanup dispatch."""
    phase, cleanup_refusals, write_failed, mutant = case
    acquisitions = {1: [], 2: [1]}.get(phase, [1, 2])
    if len(acquisitions) < 2:
        cause = 1
    elif write_failed:
        cause = 2
    else:
        cause = int(phase == 3)
    events = []

    def row(kind, identity, status=0, payload=0):
        events.append([kind, identity, status, payload])

    if phase == 1:
        row(1, 1)
    row(2, 0, int(phase == 1))
    if acquisitions:
        row(3, 1, 1, 41)
        if phase == 2:
            row(1, 2)
        row(2, 0, int(phase == 2))
    if len(acquisitions) == 2:
        row(3, 2, 1, 42)
        row(4, 2, 1 - write_failed, 7)
        if phase == 3:
            row(1, 3)
        if not write_failed:
            row(2, 0, int(phase == 3))
    values = {1: 0, 2: 7}
    skip_outer = len(acquisitions) == 2 and bool(mutant and cleanup_refusals & 2)
    cleanup_order = [owner for owner in reversed(acquisitions) if owner != 1 or not skip_outer]
    released = []
    failed = []
    for owner in cleanup_order:
        success = not (cleanup_refusals & (1 << (owner - 1)))
        (released if success else failed).append(owner)
        row(5, owner, int(success), values[owner])
        if owner == 2 and phase == 4:
            row(1, 4)
    retained = [[owner, 40 + owner, values[owner]] for owner in acquisitions if owner not in released]
    for owner, _, value in retained:
        row(6, owner, 1, value)
    secondary = sum(1 << (owner - 1) for owner in failed)
    return {"input": list(case), "primary": cause, "cleanup": secondary,
            "retained": retained, "events": events, "remaining_after_retry": 0}


def compare(rows, expected):
    """Account for every ordered case including actual retry bytes."""
    assert len(rows) == len(expected) == 80
    for actual, reference in zip(rows, expected, strict=True):
        assert actual == reference, (actual, reference)
    return sha256(json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def native(args, work, level, payload, expected):
    """Compile ordinary RAII and native host, including the missing-release link refusal."""
    host = work / "host.o"
    binary = work / "hosted"
    flags = [f"-O{level}", "-Wall", "-Wextra", "-Werror"]
    host_command = [args.cc, "-std=c17", *flags, "-c", HERE / "native-host.c", "-o", host]
    link_command = [args.cxx, "-std=c++20", *flags, HERE / "native-core.cpp", host, "-o", binary]
    normal(host_command)
    normal(link_command)
    elf = normal([args.readelf, "-hWs", binary])
    assert "Advanced Micro Devices X86-64" in elf
    found = {match for match in re.findall(r"\bFUNC\s+GLOBAL\s+DEFAULT\s+\d+\s+(\w+)$", elf, re.MULTILINE)}
    assert {"run_case", "fixture_cancelled", "fixture_acquire", "fixture_write", "fixture_release"} <= found
    rows = [json.loads(line) for line in normal([binary], payload).splitlines()]
    fingerprint = identity(binary)
    binary.unlink()
    normal([args.cc, "-DOMIT_REQUIRED_RELEASE", *host_command[1:]])
    refuse = run(link_command)
    assert refuse.returncode == 1 and not binary.exists()
    reasons = [line for line in refuse.stderr.splitlines()
               if "undefined reference" in line and "fixture_release" in line]
    assert reasons
    receipt = {"artifact": fingerprint, "trace_sha256": compare(rows, expected), "target": "x86_64-linux",
               "linked_function_symbols": sorted(found & {"run_case", "fixture_cancelled", "fixture_acquire",
                                                         "fixture_write", "fixture_release"}),
               "missing_release": {"phase": "static_link", "returncode": refuse.returncode,
                                   "reasons": [reason.split("undefined reference", 1)[1].strip() for reason in reasons]}}
    return rows, receipt


def wasm(args, work, level, payload, expected):
    """Compile the freestanding Wasm32 core and execute through the named Node host."""
    obj = work / "wasm.o"
    module = work / "probe.wasm"
    normal([args.clang, "--target=wasm32-unknown-unknown", "-std=c17", f"-O{level}", "-Wall", "-Wextra", "-Werror",
            "-ffreestanding", "-fno-builtin", "-c", HERE / "wasm-core.c", "-o", obj])
    normal([args.wasm_ld, "--no-entry", "--export=run_case", "--export-memory", "--allow-undefined", obj, "-o", module])
    inspector, *rows, failure = [json.loads(line) for line in normal([args.node, HERE / "wasm-host.mjs", module],
                                                                    payload).splitlines()]
    assert inspector["required"] == [["fixture", name, "function"]
                                     for name in ("acquire", "cancelled", "release", "write")]
    assert inspector["exports"] == [["memory", "memory"], ["run_case", "function"]]
    assert failure == {"missing_import": "fixture.release", "error": "LinkError", "observed": []}
    fingerprint = identity(module)
    module.unlink()
    receipt = {"artifact": fingerprint, "trace_sha256": compare(rows, expected), "target": "wasm32",
               "module_boundary": inspector, "missing_release": failure}
    return rows, receipt


def main():
    """Build both implementations under two optimization profiles and preserve raw observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--rows", type=Path, required=True)
    for name in TOOLS:
        parser.add_argument(f"--{name.replace('_', '-')}", required=True, type=lambda value: Path(value).absolute())
    args = parser.parse_args()
    root = args.checkout.resolve()
    dependencies = {}
    for path in PINS:
        pinned = subprocess.check_output(["git", "-C", root, "show", PLAN["baseline"] + ":" + path])
        assert pinned == (root / path).read_bytes()
        dependencies[path] = sha256(pinned).hexdigest()
    domain = PLAN["domain"]
    cases = list(product(domain["request_phase"], domain["cleanup_failure_mask"], domain["write_reports_failure"], (0, 1)))
    payload = "".join(" ".join(map(str, case)) + "\n" for case in cases)
    expected = [oracle(case) for case in cases]
    exact = {}
    with TemporaryDirectory(prefix="llmlang-cleanup-portability-") as temporary:
        work = Path(temporary)
        with args.rows.open("w") as stream:
            for level in (0, 2):
                for name, physical in (("native", native), ("wasm", wasm)):
                    rows, record = physical(args, work, level, payload, expected)
                    label = f"{name}-O{level}"
                    exact[label] = record
                    for row in rows:
                        stream.write(json.dumps({"profile": label, **row}, sort_keys=True, separators=(",", ":")) + "\n")
    print(json.dumps({
        "baseline": PLAN["baseline"], "pinned_prior_inputs": dependencies,
        "tools": {key: {"identity": identity(getattr(args, key)),
                        "version": normal([getattr(args, key), "--version"]).splitlines()[0]}
                  for key in TOOLS},
        "environment": {"python": platform.python_version(), "kernel": platform.release(), "machine": platform.machine()},
        "sources": {name: identity(HERE / name) for name in SOURCES},
        "cases_per_profile": len(cases), "raw_observations": identity(args.rows),
        "input_sha256": sha256(payload.encode()).hexdigest(), "profiles": exact,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
