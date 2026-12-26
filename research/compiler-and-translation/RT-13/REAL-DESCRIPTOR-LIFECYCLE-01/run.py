"""Build and run the real file descriptor lifecycle on native and Wasm targets."""

import argparse
import errno
from hashlib import file_digest
import json
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
DEFINITION = json.loads((HERE / "criteria.json").read_text())
BASELINE = "e21fd5b8690515908a767a659b11231f942bf879"
INITIAL = {"read": b"sealed", "write": b""}


def execute(*args):
    """Run a pinned local subprocess with bounded duration."""
    return subprocess.run(args, capture_output=True, check=True, timeout=30).stdout


def identity(path):
    """Hash exact bytes without copying large tool binaries into scratch."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def build(args, work, level):
    """Build distinct native GCC and direct LLVM Wasm implementations."""
    native = work / f"native-O{level}"
    bitcode = work / f"wasm-O{level}.bc"
    obj = work / f"wasm-O{level}.o"
    wasm = work / f"wasm-O{level}.wasm"
    execute(args.gcc, "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
            f"-ffile-prefix-map={HERE}=fixture", HERE / "native.c", "-o", native)
    execute(args.opt, f"-passes=verify,default<O{level}>,verify", HERE / "wasm.ll", "-o", bitcode)
    execute(args.llc, "-mtriple=wasm32-unknown-unknown", f"-O={level}", "-filetype=obj", bitcode, "-o", obj)
    execute(args.wasm_ld, "--no-entry", "--export=_initialize", "--export=perform", "--export=probe",
            "--export-memory", "--allow-undefined", obj, "-o", wasm)
    with native.open("rb") as native_header:
        header = native_header.read(20)
        assert header[:6] == b"\x7fELF\x02\x01" and header[18:20] == b"\x3e\x00"
    assert wasm.read_bytes()[:8] == b"\x00asm\x01\x00\x00\x00"
    return {"linux-x86_64": native, "wasm32-wasi": wasm}


def oracle(case):
    """Derive the expected outcome from descriptor state, access, and input policy."""
    length = case["length"]
    live = case["fd"] == "present"
    original = INITIAL[case["access"]]
    if not 0 <= length <= 3:
        return {"events": [["probe", "ok"]], "result": 4, "bytes": original.hex()}
    if not live:
        return {"events": [["write", "bad-fd", -1], ["close", "bad-fd"], ["probe", "bad-fd"]],
                "result": 3, "bytes": original.hex()}
    if case["access"] == "read":
        return {"events": [["write", "bad-fd", -1], ["close", "ok"], ["probe", "bad-fd"]],
                "result": 1, "bytes": original.hex()}
    return {"events": [["write", "ok", length], ["close", "ok"], ["probe", "bad-fd"]],
            "result": 0, "bytes": b"abc"[:length].hex()}


def normalize(profile, observation):
    """Map only known target errno values to the shared observation vocabulary."""
    bad_fd = errno.EBADF if profile == "linux-x86_64" else 8
    rows = []
    for event in observation["events"]:
        operation, status = event["call"], event["error"]
        name = {0: "ok", bad_fd: "bad-fd"}.get(status, f"unexpected-{status}")
        rows.append([operation, name] + ([event["count"]] if operation == "write" else []))
    return {"events": rows, "result": observation["result"], "bytes": observation["bytes"]}


def observe(args, work, artifact, profile, case, *, skip=False, missing=False):
    """Execute a case against a fresh real file and observe its resulting bytes."""
    target = work / "real-file"
    target.write_bytes(INITIAL[case["access"]])
    arguments = (target, case["access"], case["fd"], str(case["length"]), str(int(skip)))
    if profile == "wasm32-wasi":
        command = args.node, "--no-warnings", HERE / "wasi.mjs", artifact, *arguments, str(int(missing))
    else:
        command = artifact, *arguments
    row = json.loads(execute(*command))
    row["bytes"] = target.read_bytes().hex()
    target.unlink()
    return row


def main():
    """Replay the predeclared cross-target semantic matrix and negative controls."""
    parse = argparse.ArgumentParser(description=__doc__)
    for name in ("gcc", "opt", "llc", "wasm-ld", "node"):
        parse.add_argument(f"--{name}", type=lambda path: Path(path).absolute(), required=True)
    args = parse.parse_args()
    binaries, results, controls = [], [], []
    with TemporaryDirectory(prefix="llmlang-fd-") as temp:
        work = Path(temp)
        for level in DEFINITION["intents"]:
            for profile, artifact in build(args, work, level).items():
                binaries.append({"profile": profile, "optimization": level, **identity(artifact)})
                for case in DEFINITION["cases"]:
                    observed = observe(args, work, artifact, profile, case)
                    expected = oracle(case)
                    assert normalize(profile, observed) == expected, (profile, level, case, observed, expected)
                    results.append({"profile": profile, "optimization": level, "case": case["id"],
                                    "raw": observed, "expected": expected})
                case = DEFINITION["cases"][0]
                skipped = observe(args, work, artifact, profile, case, skip=True)
                changed = normalize(profile, skipped)
                expected = oracle(case)
                assert changed["result"] == expected["result"] and changed["bytes"] == expected["bytes"]
                assert changed["events"] == [["write", "ok", 3], ["probe", "ok"]], changed
                controls.append({"profile": profile, "optimization": level, "control": "skip-close",
                                 "raw": skipped, "expected": expected})
                if profile == "wasm32-wasi":
                    missing = observe(args, work, artifact, profile, case, missing=True)
                    assert missing == {"error": "LinkError", "events": [], "bytes": ""}, missing
                    controls.append({"profile": profile, "optimization": level,
                                     "control": "missing-import", "raw": missing})
    tools = {name: {"version": execute(getattr(args, name), "--version").decode().splitlines()[0],
                    **identity(getattr(args, name))} for name in ("gcc", "opt", "llc", "wasm_ld", "node")}
    print(json.dumps({
        "id": DEFINITION["study_id"], "baseline": BASELINE,
        "environment": {"host": platform.machine(), "kernel": platform.release(),
                        "python": platform.python_version(), "libc": list(platform.libc_ver())},
        "inputs": {name: identity(HERE / name) for name in ("criteria.json", "native.c", "wasm.ll", "wasi.mjs", "run.py")},
        "tools": tools, "artifacts": binaries, "results": results, "controls": controls,
    }, indent=2))


if __name__ == "__main__":
    main()
