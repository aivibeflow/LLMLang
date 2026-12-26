"""Compare one real descriptor workload on native and explicit JS-hosted Wasm."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
import re
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent
CASES = {
    "full": (7, 3, False, 3, b"", False),
    "one-byte": (7, 1, False, 3, b"", False),
    "zero": (7, 0, False, 3, b"", False),
    "short-provider": (7, 3, False, 1, b"", False),
    "read-only": (7, 3, True, 3, b"sealed", False),
    "absent-file": (7, 3, False, 3, None, False),
    "unknown-grant": (91, 3, False, 3, b"sealed", False),
    "negative-length": (7, -1, False, 3, b"sealed", False),
    "excess-length": (7, 4, False, 3, b"", False),
    "i64-high-word": (7, (1 << 40) + 2, False, 3, b"", False),
    "skip-close": (7, 3, False, 3, b"", True),
}
TRACE_CASES = ("full", "short-provider", "read-only", "absent-file", "unknown-grant", "i64-high-word", "skip-close")


def sha(path):
    """Bind exact tool, input or generated artifact bytes."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def execute(argv, **kwargs):
    """Use a fixed locale for compilation and isolated, time-bounded effects."""
    return subprocess.run(argv, env=os.environ | {"LC_ALL": "C"}, capture_output=True,
                          text=True, timeout=20, **kwargs)


def oracle(case, *, missing=False):
    """Compute expected effects independently from the source and from host readback."""
    grant, length, read_only, cap, initial, skip = case
    content = None if initial is None else initial.hex()
    if missing:
        return {"link_error": "LinkError", "missing": "llmlang_lease.close", "events": [], "file": content}
    if length not in range(4):
        return {"status": 4, "events": [], "probe": None, "file": content}
    if grant != 7 or initial is None:
        error = -13 if grant != 7 else -2
        return {"status": 8, "events": [["acquire", grant, error]], "probe": None, "file": content}
    data = b"abc"[:length]
    count = min(length, cap)
    accepted = -9 if read_only else count
    events = [["acquire", grant, 31], ["write", length, count, accepted, data.hex()]]
    if not skip:
        events.append(["close", 31, 0])
    if accepted >= 0:
        content = (data[:accepted] + initial[accepted:]).hex()
    return {"status": int(accepted != length), "events": events, "probe": 0 if skip else -9, "file": content}


def trace_reference(case):
    """Define the distinct underlying Linux calls and their observable dispositions."""
    expected = oracle(case)
    events, trace = expected["events"], []
    if not events:
        return trace
    _, _, opened = events[0]
    if opened == -13:
        return trace
    trace.append(["open", 0 if opened == 31 else opened])
    if opened != 31:
        return trace
    write = events[1]
    trace.append(["write", write[2], write[3]])
    if expected["probe"] == 0:
        trace.extend([["probe", 0], ["close", 0]])
    else:
        trace.extend([["close", 0], ["probe", -9]])
    return trace


def disposition(line):
    """Preserve only exact positive count, successful status or named scoped errno."""
    value = line.rsplit(" = ", 1)[1].split()
    if value[0] == "-1":
        return -{"EBADF": 9, "ENOENT": 2, "EACCES": 13}[value[1]]
    return int(value[0].split("<", 1)[0])


def parse_traced_calls(log, fixture):
    """Bind Linux calls to the fixture pathname and the one descriptor acquired in this run."""
    result, fd = [], None
    for line in log.splitlines():
        operation = line.split("(", 1)[0]
        if operation == "openat" and f'"{fixture}"' in line:
            value = disposition(line)
            result.append(["open", min(value, 0)])
            if value >= 0:
                fd = value
        elif operation in ("write", "close") and f"<{fixture}>" in line:
            assert re.search(rf"^\w+\({fd}<", line)
            value = disposition(line)
            if operation == "write":
                count = int(line.rsplit(",", 1)[1].split(")", 1)[0])
                result.append(["write", count, value])
            else:
                result.append(["close", value])
        elif fd is not None and re.search(rf"^(fcntl|fstat|newfstatat|statx)\({fd}(?:<[^>]+>)?,", line):
            if ("F_GETFD" in line or operation == "fstat"
                    or (operation in ("newfstatat", "statx") and ', "",' in line)):
                result.append(["probe", disposition(line)])
    return result


def toolset(args):
    """Identify ordinary compiler, runtime and tracing tools without following multicall aliases."""
    return {name: {"sha256": sha(getattr(args, name)),
                   "version": execute([getattr(args, name), "--version"], check=True).stdout.splitlines()[0]}
            for name in ("gcc", "clang", "wasm_ld", "node", "strace")}


class WasmFields:
    """Read bounded bytes, unsigned section fields and names from the emitted module."""

    def __init__(self, data):
        self.data = data
        self.offset = 0

    def take(self, count):
        """Reject a truncated declared extent."""
        result = self.data[self.offset:self.offset + count]
        assert len(result) == count
        self.offset += count
        return result

    def integer(self):
        """Decode one unsigned 32-bit LEB128 metadata value."""
        value = 0
        for shift in range(0, 35, 7):
            (item,) = self.take(1)
            value |= (item & 127) << shift
            if not item & 128:
                assert value < 1 << 32
                return value
        raise ValueError("oversized Wasm metadata integer")

    def name(self):
        """Read one length-prefixed UTF-8 import or export name."""
        return self.take(self.integer()).decode()


def inspect_wasm(path):
    """Independently constrain the ABI, imports and exports of the actual Wasm bytes."""
    reader = WasmFields(path.read_bytes())
    assert reader.take(8) == b"\x00asm\x01\x00\x00\x00"
    sections = {}
    while reader.offset < len(reader.data):
        (kind,) = reader.take(1)
        data = reader.take(reader.integer())
        if kind:
            assert kind not in sections
            sections[kind] = WasmFields(data)
    assert {1, 2, 3, 5, 7, 10} <= sections.keys() and 8 not in sections
    types, imports, functions, exports = (sections[i] for i in (1, 2, 3, 7))
    values = {0x7F: "i32", 0x7E: "i64"}
    signatures = []
    for _ in range(types.integer()):
        assert types.take(1) == b"\x60"
        signatures.append([[values[code] for code in types.take(types.integer())] for _ in range(2)])
    records = {}
    imported = []
    for _ in range(imports.integer()):
        module, name = imports.name(), imports.name()
        assert module == "llmlang_lease" and imports.take(1) == b"\0" and name not in records
        index = imports.integer()
        imported.append(index)
        records[name] = signatures[index]
    assert records == {"acquire": [["i32"], ["i32"]], "write": [["i32", "i32", "i32"], ["i32"]],
                       "close": [["i32"], ["i32"]]}
    defined = [functions.integer() for _ in range(functions.integer())]
    signature_table = imported + defined
    items = {}
    for _ in range(exports.integer()):
        name = exports.name()
        (kind,) = exports.take(1)
        assert name not in items
        items[name] = (kind, exports.integer())
    assert set(items) == {"memory", "transfer"} and items["memory"] == (2, 0)
    kind, function = items["transfer"]
    assert kind == 0 and function >= len(imported)
    signature = signatures[signature_table[function]]
    assert signature == [["i64", "i32", "i32"], ["i32"]]
    assert all(field.offset == len(field.data) for field in (types, imports, functions, exports))
    return {"import_module": "llmlang_lease", "imports": records, "transfer": signature,
            "exports": sorted(items), "start_section": False}


def build(args, directory, optimization):
    """Lower the identical operation source through native and freestanding Wasm backends."""
    native = directory / "native.elf"
    obj = directory / "operation.o"
    wasm = directory / "guest.wasm"
    common = ["-std=c17", f"-O{optimization}", "-Wall", "-Wextra", "-Werror"]
    execute([args.gcc, *common, HERE / "operation.c", HERE / "native.c", "-o", native], check=True)
    execute([args.clang, "--target=wasm32-unknown-unknown", *common, "-ffreestanding", "-fno-builtin",
             "-c", HERE / "operation.c", "-o", obj], check=True)
    execute([args.wasm_ld, "--no-entry", "--export=transfer", "--export-memory", "--allow-undefined",
             obj, "-o", wasm], check=True)
    elf = native.read_bytes()
    assert elf[:7] == b"\x7fELF\x02\x01\x01" and struct.unpack_from("<H", elf, 18)[0] == 62
    inspect_wasm(wasm)
    return {"native": native, "js": wasm}


def launch(args, name, case, artifact, directory, *, missing=False, traced=False):
    """Record child operations and independently read the post-execution filesystem."""
    grant, signed_length, read_only, cap, initial, skip = case
    directory.mkdir()
    fixture = directory / "effect-probe.data"
    if initial is not None:
        fixture.write_bytes(initial)
    command = [artifact] if name == "native" else [args.node, HERE / "host.mjs", artifact]
    command += [fixture, str(grant), str(signed_length), str(int(read_only)), str(cap), str(int(skip))]
    if missing:
        command.append("omit-close")
    log = directory / "observed.strace"
    if traced:
        command = [args.strace, "-qq", "-yy", "-e", "trace=openat,write,close,fcntl,fstat,newfstatat,statx",
                   "-o", log, *command]
    child = execute(command)
    if traced and child.returncode != 0 and "ptrace" in child.stderr:
        return {"tracing": "unavailable", "diagnostic": child.stderr.splitlines()[0]}
    assert child.returncode == 0 and not child.stderr, (child.returncode, child.stderr, child.stdout)
    observed = json.loads(child.stdout)
    observed["file"] = fixture.read_bytes().hex() if fixture.exists() else None
    assert observed == oracle(case, missing=missing), (name, case, observed, oracle(case, missing=missing))
    if traced:
        underlying = parse_traced_calls(log.read_text(), fixture)
        expected_trace = [] if missing else trace_reference(case)
        assert underlying == expected_trace, (name, case, underlying, expected_trace,
                                                     [line for line in log.read_text().splitlines() if str(fixture) in line])
        observed["native_syscalls"] = underlying
    return observed


def matrix_audit(matrix, inherited):
    """Retain exact historical target classification and the one newly executed row."""
    prior = {row["id"]: row for row in inherited["profiles"]}
    assert set(prior) == {row["id"] for row in matrix["profiles"]} and len(prior) == 11
    rows = []
    for row in matrix["profiles"]:
        key = row["id"]
        if key == "wasm32-js-host":
            source = "new JS-host execution"
            remaining = "Independent host engine/browser deployment and broader resource contracts remain open."
        elif key in ("x86_64-linux-raw", "aarch64-linux-raw"):
            source = "prior exact raw Linux execution, no new raw build"
            remaining = "Shared advanced resource semantics and physical AArch64 corroboration are open."
        elif key == "x86_64-hosted-abi":
            source = "native System V reference executed again"
            remaining = prior[key]["remaining"]
        else:
            source = "no new execution in this study"
            remaining = prior[key]["remaining"]
        rows.append({"id": key, "historical_level": row["level"], "relationship": source, "remaining": remaining})
    return rows


def main():
    """Replay both real effect lanes and negative controls on exact archived target inputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("gcc", "clang", "wasm_ld", "node", "strace", "scratch"):
        parser.add_argument(name, type=lambda path: Path(path).absolute())
    args = parser.parse_args()
    protocol = json.loads((HERE / "protocol.json").read_bytes())
    matrix = RT / "TARGET-SUPPORT-MATRIX-01" / "matrix.json"
    inherited = RT / "REAL-DESCRIPTOR-LINUX-USER-01" / "matrix-audit.json"
    for path in (matrix, inherited):
        raw = subprocess.check_output(["git", "show", f"{protocol['baseline']}:{path.relative_to(ROOT)}"], cwd=ROOT)
        assert path.read_bytes() == raw
    previous = json.loads(inherited.read_bytes())
    assert previous["source_sha256"] == sha(matrix)
    audits = matrix_audit(json.loads(matrix.read_bytes()), previous)
    with TemporaryDirectory(prefix="js-lease-", dir=args.scratch) as temporary:
        base = Path(temporary)
        all_runs = {}
        for level in (0, 2):
            directory = base / f"O{level}"
            directory.mkdir()
            artifacts = build(args, directory, level)
            for lane, artifact in artifacts.items():
                ordinary = {label: launch(args, lane, case, artifact, directory / f"{lane}-{label}")
                            for label, case in CASES.items()}
                traced = {label: launch(args, lane, CASES[label], artifact, directory / f"{lane}-trace-{label}", traced=True)
                          for label in TRACE_CASES}
                artifact_info = {"sha256": sha(artifact), "bytes": artifact.stat().st_size}
                proper, mutant = ordinary["full"], ordinary["skip-close"]
                assert (proper["file"], proper["status"]) == (mutant["file"], mutant["status"])
                assert proper != mutant and proper["probe"] == -9 and mutant["probe"] == 0
                all_runs[f"{lane}-O{level}"] = artifact_info | {
                    "ordinary": ordinary, "traced": traced, "skipped_close_refuted": True,
                }
                if lane == "js":
                    all_runs[f"{lane}-O{level}"]["wasm_abi"] = inspect_wasm(artifact)
                    all_runs[f"{lane}-O{level}"]["missing_import"] = launch(
                        args, lane, CASES["full"], artifact, directory / f"{lane}-missing", missing=True)
                    all_runs[f"{lane}-O{level}"]["missing_import_traced"] = launch(
                        args, lane, CASES["full"], artifact, directory / f"{lane}-missing-trace",
                        missing=True, traced=True)
        for level in (0, 2):
            assert all_runs[f"native-O{level}"]["ordinary"] == all_runs[f"js-O{level}"]["ordinary"]
            assert all_runs[f"native-O{level}"]["traced"] == all_runs[f"js-O{level}"]["traced"]
    print(json.dumps({"id": protocol["id"], "baseline": protocol["baseline"],
                      "inputs_sha256": {str(path.relative_to(ROOT)): sha(path) for path in (
                          matrix, inherited, HERE / "protocol.json", HERE / "operation.c", HERE / "native.c",
                          HERE / "host.mjs", Path(__file__))},
                      "tools": toolset(args), "host": platform.machine(), "python": platform.python_version(),
                      "target_matrix": audits, "runs": all_runs}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
