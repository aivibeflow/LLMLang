"""Build the scoped compiler through MCP and exercise binary frames on stdin."""

import argparse
from hashlib import sha256
from itertools import product
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

from bootstrap_c11_validator_scope_e2e import loop_cases, storage_cases
from bootstrap_lowering_e2e import LOWERING, LOWERING_SNAPSHOT, READ, READ_SIGNATURE
from bootstrap_scalar_call_projection_e2e import observe
from bootstrap_scalar_e2e import COMPILER, COMPILER_SNAPSHOT, PACKAGES, kernel
from bootstrap_scalar_lsb_e2e import storage_program, write
from bootstrap_scalar_lsc_e2e import call, frame
from bootstrap_scalar_lsl_e2e import loop_program
from bootstrap_scalar_lsx_e2e import constant, program, record
from bootstrap_scalar_lsw_e2e import CAPACITY, advance, array, wide_program
from bootstrap_scalar_own_guard_e2e import project, publish_exact_slice
from bootstrap_scalar_own_read_e2e import guarded_read
from bootstrap_scalar_own_validator_e2e import cases as validator_cases
from bootstrap_spg_framing_e2e import make_byte_observer
from libc_fixtures import export, publish_package
from mcp_e2e import local, server, shutdown_suite_daemons


STDIN_IMPLEMENTATION = "344058cb8ad0070ece7c58457ee9d35299e3da37692769b97b298935de8e6d51"
CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
MIN, MAX = -(1 << 31), (1 << 31) - 1
BOUNDARIES = (MIN, MIN + 1, -7, -2, -1, 0, 1, 2, 9, 20, MAX - 1, MAX)


BORROWED_CONSUMER = b"""
fn main() {
    use std::io::{self, Read};
    let mut args = std::env::args().skip(1);
    let Some(offset) = args.next().and_then(|arg| arg.parse::<i32>().ok()) else {
        std::process::exit(2);
    };
    let mut bytes = Vec::new();
    if args.next().is_some() || io::stdin().take(1286).read_to_end(&mut bytes).is_err()
        || bytes.len() > 1285
    {
        std::process::exit(2);
    }
    match scalar(&bytes, offset) {
        Some(value) => println!("{value}"),
        None => std::process::exit(1),
    }
}
"""


def compile_program(work, level, c, rust, arity, *, borrowed=False):
    c_source = work / "generated.c"
    c_source.write_bytes(c)
    c_binary = work / "generated"
    subprocess.run([
        os.environ.get("CC", "cc"), "-std=c11", "-pedantic-errors", f"-O{level}",
        str(c_source), "-o", str(c_binary),
    ], check=True, timeout=30)

    driver = BORROWED_CONSUMER if borrowed else scalar_consumer(arity)
    rust_source = work / "reference.rs"
    rust_source.write_bytes(rust + driver)
    rust_binary = work / "reference"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-A", "unused-variables", "-A", "unused-mut", "-C", f"opt-level={level}",
        str(rust_source), "-o", str(rust_binary),
    ], check=True, timeout=30)
    return c_binary, rust_binary


def scalar_consumer(arity):
    args = ", ".join(f"args[{index}].parse::<i32>().unwrap()" for index in range(arity))
    return f"""
fn main() {{
    let args: Vec<_> = std::env::args().skip(1).collect();
    match scalar({args}) {{
        Some(value) => println!("{{value}}"),
        None => std::process::exit(1),
    }}
}}
""".encode()



def run(binary, *arguments, data=None):
    result = subprocess.run([binary, *map(str, arguments)], input=data, capture_output=True, timeout=10)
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


def lsl_programs(countdown):
    once = loop_program(
        record("p"), constant(1), record("t", 0), record("t", 1),
        record("n", 2), record("m", 0), record("w", 13),
        record("q", 4), record("x", 7, 13), record("+", 5, 1),
        record("s", 5, 9), record("s", 4, 3), record("e", 6), record("i", 5),
        arity=1,
    )
    # A taken exit bypasses arithmetic that would overflow on the very next record.
    checked_exit = loop_program(
        record("p"), constant(0), record("=", 0, 1), constant(MAX), constant(1),
        record("m", 3), record("w", 10), record("x", 2, 10), record("+", 5, 4),
        record("e", 6), record("i", 5), arity=1,
    )
    guard = loop_program(
        record("t", 1), constant(7), record("b", 0, 5),
        constant(-1), record("r", 3), record("i", 1),
    )

    def triangular(value):
        length = max(value, 0)
        return checked(length * (length + 1) // 2)

    return (
        ("LSL countdown", countdown, 1, triangular, (MIN, -4, 0, 1, 5, 13, 65535, 65536, MAX)),
        ("LSL Bool mutation", once, 1, lambda value: checked(value + 1), BOUNDARIES),
        ("LSL break before overflow", checked_exit, 1, lambda value: MAX if value == 0 else None, BOUNDARIES),
        ("LSL forward guard", guard, 0, lambda: -1, BOUNDARIES),
    )


def byte_programs(storage_controls):
    transfer = storage_program(
        record("p"), record("p", 1), record("a", 3), record("R", 2, 0),
        record("k", 3), record("j", 1), write(2, 0, 5), record("R", 2, 0),
        record("k", 7), record("+", 4, 8), arity=2,
    )
    # The first load must remain 19 after the same byte is overwritten.
    # The second, independent one-byte array must still contain zero.
    copy = storage_program(
        record("p"), record("a"), record("a"), constant(0), record("u", 19),
        write(1, 3, 4), record("R", 1, 3), record("j", 0), write(1, 3, 7),
        record("R", 1, 3), record("R", 2, 3), record("k", 6), record("k", 9),
        record("k", 10), constant(256), record("*", 11, 14), record("+", 15, 12),
        record("+", 16, 13), arity=1,
    )
    read = wide_program(
        record("p"), array(CAPACITY), constant(CAPACITY - 1), record("u", 255),
        write(1, 2, 3), record("R", 1, 0), record("k", 5), arity=1,
    )
    store = wide_program(
        record("p"), array(CAPACITY), record("u", 255), write(1, 0, 2),
        constant(CAPACITY - 1), record("R", 1, 4), record("k", 5), arity=1,
    )
    cursor = wide_program(record("p"), record("p", 1), array(CAPACITY), advance(2, 0, 1), arity=2)
    byte_bounds = (MIN, -1, 0, 1, 3, 4, 255, 256, MAX)
    wide_bounds = (MIN, -1, 0, 1, CAPACITY - 2, CAPACITY - 1, CAPACITY, CAPACITY + 1, MAX)

    def indexed_byte(index):
        return 255 if index == CAPACITY - 1 else 0 if 0 <= index < CAPACITY else None

    def advance_in_bounds(start, count):
        end = start + count
        return end if start >= 0 and count >= 0 and end <= CAPACITY else None

    return (
        ("LSB zero-init and transfer", transfer, 2,
         lambda index, value: value if 0 <= index < 4 and 0 <= value <= 255 else None, byte_bounds),
        ("LSB byte copy and independent arrays", copy, 1,
         lambda value: 19 * 256 + value if 0 <= value <= 255 else None, byte_bounds),
        ("LSW read bounds", read, 1, indexed_byte, wide_bounds),
        ("LSW write bounds", store, 1, indexed_byte, wide_bounds),
        ("LSW cursor bounds", cursor, 2, advance_in_bounds, wide_bounds),
        ("LSW last byte", storage_controls["current v24 wide array fixture"][0], 0, lambda: 225, ()),
        ("LSW full buffer loop", storage_controls["array length cursor and write within loop"][0],
         0, lambda: 225, ()),
    )


def storage_call_program():
    helper = wide_program(
        record("p"), record("p", 1), array(4), record("j", 1), write(2, 0, 3),
        record("R", 2, 0), record("k", 5), record("-", 6, 0), arity=2,
    )
    caller = wide_program(
        record("p"), record("p", 1), array(1), constant(0), record("u", 19), write(2, 3, 4),
        call(first=1), record("R", 2, 3), record("k", 7), constant(256), record("*", 6, 9),
        record("+", 10, 8), arity=2,
    )

    def answer(left, right):
        if 0 <= left <= 255 and 0 <= right < 4:
            return (left - right) * 256 + 19
        return None

    values = (MIN, -1, 0, 1, 2, 3, 4, 42, 255, 256, MAX)
    return ("LSC private arrays and reversed I32 arguments", frame(helper, caller), 2, answer, values)


def borrowed_projection(client, reader):
    selected, pins = publish_exact_slice(
        client, COMPILER_SNAPSHOT, signature_text=READ_SIGNATURE,
        interface="bootstrap_c11_borrowed_fixture.read", validator_uses=1,
    )
    assert pins[0] == READ
    observer = make_byte_observer(client, reader)
    source = Path(selected["package_path"])
    rows = observe(observer, source, "functions") + observe(observer, source, "function_signatures")
    return pins, rows


def check_borrowed(work, level, compiler, baseline, projected):
    assert projected.startswith(b"LSR\x02")
    minimum = program(record("p"), record("p", 1), constant(MIN), guarded_read(0, 1, 2, 0),
                      arity=2, version=b"LSR")
    maximum = program(
        record("p"), record("p", 1), constant(0), record("<", 1, 2),
        record("b", 3, 7), constant(MAX), record("r", 5),
        constant(MAX), guarded_read(0, 1, 7, 0), arity=2, version=b"LSR",
    )
    data_samples = (b"", b"\x00", b"\x00\xff\x80\n", bytes(range(256)), bytes(range(256)) * 5 + b"\xff" * 5)
    c_units = {}
    compared = 0
    for label, wire, fallback in (
        ("LSR projected opcode read", projected, -1),
        ("LSR minimum fallback", minimum, MIN),
        ("LSR guarded maximum fallback", maximum, MAX),
    ):
        c = kernel(compiler, wire)
        assert c == kernel(compiler, wire)
        c_binary, reference = compile_program(work, level, c, kernel(baseline, wire), 1, borrowed=True)
        for data in data_samples:
            offsets = sorted({MIN, -1, 0, 1, len(data) - 1, len(data), len(data) + 1, MAX})
            for offset in offsets:
                want = expected(data[offset] if 0 <= offset < len(data) else fallback)
                assert run(c_binary, offset, data=data) == run(reference, offset, data=data) == want, (
                    label, len(data), offset,
                )
                compared += 1
        for args, data in (((0,), bytes(1286)), ((), b""), ((MAX + 1,), b"")):
            assert run(c_binary, *args, data=data) == run(reference, *args, data=data) == (2, b"", b"")
        directory = os.open(work, os.O_RDONLY)
        try:
            for binary in (c_binary, reference):
                result = subprocess.run([binary, "0"], stdin=directory, capture_output=True, timeout=10)
                assert (result.returncode, result.stdout, result.stderr) == (2, b"", b""), result
        finally:
            os.close(directory)
        c_units[label] = c
    return c_units, compared


def check_rejected_frames(compiler, baseline, refusals):
    for label, wire in refusals:
        try:
            kernel(compiler, wire, status=1)
            kernel(baseline, wire, status=1)
        except AssertionError as error:
            raise AssertionError(label) from error


def generated_digest(sources):
    digest = sha256()
    for c in sources:
        digest.update(len(c).to_bytes(4, "little"))
        digest.update(c)
    return digest.hexdigest()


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


def check_frames(work, level, compiler, baseline, projection):
    unary = program(record("p"), constant(1), record("-", 0, 1), arity=1)
    helper = wide_program(record("p"), record("p", 1), record("-", 0, 1), arity=2)
    caller = wide_program(record("p"), record("p", 1), call(first=1), constant(1), record("+", 2, 3), arity=2)
    lsc = frame(helper, caller)
    forward = frame(helper, wide_program(
        record("p"), record("p", 1), call(second=1), constant(1), record("+", 2, 3), arity=2,
    ))
    zero = frame(wide_program(constant(-1)), wide_program(call()))
    one = frame(wide_program(record("p"), arity=1), wide_program(record("p"), call(), arity=1))
    scalar_programs = (
        ("subtraction", unary, 1, lambda value: checked(value - 1), BOUNDARIES),
        ("reversed call", lsc, 2, reversed_subtract, BOUNDARIES),
        ("forward call", forward, 2, lambda left, right: reversed_subtract(right, left), BOUNDARIES),
        ("zero arguments", zero, 0, lambda: -1, BOUNDARIES),
        ("one argument", one, 1, lambda value: value, BOUNDARIES),
        ("maximum frame", program(*(constant(-1),) * 256, arity=0), 0, lambda: -1, BOUNDARIES),
    )
    programs = validator_cases()
    _, loop_controls = loop_cases(programs)
    loops = lsl_programs(programs["mutable countdown"][0])
    _, storage_controls = storage_cases(programs)
    storage = byte_programs(storage_controls)
    storage_call = storage_call_program()
    generated = {}
    compared = 0
    for label, wire, arity, oracle, values in scalar_programs + loops + storage + (storage_call,):
        c, rust = kernel(compiler, wire), kernel(baseline, wire)
        assert c == kernel(compiler, wire)
        c_binary, rust_binary = compile_program(work, level, c, rust, arity)
        for arguments in product(values, repeat=arity):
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
    unsupported = (
        program(constant(42), version=b"LS1"),
        program(record("t", 1), constant(42)),
    )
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

    rejected_loops = [(label, wire) for label, (wire, valid) in loop_controls.items() if not valid]
    rejected_storage = [(label, wire) for label, (wire, valid) in storage_controls.items() if not valid]
    projected = project(baseline, *projection)
    rejected_borrowed = (
        ("truncated borrowed frame", projected[:-1]),
        ("wrong borrowed arity", projected[:3] + b"\x01" + projected[4:]),
        ("reversed borrowed operands", projected[:-5] + guarded_read(1, 0, 2, 0)),
        ("borrowed fallback kind", projected[:-5] + guarded_read(0, 1, 0, 0)),
        ("forward borrowed offset", projected[:-5] + guarded_read(0, 3, 2, 0)),
        ("borrowed operand padding", projected[:-5] + guarded_read(0, 1, 2, 1)),
        ("borrowed LSC helper", frame(projected, wide_program(call()))),
        ("borrowed LSC caller", frame(zero_helper, projected)),
        ("LSC helper capacity", frame(wide_program(array(0), constant(42)), wide_program(call()))),
        ("LSC U8 argument", frame(helper, wide_program(record("u", 1), record("p"), call(second=1), arity=1))),
    )
    check_rejected_frames(compiler, baseline, rejected_loops + rejected_storage + list(rejected_borrowed))
    borrowed, borrowed_count = check_borrowed(work, level, compiler, baseline, projected)
    generated.update(borrowed)

    check_compiler_io(compiler, lsc, work)
    print(f"O{level}: {compared} scalar/C11/Rust/expected outcomes, {borrowed_count} borrowed outcomes, "
          f"{len(malformed) + len(unsupported)} prior refusals, {len(rejected_loops)} LSL refusals, "
          f"{len(rejected_storage)} storage refusals, {len(rejected_borrowed)} borrow/module refusals", flush=True)
    print(f"O{level}: prior 539 C11 {generated_digest(generated[label] for label, *_ in scalar_programs + loops + storage)}, "
          f"all C11 {generated_digest(generated.values())}", flush=True)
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
                projection = borrowed_projection(client, deps["bootstrap_spg_framing"])
                prior = None
                artifacts = {}
                for level in (0, 3):
                    settings = {"target": "linux-x86_64", "optimize": level == 3}
                    built = client.call("build_package", {"snapshot_id": command["snapshot_id"], **settings})
                    assert not built.get("native_imports"), built
                    baseline = client.call("build_package", {"snapshot_id": COMPILER_SNAPSHOT, **settings})
                    artifacts[level] = built["artifact"]
                    generated = check_frames(work, level, built["artifact"], baseline["artifact"], projection)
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
