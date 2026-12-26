"""Build independent raw Linux ABI artifacts and replay the immutable real-file oracle."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
import re
import runpy
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "REAL-DESCRIPTOR-LIFECYCLE-01"
PLAN = json.loads((HERE / "criteria.json").read_text())
PINS = {
    "criteria.json": "8232f3751694371b5dd489a46ff639a0c03cbe64105b2ad5b090defd9cffd937",
    "run.py": "b8b7775c2cc4cc5201e22e721f8fe365307ea84b6f0bc1951bacaefaf64ed4df",
    "evidence.json": "08de00cfd19dbdb52e2c236f0a6c2bb8b43d48b2fb974c50ad5f40f23d04cef8",
}
SOURCE = ("contract.c", "syscalls.S", "criteria.json", "run.py")
MATRIX = HERE.parent / "TARGET-SUPPORT-MATRIX-01/matrix.json"
MATRIX_PIN = "5831becb2fbaca5283365fc257d746cc0e802b0dc94000cf4509ed425d4aa28e"
CALLS = {1: "write", 2: "close", 3: "probe"}


def identity(path):
    """Record exact file identity without copying large tools into scratch."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def command(*argv, libdir=None, succeeds=True):
    """Run a bounded tool with no inherited allocator or emulator override."""
    env = {key: value for key, value in os.environ.items() if not key.startswith(("LD_", "QEMU_"))}
    env["LC_ALL"] = "C"
    if libdir is not None:
        env["LD_LIBRARY_PATH"] = str(libdir)
    done = subprocess.run(argv, env=env, capture_output=True, timeout=30)
    if succeeds:
        assert done.returncode == 0, (done.args, done.returncode, done.stderr.decode(errors="replace"))
    return done


def inspect(args, artifact, profile):
    """Check the exact linked architecture, raw ABI and absence of a dynamic loader."""
    header = artifact.read_bytes()[:20]
    assert header[:6] == b"\x7fELF\x02\x01" and struct.unpack_from("<H", header, 16)[0] == 2
    assert struct.unpack_from("<H", header, 18)[0] == profile["elf_machine"]
    elf = command(args.readelf, "-lWd", artifact).stdout.decode()
    assert "INTERP" not in elf and "DYNAMIC" not in elf and "NEEDED" not in elf
    assert not command(args.nm, "--undefined-only", artifact).stdout.strip()
    code = command(args.objdump, "-d", "--no-show-raw-insn", artifact).stdout.decode()
    bodies = dict(re.findall(r"^[0-9a-f]+ <([^>]+)>:\n((?:[^\n]+\n)+)", code, re.MULTILINE))
    for syscall, number in profile["syscalls"].items():
        body = bodies["_start" if syscall == "exit" else f"raw_{syscall}"]
        if profile["instruction"] == "syscall":
            found, = re.findall(r"\bmovl\s+\$([0-9a-fx]+),\s*%eax", body)
            assert re.search(r"\bsyscall\s*$", body, re.MULTILINE)
            if syscall == "openat":
                assert re.search(r"\bmovq\s+%rcx,\s*%r10", body), body
        else:
            found, = re.findall(r"\bmov\s+x8,\s*#([0-9a-fx]+)", body)
            assert re.search(r"\bsvc\s+#(?:0x)?0\s*$", body, re.MULTILINE)
        assert int(found, 0) == number, (syscall, body)
    return {"machine": profile["elf_machine"], "elf_type": "ET_EXEC", "has_interpreter": False,
            "dynamic_dependencies": [], "undefined_symbols": [], "syscalls": profile["syscalls"],
            "instruction": profile["instruction"]}


def build(args, work, profile, level):
    """Compile the common C contract and target-native entry objects."""
    options = (f"--target={profile['target']}", profile["compiler_option"], "-ffreestanding",
               "-fno-builtin", "-fno-stack-protector", "-fno-pie", f"-O{level}")
    core, entry, elf = (work / name for name in ("contract.o", "syscalls.o", "descriptor"))
    command(args.clang, *options, "-std=c17", "-Wall", "-Wextra", "-Werror",
            "-c", HERE / "contract.c", "-o", core, libdir=args.clang_libraries)
    command(args.clang, *options, "-c", HERE / "syscalls.S", "-o", entry, libdir=args.clang_libraries)
    command(args.linker, "-static", "--no-undefined", "-e", "_start", core, entry, "-o", elf)
    return elf, entry


def decode(payload, file_bytes):
    """Read fixed-width raw target bytes and expose the historic comparison vocabulary."""
    result, count, *slots = struct.unpack("<8q", payload)
    assert 1 <= count <= 3 and not any(slots[count * 2:])
    raw = []
    normalized = []
    for offset in range(0, count * 2, 2):
        call, retval = slots[offset:offset + 2]
        call = CALLS[call]
        raw.append({"call": call, "raw_return": retval})
        observed = {"call": call, "error": -min(retval, 0)}
        if call == "write":
            observed["count"] = -1 if retval < 0 else retval
        normalized.append(observed)
    return {"result": result, "syscall_returns": raw, "bytes": file_bytes.hex()}, {
        "result": result, "events": normalized, "bytes": file_bytes.hex()}


def traced_events(trace, path, kind):
    """Inspect native/guest syscall traces for the selected actual open file."""
    selected = None
    trimmed = []
    for line in trace.splitlines():
        m = re.match(r"^(?:\d+\s+)?(openat|write|close|fcntl(?:64)?)\((.*)\)\s+=\s+(-?\d+)(.*)$", line)
        if m is None:
            continue
        syscall, operands, outcome, details = m.groups()
        outcome = int(outcome)
        if syscall == "openat" and str(path) in operands:
            assert selected is None and outcome >= 3 and "AT_FDCWD" in operands, line
            selected = str(outcome)
            trimmed.append(["openat", "opened"])
            continue
        if selected is None or operands.split(",", 1)[0] != selected:
            continue
        if outcome == -1:
            assert "EBADF" in details or "errno=9" in details, line
            outcome = -9
        if syscall.startswith("fcntl"):
            assert "F_GETFD" in operands, line
            syscall = "probe"
        trimmed.append([syscall, outcome])
    models = {"complete": [["openat", "opened"], ["write", 3], ["close", 0], ["probe", -9]],
              "skip-close": [["openat", "opened"], ["write", 3], ["probe", 0], ["close", 0]],
              "invalid-length": [["openat", "opened"], ["probe", 0], ["close", 0]]}
    assert trimmed == models[kind], (trimmed, models[kind], trace)
    return trimmed


def observe(args, profile, binary, work, case, initial, *, skip=False, trace_kind=None):
    """Execute one real file case, optionally with an independent syscall observer."""
    path = work / "actual-file"
    path.write_bytes(initial[case["access"]])
    trace_file = work / "strace.txt"
    emulated = profile["execution"] == "QEMU Linux user"
    if emulated:
        launcher = [args.qemu_aarch64, "-strace"] if trace_kind else [args.qemu_aarch64]
    elif trace_kind:
        launcher = [args.strace, "-qq", "-o", trace_file, "-e", "trace=openat,write,close,fcntl,exit"]
    else:
        launcher = []
    argv = (binary, path, case["access"], case["fd"], str(case["length"]), str(int(skip)))
    wrapped = command(*launcher, *argv, succeeds=False)
    trace = None
    if trace_kind and not emulated and wrapped.returncode != 0 and b"PTRACE" in wrapped.stderr:
        assert b"Operation not permitted" in wrapped.stderr, wrapped.stderr
        trace = {"status": "ptrace-blocked", "observations": []}
        wrapped = command(*argv)
    assert wrapped.returncode == 0, (profile, case, wrapped.returncode, wrapped.stderr)
    raw, normalized = decode(wrapped.stdout, path.read_bytes())
    if trace_kind and trace is None:
        text = wrapped.stderr.decode() if emulated else trace_file.read_text()
        trace = {"status": "observed", "observations": traced_events(text, path, trace_kind)}
    elif trace_kind is None:
        assert not wrapped.stderr, wrapped.stderr
    return raw, normalized, trace


def replay(args, work, oracle, previous):
    """Check normal effects, observed negative controls and incompatible linkage."""
    rows, entries = [], {}
    cohort = oracle["DEFINITION"]["cases"]
    for profile in PLAN["profiles"]:
        target = profile["target"]
        for level in PLAN["levels"]:
            cell = work / f"{target}-O{level}"
            cell.mkdir()
            binary, entry = build(args, cell, profile, level)
            entries[(target, level)] = entry
            observation = inspect(args, binary, profile)
            cases = []
            for case in cohort:
                raw, normalized, _ = observe(args, profile, binary, cell, case, oracle["INITIAL"])
                archived, = [r for r in previous["results"] if r["profile"] == "linux-x86_64"
                             and r["optimization"] == 0 and r["case"] == case["id"]]
                expected = oracle["oracle"](case)
                assert oracle["normalize"]("linux-x86_64", normalized) == expected == archived["expected"]
                assert normalized == archived["raw"], (profile, case, normalized, archived)
                cases.append({"case": case["id"], "raw": raw, "normalized": normalized})
            traced = []
            for kind, case, skip in (("complete", cohort[0], False), ("skip-close", cohort[0], True),
                                      ("invalid-length", cohort[5], False)):
                raw, normalized, trace = observe(args, profile, binary, cell, case, oracle["INITIAL"],
                                                  skip=skip, trace_kind=kind)
                if skip:
                    control, = [r for r in previous["controls"] if r["profile"] == "linux-x86_64"
                                and r["optimization"] == 0 and r["control"] == "skip-close"]
                    assert normalized == control["raw"], (kind, normalized)
                else:
                    baseline, = [item for item in cases if item["case"] == case["id"]]
                    assert raw == baseline["raw"] and normalized == baseline["normalized"]
                traced.append({"kind": kind, "raw": raw, "trace": trace})
            rows.append({"target": target, "level": level, "execution": profile["execution"],
                         "inspection": observation, "artifact": identity(binary), "cases": cases,
                         "external_trace_cases": traced})
    wrong = command(args.linker, "-static", "-m", "elf_x86_64", "-e", "_start",
                    work / "x86_64-linux-gnu-O0/contract.o", entries["aarch64-linux-gnu", 0],
                    "-o", work / "wrong-machine", succeeds=False)
    assert wrong.returncode and b"is incompatible with" in wrong.stderr and not (work / "wrong-machine").exists()
    return {"profiles": rows, "cross_machine_link": {"disposition": "refused", "reason": "is incompatible with"}}


def main():
    """Replay both exact matrix rows in isolated build roots and publish one receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("clang", "clang-libraries", "linker", "readelf", "objdump", "nm", "strace", "qemu-aarch64"):
        parser.add_argument(f"--{name}", required=True, type=lambda value: Path(value).absolute())
    args = parser.parse_args()
    assert all(identity(PRIOR / name)["sha256"] == digest for name, digest in PINS.items())
    assert identity(MATRIX)["sha256"] == MATRIX_PIN
    matrix = {row["id"]: row for row in json.loads(MATRIX.read_text())["profiles"]}
    assert all(profile["matrix_id"] in matrix for profile in PLAN["profiles"])
    oracle = runpy.run_path(str(PRIOR / "run.py"))
    previous = json.loads((PRIOR / "evidence.json").read_text())
    runs = []
    for _ in range(PLAN["distinct_build_roots"]):
        with TemporaryDirectory(prefix="llmlang-descriptor-raw-") as scratch:
            runs.append(replay(args, Path(scratch), oracle, previous))
    assert runs[0] == runs[1], "ELF or semantic evidence differs between independent build roots"
    tools = {}
    for name in ("clang", "linker", "readelf", "objdump", "nm", "strace", "qemu_aarch64"):
        path = getattr(args, name)
        libs = args.clang_libraries if name == "clang" else None
        version = command(path, "--version", libdir=libs).stdout.decode().splitlines()[0]
        tools[name] = identity(path) | {"version": version}
    tools["clang_cpp"] = identity(args.clang_libraries / "libclang-cpp.so.19.1")
    out = {"study": PLAN["id"], "baseline": PLAN["baseline"], "inputs": {name: identity(HERE / name) for name in SOURCE},
           "comparison_inputs": PINS, "matrix_sha256": MATRIX_PIN, "replay_roots": len(runs), "tools": tools,
           "host": {"arch": platform.machine(), "kernel": platform.release(), "python": platform.python_version()}}
    print(json.dumps(out | runs[0], indent=2))


if __name__ == "__main__":
    main()
