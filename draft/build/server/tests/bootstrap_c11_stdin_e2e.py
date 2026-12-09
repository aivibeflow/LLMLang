"""Build the scoped compiler through MCP and exercise binary frames on stdin."""

import argparse
from hashlib import sha256
from itertools import product
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

from bootstrap_c11_validator_scope_e2e import loop_cases, storage_cases
from bootstrap_lowering_e2e import LOWERING, LOWERING_SNAPSHOT, READ, READ_SIGNATURE, VALIDATOR
from bootstrap_scalar_call_projection_e2e import field_spans, observe
from bootstrap_scalar_e2e import COMPILER, COMPILER_SNAPSHOT, PACKAGES, kernel
from bootstrap_scalar_lsb_e2e import storage_program, write
from bootstrap_scalar_lsc_e2e import call, frame
from bootstrap_scalar_lsl_e2e import loop_program
from bootstrap_scalar_lsx_e2e import constant, program, record
from bootstrap_scalar_lsw_e2e import CAPACITY, advance, array, wide_program
from bootstrap_scalar_own_guard_e2e import project, publish_exact_slice
from bootstrap_scalar_own_read_e2e import guarded_read
from bootstrap_scalar_own_validator_e2e import cases as validator_cases
from bootstrap_scalar_own_validator_e2e import observe_functions, publish_exact_validator
from bootstrap_spg_framing_e2e import make_byte_observer
from libc_fixtures import export, publish_package
from mcp_e2e import local, server, shutdown_suite_daemons


STDIN_IMPLEMENTATION = "f8b530decbecd86712b6282e247dd5937f97d500ced6e5ce126bc6c36173c4c4"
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
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-A", "unused-variables", "-A", "unused-mut", "-A", "dead-code", "-C", f"opt-level={level}",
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


def scalar_profile_programs():
    arithmetic = (
        record("p"), record("p", 1), constant(2),
        record("+", 0, 2), record("-", 3, 1), record("*", 4, 2),
    )

    def answer(left, right):
        increased = checked(left + 2)
        difference = None if increased is None else checked(increased - right)
        return None if difference is None else checked(difference * 2)

    def guarded(flag):
        return program(
            *arithmetic, record("<", 0, 1), record("q", 6), record("b", 7, 11),
            record("i", 0), record("r", 9), record("=", 0, 1), record("b", 11, 15),
            constant(-1), record("r", 13), record("t", flag), record("b", 15, 19),
            record("i", 5), record("r", 17), record("i", 0), arity=2,
        )

    def guarded_answer(left, right, flag):
        value = answer(left, right)
        if value is None:
            return None
        if left < right:
            return left
        if left == right:
            return -1
        return value if flag else left

    return (
        ("LS1 checked arithmetic", program(*arithmetic, arity=2, version=b"LS1"), 2, answer, BOUNDARIES),
        ("LSX Bool and copy with true guard", guarded(1), 2, lambda a, b: guarded_answer(a, b, True), BOUNDARIES),
        ("LSX Bool and copy with false guard", guarded(0), 2, lambda a, b: guarded_answer(a, b, False), BOUNDARIES),
    )


def supplemental_programs(guarded, mutable, copy, fill):
    # The storage profiles inherit control operations. Repeat the same
    # observations through each admitting profile and the LSC caller.
    helper = wide_program(constant(0))
    observations = []
    for tag, samples in (
        (b"LSL", (guarded,)), (b"LSB", (guarded, mutable)),
        (b"LSW", (guarded, mutable, copy)), (b"LSC", (guarded, mutable, copy)),
    ):
        for label, wire, arity, expected_value, _ in samples:
            wire = (tag if tag != b"LSC" else b"LSW") + wire[3:]
            if tag == b"LSC":
                wire = frame(helper, wire)
            observations.append((f"{tag.decode()} replays {label}", wire, arity, expected_value, (-1, 0, 2)))
    observations.append(("LSC full buffer helper", frame(fill, wide_program(call())), 0, lambda: 225, ()))
    return tuple(observations)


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


def source_evidence(client, reader):
    observer = make_byte_observer(client, reader)
    selected, pins = publish_exact_slice(
        client, COMPILER_SNAPSHOT, signature_text=READ_SIGNATURE,
        interface="bootstrap_c11_borrowed_fixture.read", validator_uses=1,
    )
    assert pins[0] == READ
    source = Path(selected["package_path"])
    rows = observe(observer, source, "functions") + observe(observer, source, "function_signatures")
    validator, validator_pins = publish_exact_validator(client, COMPILER_SNAPSHOT)
    assert validator_pins["validate"][0] == VALIDATOR
    row = observe_functions(observer, Path(validator["package_path"]), validator_pins)["validate"]
    return (pins, rows), row[field_spans(row)[1]]


def check_opcode_coverage(source, frames):
    # Match the opcode arms in the pinned validator body. The mode
    # predicates mirror that body's named header flags and LSC arity.
    mode_flags = {
        b"LS1": (), b"LSX": (b"guards",), b"LSL": (b"guards", b"loops"),
        b"LSB": (b"guards", b"loops", b"storage"),
        b"LSW": (b"guards", b"loops", b"storage", b"wide"),
        b"LSR": (b"guards", b"reads"), b"LSC": (b"guards", b"loops", b"storage", b"wide"),
    }
    assert b"let guards = input[2] == b'X' || loops || reads;" in source
    assert b"let loops = input[2] == b'L' || storage;" in source
    assert b"let storage = input[2] == b'B' || wide;" in source
    assert b"let reads = input[2] == b'R';" in source and b"let wide = input[2] == b'W';" in source
    arms = source.split(b"let kind = match opcode {", 1)[1].split(b"if ends_block {", 1)[0]
    groups = re.findall(rb"^ {12}(b'[^']'(?: *\| *b'[^']')*)(?: +if +([a-z_]+)| *=>)", arms, re.M)
    flags = {b"guards", b"loops", b"storage", b"wide", b"reads"}
    opcodes = {op[0]: guard for pattern, guard in groups for op in re.findall(rb"b'(.)'", pattern)}
    assert len(opcodes) == 29 and opcodes[ord("C")] == b"wide", opcodes

    exercised = {tag: set() for tag in mode_flags}
    for wire in frames:
        tag = wire[:3]
        if tag == b"LSC":
            split = 5 + int.from_bytes(wire[3:5], "big")
            exercised[tag].update(wire[9:split:5])
            exercised[tag].update(wire[split + 4::5])
        else:
            exercised[tag].update(wire[4::5])
    for tag, mode in mode_flags.items():
        required = {op for op, guard in opcodes.items() if guard not in flags or guard in mode}
        if tag != b"LSC":
            required.discard(ord("C"))
        missing = bytes(sorted(required - exercised[tag]))
        unexpected = bytes(sorted(exercised[tag] - required))
        assert not missing and not unexpected, (tag, missing, unexpected)
    return " ".join(f"{tag.decode()}={len(ops)}" for tag, ops in exercised.items())


def check_borrowed(work, level, compiler, baseline, projected):
    assert projected.startswith(b"LSR\x02")
    minimum = program(record("p"), record("p", 1), constant(MIN), guarded_read(0, 1, 2, 0),
                      arity=2, version=b"LSR")
    maximum = program(
        record("p"), record("p", 1), constant(0), record("<", 1, 2),
        record("b", 3, 7), constant(MAX), record("r", 5),
        constant(MAX), guarded_read(0, 1, 7, 0), arity=2, version=b"LSR",
    )
    arithmetic = program(
        record("p"), record("p", 1), constant(2), record("+", 1, 2), record("-", 3, 2),
        record("*", 4, 2), constant(0), record("=", 1, 6), record("q", 7), record("t", 1),
        record("b", 8, 13), record("i", 5), record("r", 11), record("b", 9, 16),
        guarded_read(0, 1, 5, 0), record("r", 14), record("i", 5), arity=2, version=b"LSR",
    )

    def checked_borrow(data, offset):
        if checked(offset + 2) is None:
            return None
        fallback = checked(offset * 2)
        if fallback is None or offset == 0:
            return fallback
        return data[offset] if 0 <= offset < len(data) else fallback

    data_samples = (b"", b"\x00", b"\x00\xff\x80\n", bytes(range(256)), bytes(range(256)) * 5 + b"\xff" * 5)
    c_units = {}
    compared = 0
    borrowed_cases = (
        ("LSR projected opcode read", projected, lambda data, i: data[i] if 0 <= i < len(data) else -1),
        ("LSR minimum fallback", minimum, lambda data, i: data[i] if 0 <= i < len(data) else MIN),
        ("LSR guarded maximum fallback", maximum, lambda data, i: data[i] if 0 <= i < len(data) else MAX),
        ("LSR checked arithmetic and copies", arithmetic, checked_borrow),
    )
    for label, wire, answer in borrowed_cases:
        c = kernel(compiler, wire)
        assert c == kernel(compiler, wire)
        c_binary, reference = compile_program(work, level, c, kernel(baseline, wire), 1, borrowed=True)
        for data in data_samples:
            offsets = sorted({MIN, -1, 0, 1, len(data) - 1, len(data), len(data) + 1, MAX})
            for offset in offsets:
                want = expected(answer(data, offset))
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
    return c_units, compared, [wire for _, wire, _ in borrowed_cases]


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


def check_frames(work, level, compiler, baseline, projection, validator_source):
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
    new_scalar = scalar_profile_programs()
    additional = supplemental_programs(
        new_scalar[1], loops[1], storage[1], storage_controls["array length cursor and write within loop"][0],
    )
    previous_cases = scalar_programs + loops + storage + (storage_call,)
    cases = previous_cases + new_scalar + additional
    generated = {}
    compared = 0
    for label, wire, arity, oracle, values in cases:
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
    ls1, lsx, _ = (case[1] for case in new_scalar)
    rejected_scalars = (
        ("LS1 guards", b"LS1" + lsx[3:]),
        ("LS1 truncated instruction", ls1[:-1]),
        ("LSX invalid Bool constant", lsx[:4 + 15 * 5] + record("t", 2) + lsx[4 + 16 * 5:]),
        ("LSX non-Bool copy", lsx[:4 + 7 * 5] + record("q", 0) + lsx[4 + 8 * 5:]),
        ("LSX read after closed guard", lsx[:-5] + record("i", 17)),
    )
    malformed = (
        b"", unary[:-1], unary + bytes(1285), scalar_programs[-1][1] + b"\0",
        b"LSC\x00", b"LSC\x00\x01" + lsc[5:],
        b"LSC\xff\xff" + lsc[5:], lsc[:-1], frame(unary, caller), frame(helper, unary),
        frame(wide_program(call()), wide_program(call())),
        frame(helper, wide_program(record("p"), call(first=0, second=1), arity=1)),
        frame(zero_helper, wide_program(record("p"), call(first=1), arity=1)),
    )
    for refused in malformed:
        kernel(compiler, refused, status=1)
        kernel(baseline, refused, status=1)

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
    check_rejected_frames(compiler, baseline, rejected_loops + rejected_storage + list(rejected_scalars + rejected_borrowed))
    borrowed, borrowed_count, borrowed_frames = check_borrowed(work, level, compiler, baseline, projected)
    generated.update(borrowed)

    coverage = check_opcode_coverage(validator_source, [wire for _, wire, *_ in cases] + borrowed_frames)
    check_compiler_io(compiler, lsc, work)
    check_compiler_io(baseline, lsc, work)
    print(f"O{level}: {compared} scalar/C11/Rust/expected outcomes, {borrowed_count} borrowed outcomes, "
          f"{len(malformed)} framing refusals, {len(rejected_scalars)} scalar refusals, {len(rejected_loops)} LSL refusals, "
          f"{len(rejected_storage)} storage refusals, {len(rejected_borrowed)} borrow/module refusals", flush=True)
    print(f"O{level}: exercised source opcodes {coverage}", flush=True)
    print(f"O{level}: prior 765 C11 {generated_digest([generated[label] for label, *_ in previous_cases] + list(borrowed.values())[:3])}, "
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
                projection, validator_source = source_evidence(client, deps["bootstrap_spg_framing"])
                prior = None
                artifacts = {}
                for level in (0, 3):
                    settings = {"target": "linux-x86_64", "optimize": level == 3}
                    built = client.call("build_package", {"snapshot_id": command["snapshot_id"], **settings})
                    assert not built.get("native_imports"), built
                    baseline = client.call("build_package", {"snapshot_id": COMPILER_SNAPSHOT, **settings})
                    artifacts[level] = built["artifact"]
                    generated = check_frames(work, level, built["artifact"], baseline["artifact"], projection, validator_source)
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
