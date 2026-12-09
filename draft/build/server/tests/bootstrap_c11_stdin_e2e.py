"""Build the scoped compiler through MCP and exercise binary frames on stdin."""

import argparse
from hashlib import sha256
from itertools import product
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from bootstrap_lowering_e2e import LOWERING, LOWERING_SNAPSHOT
from bootstrap_scalar_e2e import COMPILER, COMPILER_SNAPSHOT, PACKAGES, kernel
from bootstrap_scalar_lsc_e2e import call, frame
from bootstrap_scalar_lsx_e2e import constant, program, record
from bootstrap_scalar_lsw_e2e import wide_program
from libc_fixtures import export, publish_package
from mcp_e2e import local, server, shutdown_suite_daemons


STDIN_IMPLEMENTATION = "0f30a89e1245f9c24d064b48acc7b76192e2e7eab7834fb9c8714287031f0479"
CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
MIN, MAX = -(1 << 31), (1 << 31) - 1
BOUNDARIES = (MIN, MIN + 1, -7, -2, -1, 0, 1, 2, 9, 20, MAX - 1, MAX)


def compile_program(work, level, c, rust, arity):
    c_source = work / "generated.c"
    c_source.write_bytes(c)
    c_binary = work / "generated"
    subprocess.run([
        os.environ.get("CC", "cc"), "-std=c11", "-pedantic-errors", f"-O{level}",
        str(c_source), "-o", str(c_binary),
    ], check=True, timeout=30)

    args = ", ".join(f"args[{index}].parse::<i32>().unwrap()" for index in range(arity))
    driver = f"""
fn main() {{
    let args: Vec<_> = std::env::args().skip(1).collect();
    match scalar({args}) {{
        Some(value) => println!("{{value}}"),
        None => std::process::exit(1),
    }}
}}
"""
    rust_source = work / "reference.rs"
    rust_source.write_bytes(rust + driver.encode())
    rust_binary = work / "reference"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-A", "unused-variables", "-C", f"opt-level={level}",
        str(rust_source), "-o", str(rust_binary),
    ], check=True, timeout=30)
    return c_binary, rust_binary


def run(binary, *arguments):
    result = subprocess.run([binary, *map(str, arguments)], capture_output=True, timeout=10)
    return result.returncode, result.stdout, result.stderr


def expected(value):
    if value is None:
        return 1, b"", b""
    return 0, f"{value}\n".encode(), b""


def checked(value):
    return value if MIN <= value <= MAX else None


def reversed_subtract(left, right):
    difference = checked(right - left)
    return None if difference is None else checked(difference + 1)


def compiler_package(client, fixture):
    source = f'{{ call("{STDIN_IMPLEMENTATION}", "{CONTRACT}") as I32 }}'
    return publish_package(client.call, "bootstrap_c11_stdin", {"bootstrap_lowering": fixture}, [
        *export("main", "() -> ExitStatus", source),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ])


def check_compiler_io(compiler, admitted, work):
    with open("/dev/full", "wb") as output:
        result = subprocess.run([compiler], input=admitted, stdout=output, stderr=subprocess.PIPE, timeout=10)
        assert (result.returncode, result.stderr) == (2, b""), result
    reader, writer = os.pipe()
    os.close(reader)
    with os.fdopen(writer, "wb") as output:
        result = subprocess.run([compiler], input=admitted, stdout=output, stderr=subprocess.PIPE, timeout=10)
        assert (result.returncode, result.stderr) == (2, b""), result
    directory = os.open(work, os.O_RDONLY)
    try:
        result = subprocess.run([compiler], stdin=directory, capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (2, b"", b""), result
    finally:
        os.close(directory)


def check_frames(work, level, compiler, baseline):
    unary = program(record("p"), constant(1), record("-", 0, 1), arity=1)
    helper = wide_program(record("p"), record("p", 1), record("-", 0, 1), arity=2)
    caller = wide_program(record("p"), record("p", 1), call(first=1), constant(1), record("+", 2, 3), arity=2)
    lsc = frame(helper, caller)
    forward = frame(helper, wide_program(
        record("p"), record("p", 1), call(second=1), constant(1), record("+", 2, 3), arity=2,
    ))
    zero = frame(wide_program(constant(-1)), wide_program(call()))
    one = frame(wide_program(record("p"), arity=1), wide_program(record("p"), call(), arity=1))
    cases = (
        ("subtraction", unary, 1, lambda value: checked(value - 1)),
        ("reversed call", lsc, 2, reversed_subtract),
        ("forward call", forward, 2, lambda left, right: reversed_subtract(right, left)),
        ("zero arguments", zero, 0, lambda: -1),
        ("one argument", one, 1, lambda value: value),
        ("maximum frame", program(*(constant(-1),) * 256, arity=0), 0, lambda: -1),
    )
    generated = {}
    compared = 0
    for label, wire, arity, oracle in cases:
        c, rust = kernel(compiler, wire), kernel(baseline, wire)
        assert c == kernel(compiler, wire)
        c_binary, rust_binary = compile_program(work, level, c, rust, arity)
        for arguments in product(BOUNDARIES, repeat=arity):
            assert run(c_binary, *arguments) == run(rust_binary, *arguments) == expected(oracle(*arguments)), (
                label, arguments,
            )
            compared += 1
        assert run(c_binary, *([0] * (arity + 1))) == (2, b"", b"")
        if arity:
            assert run(c_binary, "2147483648", *([0] * (arity - 1))) == (2, b"", b"")
            assert run(c_binary, "1x", *([0] * (arity - 1))) == (2, b"", b"")
        generated[label] = c

    assert generated["reversed call"] != generated["forward call"]
    zero_helper = wide_program(constant(0))
    unsupported_helper = wide_program(record("u", 5), record("k", 0))
    unsupported_caller = wide_program(call(), record("i", 0), record("m", 1))
    unsupported = (frame(unsupported_helper, wide_program(call())), frame(zero_helper, unsupported_caller))
    for admitted in unsupported:
        assert kernel(baseline, admitted)
        kernel(compiler, admitted, status=1)
    malformed = (
        b"", unary[:-1], unary + bytes(1285), b"LSC\x00", b"LSC\x00\x01" + lsc[5:],
        b"LSC\xff\xff" + lsc[5:], lsc[:-1], frame(unary, caller), frame(helper, unary),
        frame(wide_program(call()), wide_program(call())),
        frame(helper, wide_program(record("p"), call(first=0, second=1), arity=1)),
        frame(zero_helper, wide_program(record("p"), call(first=1), arity=1)),
    )
    for refused in malformed:
        kernel(compiler, refused, status=1)

    check_compiler_io(compiler, lsc, work)
    digest = sha256()
    for c in generated.values():
        digest.update(len(c).to_bytes(4, "little"))
        digest.update(c)
    print(f"O{level}: {compared} C11/Rust/expected outcomes, {len(malformed) + len(unsupported)} refusals, 3 I/O errors, C11 {digest.hexdigest()}",
          flush=True)
    return generated


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("daemon", type=Path)
    parser.add_argument("--compiler-out", type=Path, help="copy both verified compiler executables to this directory")
    args = parser.parse_args()
    daemon = args.daemon.resolve(strict=True)
    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        try:
            with server(daemon, work / "state") as client:
                deps = {name: client.call("import_package", {"path": str(PACKAGES / name)})
                        for name in ("builtin", "syscalls", "stdlib", COMPILER, "bootstrap_spg_framing")}
                assert deps[COMPILER]["snapshot_id"] == COMPILER_SNAPSHOT
                fixture = client.call("import_package", {"path": str(LOWERING)})
                assert fixture["snapshot_id"] == LOWERING_SNAPSHOT
                command = compiler_package(client, fixture)
                prior = None
                artifacts = {}
                for level in (0, 3):
                    settings = {"target": "linux-x86_64", "optimize": level == 3}
                    built = client.call("build_package", {"snapshot_id": command["snapshot_id"], **settings})
                    assert not built.get("native_imports"), built
                    baseline = client.call("build_package", {"snapshot_id": COMPILER_SNAPSHOT, **settings})
                    artifacts[level] = built["artifact"]
                    generated = check_frames(work, level, built["artifact"], baseline["artifact"])
                    if prior is not None:
                        assert prior == generated
                    prior = generated
                if args.compiler_out:
                    args.compiler_out.mkdir(parents=True, exist_ok=True)
                    for level, path in artifacts.items():
                        shutil.copy2(path, args.compiler_out / f"bootstrap-c11-O{level}")
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()
