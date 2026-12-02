"""Build and run the draft native packages through an independent MCP client."""

import argparse
import os
from pathlib import Path
import re
import resource
import runpy
import shutil
import signal
import subprocess
import sys
import tempfile

import json

from mcp_e2e import apply_request, local, read_object, scope, server
from mcp_upgrade_e2e import snapshot_id
from libc_packages import export, publish_package
import run_timing
from atomic_target import check_atomics
from host_threads_target import check_host_threads
from syscall_file_abi_target import check_syscall_file_abi

DRAFT = Path(__file__).resolve().parents[3]
EXAMPLES = DRAFT / "examples"
PACKAGES = DRAFT / "packages"
LINUX_CONSTANTS = PACKAGES / "linux.syscalls.constants"
NATIVE_EXPORT = re.compile(r"pub unsafe fn llmlang_syscall_(\w+)__[0-9a-f]{64}\s*\(")
FILE_LIMIT = 4096
CLI_CASES = (
    DRAFT.parent / "research/language-design/PROTOTYPES/CLI-WORKLOADS-01/run.py"
)


def read_package(path):
    return {file.relative_to(path).as_posix(): file.read_bytes()
            for file in sorted(path.rglob("*")) if file.is_file()}


def selected_exports(files):
    version = json.loads(files["package.json"])["selection"]["version"]
    version_row, = (row for row in json.loads(files["versions.json"]) if row["version"] == version)
    names = {row["interfaceHash"]: row["name"] for row in json.loads(files["interfaces.json"])}
    rows = [row for row in json.loads(files["bindings.json"])
            if row["versionHash"] == version_row["versionHash"]]
    return {names[row["interfaceHash"]]: row["implHash"]
            for target in (("", ""), ("x86_64", ""), ("", "linux"), ("x86_64", "linux"))
            for row in rows if (row["arch"], row["os"]) == target}


def execute(artifact, *arguments, data=b"", errno=None, stdout=subprocess.PIPE, preexec_fn=None):
    result = subprocess.run(
        [artifact, *arguments], input=data, stdout=stdout, stderr=subprocess.PIPE,
        preexec_fn=preexec_fn, timeout=10,
    )
    expected = b"" if errno is None else f"Error: Kernel(Errno({errno}))\n".encode()
    assert result.stderr == expected, result
    return result.returncode, result.stdout


def limit_file_size():
    signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
    resource.setrlimit(resource.RLIMIT_FSIZE, (FILE_LIMIT, FILE_LIMIT))


def check_calculator(artifact):
    corpus = runpy.run_path(str(CLI_CASES))
    cases = [case for case in corpus["CASES"] if case.program == "calculator"]
    cases.extend([
        corpus["calculation"]("calculator-buffer-boundary", b" " * 4094 + b"12 + 30\n", b"42\n"),
        corpus["calculation"]("calculator-first-record", b"20 / 4\n1 / 0\n", b"5\n"),
        corpus["calculation"]("calculator-split-expression", b"1 +\n2\n", stderr=b"invalid input\n"),
    ])
    for case in cases:
        result = corpus["run_case"]([artifact], case)
        assert (result.returncode, result.stdout, result.stderr) == (
            0 if case.success else 1, case.stdout, case.stderr,
        ), (case.identifier, result)
    with open("/dev/full", "wb") as full:
        assert execute(artifact, data=b"1 + 2\n", stdout=full) == (1, None)


def check_balance_transfer(artifact):
    maximum = 2**64 - 1
    cases = [
        ((100, 50, 30), 0, "committed", (70, 80, 1)),
        ((30, 50, 30), 0, "committed", (0, 80, 1)),
        ((20, 50, 30), 1, "insufficient funds", (20, 50, 0)),
        ((100, maximum, 1), 1, "balance overflow", (100, maximum, 0)),
        ((0, maximum, 1), 1, "insufficient funds", (0, maximum, 0)),
        ((maximum, 1, 1), 0, "committed", (maximum - 1, 2, 1)),
        (("00100", 50, "030"), 0, "committed", (70, 80, 1)),
    ]
    for arguments, status, outcome, (source, destination, count) in cases:
        expected = f"{outcome} {source} {destination} {count}\n".encode()
        assert execute(artifact, *map(str, arguments)) == (status, expected), arguments
        assert source + destination == int(arguments[0]) + int(arguments[1]), arguments

    for arguments in (("100", "50", "0"), ("-1", "50", "1"),
                      ("100", str(maximum + 1), "1"), ("100", "50"),
                      ("100", "50", "30", "1"), ("", "50", "1")):
        result = subprocess.run([artifact, *arguments], capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (
            2, b"", b"invalid input\n",
        ), arguments
    with open("/dev/full", "wb") as full:
        assert execute(artifact, "100", "50", "30", stdout=full) == (2, None)


def check_managed_balance_transfer(executable, root, python):
    example = EXAMPLES / "0010-balance-transfer"
    fixture = runpy.run_path(str(example / "managed.py"))
    with server(executable, root / "managed-balance-author", python) as author:
        committed, result_revision = fixture["publish"](author.call)
    with server(executable, root / "managed-balance-guarded-refusal", python) as author:
        rejected_scope, ids = fixture["author"](author.call, inject_guarded_failure=True)
        with run_timing.step("scenario", "managed-balance/guarded-proof-refusal"):
            rejected = author.call("verify_workspace", rejected_scope)
            assert rejected["report"]["report"]["status"] == "REJECTED", rejected
            failures = rejected["failures"]
            assert len(failures) == 2, failures
            for failure in failures:
                row = failure["evidence"]
                assert failure["kind"] == "managed-publication-rejected" and row["phase"] == "publication", failure
                assert row["implementation_hash"] == ids["transfer_guarded"], row
                assert row["contract_hash"] == ids["guarded_domain"], row
                assert row["struct_impl_hash"] == ids["guarded_ledger"], row
                amount = row["arguments"]["amount"]
                assert 1 <= amount <= 100 and row["before"]["journal.entries"] == 0, row
                assert row["after"] == {"source.balance": 100 - amount, "destination.balance": 50 + amount,
                                        "journal.entries": 1, "journal.debit": amount, "journal.credit": 0}, row
            failed_commit = author.call("commit_workspace", rejected_scope, succeeds=False)
            assert failed_commit["code"] == "VerificationFailed", failed_commit
            assert failed_commit["verification"]["failures"] == failures, failed_commit

    package = Path(committed["package_path"])
    original = read_package(package)
    probe = root / "managed-journal.c"
    probe.write_text('''
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>

int main(void)
{
    struct TRANSFER_RESULT committed = llmlang_c_managed_transfer(100, 50, 30, false);
    assert(committed.llmlang_field_status == 0);
    assert(committed.llmlang_field_source == 70 && committed.llmlang_field_destination == 80);
    assert(committed.llmlang_field_entries == 1);
    assert(committed.llmlang_field_debit == 30 && committed.llmlang_field_credit == 30);

    struct TRANSFER_RESULT refused = llmlang_c_managed_transfer(100, 50, 30, true);
    assert(refused.llmlang_field_status == 4);
    assert(refused.llmlang_field_source == 100 && refused.llmlang_field_destination == 50);
    assert(refused.llmlang_field_entries == 0);
    assert(refused.llmlang_field_debit == 0 && refused.llmlang_field_credit == 0);

    for (int64_t amount = 1; amount <= 100; ++amount)
        assert(llmlang_c_managed_transfer_guarded(amount));
    assert(!llmlang_c_managed_transfer_guarded(INT64_MIN));
    assert(!llmlang_c_managed_transfer_guarded(0));
    assert(!llmlang_c_managed_transfer_guarded(101));
    assert(!llmlang_c_managed_transfer_guarded(INT64_MAX));
}
''', encoding="utf-8")
    with server(executable, root / "managed-balance-builder", python) as builder:
        imported = builder.call("import_package", {"path": str(package)})
        assert imported["snapshot_id"] == committed["snapshot_id"]
        for optimize in (False, True):
            level = 3 if optimize else 0
            with run_timing.step("scenario", f"managed-balance/build O{level}"):
                build = builder.call("build_package", {
                    "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
                    "artifact_kind": "c_shared", "optimize": optimize,
                })
            assert build["exports"] == {
                "managed_balance_transfer.transfer": "llmlang_c_managed_transfer",
                "managed_balance_transfer.transfer_guarded": "llmlang_c_managed_transfer_guarded",
            }
            compile_args = [
                "cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                "-include", build["header"], f"-DTRANSFER_RESULT=llmlang_record_{result_revision}",
            ]
            cli = root / "managed-transfer"
            journal_check = root / "managed-journal"
            for source, binary in ((example / "managed_cli.c", cli), (probe, journal_check)):
                with run_timing.step("compiler", f"managed-balance/{source.name} O{level}"):
                    subprocess.run([*compile_args, source, build["artifact"], "-o", binary],
                                   check=True, timeout=30)
            run_timing.scenario(check_balance_transfer, cli)
            with run_timing.step("scenario", f"managed-balance/journal-rollback-and-guarded O{level}"):
                assert execute(journal_check) == (0, b"")
    assert read_package(package) == original


def check_executable(artifact, debug, freestanding):
    assert debug.is_file() and debug.parent == artifact.parent
    sections = subprocess.check_output(["readelf", "-SW", artifact], text=True)
    assert ".debug_info" not in sections and ".symtab" not in sections, sections
    debug_sections = subprocess.check_output(
        ["readelf", "-SW", debug], stderr=subprocess.PIPE, text=True,
    )
    assert ".debug_info" in debug_sections and ".symtab" in debug_sections, debug_sections
    link = subprocess.check_output(["readelf", "-p", ".gnu_debuglink", artifact])
    assert os.fsencode(debug.name) in link, link
    if freestanding:
        headers = subprocess.check_output(["readelf", "-lW", artifact], text=True)
        assert "INTERP" not in headers and "DYNAMIC" not in headers, headers
        symbols = subprocess.check_output(["readelf", "-sW", debug], text=True)
        assert re.search(r"\b_start$", symbols, re.M) and "lang_start_internal" not in symbols


STDLIB_SOURCE_EXPORTS = {"stdlib.is_ascii_digit", "stdlib.is_empty", "stdlib.ok", "stdlib.and_then"}


def check_library_cases(artifact, body, directory, name):
    harness = Path(directory, f"{name}.rs")
    harness.write_text("fn main() {\n" + body + "}\n")
    program = Path(directory, name)
    subprocess.run(
        [os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--crate-name", name.replace("-", "_"),
         "--extern", f"llmlang_native={artifact}", "-o", program, harness],
        check=True, timeout=30,
    )
    assert execute(program) == (0, b"")


def check_builtin(artifact, exports, directory):
    assert {
        "builtin.write", "builtin.syscall", "builtin.errno_message", "builtin.cstring_from_bytes",
        "builtin.trap", "builtin.sockaddr_in_loopback", "builtin.sockaddr_in_size",
    } <= exports.keys(), exports
    formats = (
        ("f16", "F16", "u16", 0x7e00), ("e4m3fn", "F8E4M3FN", "u8", 0x7f),
        ("e5m2", "F8E5M2", "u8", 0x7e),
    )
    conversions = ""
    for suffix, kind, bits, canonical_nan in formats:
        widen = exports[f"builtin.from_{suffix}_f80"]
        narrow = exports[f"builtin.to_{suffix}_f80"]
        conversions += f"""
    for bits in 0..={bits}::MAX {{
        let input = llmlang_native::{kind}::from_bits(bits);
        let output = llmlang_native::{narrow}(llmlang_native::{widen}(input));
        let expected = if input.to_f64().is_nan() {{ {canonical_nan} }} else {{ bits }};
        assert_eq!(output.to_bits(), expected);
    }}
"""
    for suffix, kind in [("f32", "f32"), ("f64", "f64")]:
        widen = exports[f"builtin.from_{suffix}_f80"]
        narrow = exports[f"builtin.to_{suffix}_f80"]
        conversions += f"""
    for input in [0.0, -0.0, {kind}::from_bits(1), {kind}::MIN_POSITIVE,
                  {kind}::MAX, {kind}::INFINITY, {kind}::NEG_INFINITY] {{
        assert_eq!(llmlang_native::{narrow}(llmlang_native::{widen}(input)).to_bits(), input.to_bits());
    }}
"""
    output = Path(directory, "utf8-output")
    harness = Path(directory, "builtin-test.rs")
    harness.write_text(
        "use std::{fs::File, os::fd::AsRawFd};\n"
        "fn main() {\n"
        "    let output = File::create(std::env::args_os().nth(1).unwrap()).unwrap();\n"
        f"    use llmlang_native::{exports['builtin.write']} as write;\n"
        f"    use llmlang_native::{exports['builtin.syscall']} as syscall;\n"
        '    assert_eq!(write(output.as_raw_fd(), "Привет!\\n"), Ok(()));\n'
        '    assert_eq!(write(-1, "error"), Err(9));\n'
        "    assert_eq!(unsafe { syscall(39, 0, 0, 0, 0, 0, 0) }, std::process::id() as isize);\n"
        "    assert_eq!(unsafe { syscall(15, 0, 0, 0, 0, 0, 0) }, -38);\n"
        + conversions + "}\n",
        encoding="utf-8",
    )
    program = Path(directory, "builtin-test")
    subprocess.run(
        [os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--crate-name", "builtin_test",
         "--extern", f"llmlang_native={artifact}", "-o", program, harness],
        check=True, timeout=30,
    )
    assert execute(program, output) == (0, b"")
    assert output.read_bytes() == "Привет!\n".encode()


def check_stdlib_source(artifact, exports, directory):
    assert STDLIB_SOURCE_EXPORTS <= exports.keys()
    collection_cases = f"""
    use llmlang_native::{exports['stdlib.is_ascii_digit']} as is_ascii_digit;
    use llmlang_native::{exports['stdlib.is_empty']} as is_empty;
    use llmlang_native::{exports['stdlib.ok']} as ok;
    use llmlang_native::{exports['stdlib.and_then']} as and_then;
    for value in 0..=u8::MAX {{
        assert_eq!(is_ascii_digit(value), value.is_ascii_digit());
    }}
    assert!(is_empty(&[] as &[u8]));
    assert!(!is_empty(&[0]));
    assert_eq!(ok(Ok::<_, String>(1)), Some(1));
    assert_eq!(ok(Err::<u8, _>(String::from("error"))), None);
    let item = String::from("owned");
    assert_eq!(and_then(Some(()), move |()| Some(item)), Some(String::from("owned")));
    assert_eq!(and_then(None::<u8>, |_| -> Option<u8> {{ panic!("unexpected callback") }}), None);
"""
    check_library_cases(artifact, collection_cases, directory, "stdlib-source")


def check_libm(client, directory, qemu=None):
    package = PACKAGES / "libm"
    original = read_package(package)
    primitives = client.call("import_package", {"path": str(PACKAGES / "builtin")})
    imported = client.call("import_package", {"path": str(package)})
    built = client.call("build_package", {
        "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64", "optimize": True,
    })
    operations = {"abs", "ceil", "copysign", "floor", "round_ties_even", "sqrt", "trunc"}
    names = operations | {
        f"{name}_{suffix}" for name in operations for suffix in ("f32", "f16", "e4m3fn", "e5m2", "f80")
    }
    aliases = {f"{name}_f64": name for name in operations}
    aliases.update({
        "fabs": "abs", "fabsf": "abs_f32", "ceilf": "ceil_f32", "copysignf": "copysign_f32",
        "floorf": "floor_f32", "roundeven": "round_ties_even", "roundevenf": "round_ties_even_f32",
        "sqrtf": "sqrt_f32", "truncf": "trunc_f32",
    })
    c_names = {"abs": "fabs", "round_ties_even": "roundeven"}
    aliases.update({f"{c_names.get(name, name)}f16": f"{name}_f16" for name in operations})
    aliases.update({f"{c_names.get(name, name)}l": f"{name}_f80" for name in operations})
    classification = {f"is_{predicate}_{kind}" for predicate in ("finite", "nan")
                      for kind in ("f32", "f64")}
    conversions = {f"{direction}_f32_{kind}" for direction in ("from", "to")
                   for kind in ("f16", "e4m3fn", "e5m2")}
    names.update(classification | conversions)
    exports = built["exports"]
    simd = {f"simd_{operation}_{shape}" for shape in ("u8x16", "i16x8", "i32x4")
            for operation in ("splat", "load", "store", "add_wrap")}
    simd.update(("simd_add_sat_u8x16", "simd_add_sat_i16x8", "simd_shuffle_i32x4", "simd_extrq_u64"))
    simd.update(("simd_crc32c_u32", "simd_mul_wrap_i32x4", "simd_pshufb_u8x16",
                 "simd_shufps_bits_i32x4", "simd_haddpd_bits_i32x4"))
    assert set(exports) == {f"libm.{name}" for name in names | aliases.keys() | simd}, exports
    implementations = selected_exports(original)
    for alias, operation in aliases.items():
        assert implementations[f"libm.{alias}"] == implementations[f"libm.{operation}"]
        assert exports[f"libm.{alias}"] == exports[f"libm.{operation}"]
    primitive_exports = selected_exports(read_package(PACKAGES / "builtin"))
    moved = classification | conversions | {f"abs_{kind}" for kind in ("f32", "f64", "f16", "e4m3fn", "e5m2", "f80")}
    assert not moved.intersection(name.removeprefix("builtin.") for name in primitive_exports)
    harness = Path(directory, "libm-test.rs")
    small_float_cases = (Path(__file__).parent / "fixtures/libm_small_float.rs").read_text(encoding="utf-8")
    imports = "\n".join(f"use llmlang_native::{exports[f'libm.{name}']} as {name};"
                        for name in sorted(names) if not name.endswith("_f80"))
    imports += f"\nuse llmlang_native::{exports['libm.abs_f80']} as abs_f80;"
    classification_checks = ""
    for kind in ("f32", "f64"):
        classification_checks += f"""
    for value in [0.0, -0.0, {kind}::from_bits(1), {kind}::MAX, {kind}::MIN,
                  {kind}::INFINITY, {kind}::NEG_INFINITY, {kind}::NAN,
                  {kind}::from_bits({kind}::INFINITY.to_bits() | 1)] {{
        assert_eq!(is_finite_{kind}(value), value.is_finite());
        assert_eq!(is_nan_{kind}(value), value.is_nan());
    }}
"""
    harness.write_text(imports + "\nfn main() {\n" + classification_checks + """
    for (sign_exponent, significand) in [
        (0x8000_u16, 0_u64), (0x8000, 1), (0xbfff, 0x8000_0000_0000_0000),
        (0xffff, 0x8000_0000_0000_0000), (0xffff, 0x8000_0000_0000_1234),
        (0xffff, 0xc000_0000_0000_1234), (0x7fff, 0xc000_0000_0000_1234)
    ] {
        let mut bytes = [0; 10];
        bytes[..8].copy_from_slice(&significand.to_le_bytes());
        bytes[8..].copy_from_slice(&sign_exponent.to_le_bytes());
        let value: llmlang_native::F80 = unsafe { std::mem::transmute(bytes) };
        let actual: [u8; 10] = unsafe { std::mem::transmute(abs_f80(value)) };
        bytes[9] &= 0x7f;
        assert_eq!(actual, bytes);
    }
    check_f32();
    check_small_floats();
    if let Some(expected) = std::env::args().nth(1) {
        assert_eq!(std::is_x86_feature_detected!("f16c"), expected == "f16c");
    }
    if std::is_x86_feature_detected!("f16c") {
        let mut original = 0u32;
        let mut observed = 0u32;
        let host = 0xbfc1u32;
        unsafe {
            core::arch::asm!("stmxcsr [{}]", in(reg) &mut original);
            core::arch::asm!("ldmxcsr [{}]", in(reg) &host);
        }
        let narrowed = from_f32_f16(std::hint::black_box(1.00048828125f32));
        let widened = to_f32_f16(std::hint::black_box(llmlang_native::F16::from_bits(1)));
        let rooted = sqrt_f16(std::hint::black_box(llmlang_native::F16::from_bits(0x4000)));
        unsafe {
            core::arch::asm!("stmxcsr [{}]", in(reg) &mut observed);
            core::arch::asm!("ldmxcsr [{}]", in(reg) &original);
        }
        assert_eq!(observed, host);
        assert_eq!((narrowed.to_bits(), widened.to_bits(), rooted.to_bits()),
                   (0x3c00, 0x33800000, 0x3da8));
    }
    let negative_nan = f64::from_bits(0xfff8_0000_0000_1234);
    assert_eq!(abs(negative_nan).to_bits(), 0x7ff8_0000_0000_1234);
    assert_eq!(copysign(negative_nan, 0.0).to_bits(), 0x7ff8_0000_0000_1234);
    assert_eq!(copysign(0.0, -0.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(sqrt(2.0).to_bits(), 0x3ff6_a09e_667f_3bcd);
    assert_eq!(sqrt(f64::from_bits(1)).to_bits(), 0x1e60_0000_0000_0000);
    assert_eq!(sqrt(-0.0).to_bits(), (-0.0f64).to_bits());
    assert_eq!(sqrt(f64::INFINITY), f64::INFINITY);
    assert!(sqrt(-1.0).is_nan() && sqrt(negative_nan).is_nan());

    let rounding: [(fn(f64) -> f64, fn(f64) -> f64); 4] = [
        (trunc, f64::trunc), (floor, f64::floor), (ceil, f64::ceil),
        (round_ties_even, f64::round_ties_even),
    ];
    let samples = [
        0.0, -0.0, 0.5, -0.5, 1.5, -1.5, 2.5, -2.5, f64::from_bits(1),
        -f64::from_bits(1), f64::MIN_POSITIVE, f64::MAX, 4503599627370495.5,
        f64::INFINITY, f64::NEG_INFINITY, negative_nan, f64::from_bits(0x7ff0_0000_0000_0001),
    ];
    let mut bits = 123456789u64;
    let random_values = std::iter::from_fn(|| {
        bits ^= bits << 13;
        bits ^= bits >> 7;
        bits ^= bits << 17;
        Some(f64::from_bits(bits))
    });
    for value in samples.into_iter().chain(random_values.take(8192)) {
        for (actual, reference) in rounding {
            let expected = if value.is_nan() { value } else { reference(value) };
            assert_eq!(actual(value).to_bits(), expected.to_bits(), "input {:x}", value.to_bits());
        }
    }
}

fn check_f32() {
    let negative_nan = f32::from_bits(0xffc0_1234);
    assert_eq!(abs_f32(negative_nan).to_bits(), 0x7fc0_1234);
    assert_eq!(copysign_f32(negative_nan, 0.0).to_bits(), 0x7fc0_1234);
    assert_eq!(copysign_f32(0.0, -0.0).to_bits(), (-0.0f32).to_bits());
    assert_eq!(sqrt_f32(2.0).to_bits(), 0x3fb5_04f3);
    assert_eq!(sqrt_f32(f32::from_bits(1)).to_bits(), 0x1a35_04f3);
    assert_eq!(sqrt_f32(-0.0).to_bits(), (-0.0f32).to_bits());
    assert_eq!(sqrt_f32(f32::INFINITY), f32::INFINITY);
    assert!(sqrt_f32(-1.0).is_nan() && sqrt_f32(negative_nan).is_nan());

    let rounding: [(fn(f32) -> f32, fn(f32) -> f32); 4] = [
        (trunc_f32, f32::trunc), (floor_f32, f32::floor), (ceil_f32, f32::ceil),
        (round_ties_even_f32, f32::round_ties_even),
    ];
    let samples = [
        0.0, -0.0, 0.5, -0.5, 1.5, -1.5, 2.5, -2.5, f32::from_bits(1),
        -f32::from_bits(1), f32::MIN_POSITIVE, f32::MAX, 8388607.5,
        f32::INFINITY, f32::NEG_INFINITY, negative_nan, f32::from_bits(0x7f80_0001),
    ];
    let mut bits = 123456789u32;
    let random_values = std::iter::from_fn(|| {
        bits ^= bits << 13;
        bits ^= bits >> 17;
        bits ^= bits << 5;
        Some(f32::from_bits(bits))
    });
    for value in samples.into_iter().chain(random_values.take(8192)) {
        for (actual, reference) in rounding {
            let expected = if value.is_nan() { value } else { reference(value) };
            assert_eq!(actual(value).to_bits(), expected.to_bits(), "input {:x}", value.to_bits());
        }
    }
}
""" + small_float_cases, encoding="utf-8")
    tester = Path(directory, "libm-test")
    subprocess.run(
        [os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--crate-name", "libm_test",
         "--extern", f"llmlang_native={built['artifact']}", "-o", tester, harness],
        check=True, timeout=30,
    )
    assert execute(tester) == (0, b"")
    if qemu:
        for cpu, expected in (
            ("qemu64,-f16c", "baseline"),
            ("max,-avx,-f16c", "baseline"),
            ("max", "f16c"),
        ):
            subprocess.run([qemu, "-cpu", cpu, tester, expected], check=True, timeout=60)
    assembly = subprocess.check_output(["objdump", "-d", tester], text=True)
    for mnemonic in ("vcvtph2ps", "vcvtps2ph", "sqrtss"):
        assert re.search(rf"\b{mnemonic}\b", assembly), mnemonic


    workspace = client.call("create_package", {"name": "mathcheck", "language_version": "1.5.7.0.0"})
    edits = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "use-libm", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "libm", "version": imported["version"],
         "expected_version": None},
        {"op": "pin_dependency", "name": "builtin", "version": primitives["version"],
         "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
         "canonical_body": """{
    let root: F64 = libm::sqrt_f64(libm::fabs(-9.0));
    let input: U32 = 0x4180_0000u32;
    let narrow: F32 = libm::sqrtf(builtin::from_bits_f32(input));
    let half: F16 = libm::sqrtf16(builtin::from_bits_f16(0x4400u16));
    let tiny: F8E4M3FN = libm::ceil_e4m3fn(libm::from_f32_e4m3fn(1.5));
    let wide: F8E5M2 = libm::round_ties_even_e5m2(builtin::from_f64_e5m2(2.5));
    if root == 3.0 && narrow == 4.0 && builtin::to_f64_f16(half) == 2.0
        && builtin::to_bits_e4m3fn(tiny) == 0x40u8 && libm::to_f32_e5m2(wide) == 2.0
        && builtin::to_f64_f80(libm::sqrtl(builtin::from_f32_f80(9.0))) == 3.0
        && libm::truncl(-1.5f80) == -1.0f80 && libm::floorl(-1.5f80) == -2.0f80
        && libm::ceill(-1.5f80) == -1.0f80 && libm::fabsl(-2.0f80) == 2.0f80
        && builtin::len([narrow]) == 1 && builtin::len([half, half]) == 2 { 0 } else { 1 }
}""",
         "provided_contract": local("plain")},
        {"op": "put_interface", "id": "entry", "name": "mathcheck.main", "public_contract": local("plain")},
        {"op": "bind", "interface": local("entry"), "implementation": local("main"),
         "expected_implementation": None},
    ]))
    committed = client.call("commit_workspace", scope(edits))
    executable = client.call("build_package", {
        "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
    })
    assert execute(executable["artifact"]) == (0, b"")
    assert read_package(package) == original


def check_native_edits(client, snapshot, main, before, callee):
    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    workspace_id = workspace["workspace_id"]
    uri = f"llmlang://workspace/{workspace_id}/object/functions/{main['implHash']}"
    original = read_object(client, uri)
    dependency, pin = next(iter(json.loads(before["manifest.json"])["dependencies"].items()))
    old_version = json.loads(before["package.json"])["selection"]["version"]
    set_version = {"op": "set_version", "version": "0.3.0", "expected_version": old_version}
    unpin = {"op": "unpin_dependency", "name": dependency, "expected_version": pin}
    request = apply_request(workspace_id, 0, "native-edit", [set_version, unpin])
    rejected = client.call("apply_change_set", request, succeeds=False)
    assert "no interface" in rejected["message"], rejected
    assert client.call("inspect_workspace", {"workspace_id": workspace_id}) == workspace
    assert read_object(client, uri) == original

    revised = client.call("apply_change_set", {**request, "operations": [set_version]})
    assert revised["revision"] == 1 and revised["version"] == "0.3.0", revised
    assert {link["uri"].rsplit("/", 1)[-1].replace("%3A", ":")
            for link in read_object(client, uri)["outgoing"]
            if link["relation"] == "Callee"} == {callee}
    assert read_object(
        client, f"llmlang://snapshot/{snapshot}/object/functions/{main['implHash']}",
    )["row"] == original["row"]
    pending = client.call("commit_workspace", scope(revised), succeeds=False)
    assert pending["verification"]["report"]["report"]["status"] == "PROCESS_CASES_PENDING"
    request = {**scope(revised), "run_process_cases": True}
    verification = client.call("verify_workspace", request)["report"]["report"]
    assert verification["status"] == "TESTED_WITH_ASSUMPTIONS", verification
    boundary, = verification["primitive_boundaries"]
    assert boundary["primitive"] == "builtin__write_utf8" and boundary["status"] == "ASSUMED", boundary
    assert any(call["caller_impl_hash"] == main["implHash"]
               and call["callee_impl_hash"] == boundary["implementation_hash"]
               for call in boundary["calls"]), boundary
    committed = client.call("commit_workspace", request)
    assert Path(committed["package_path"], "functions.dump").is_file()
    package = Path(committed["package_path"])
    process_attempts = {}
    for run in json.loads((package / "verification_runs.json").read_text()):
        evidence = json.loads((package / run["evidenceRef"]).read_text())
        outcome = evidence["outcomes"][run["obligationHash"]]
        rule = outcome.get("context", {}).get("process_rule_hash")
        if rule is not None:
            process_attempts.setdefault(rule, []).append(run["status"])
    assert process_attempts and all(
        sorted(attempts) == ["NOT_RUN", "PASSED", "PASSED"]
        for attempts in process_attempts.values()
    ), process_attempts
    assert client.call("inspect_workspace", {"workspace_id": workspace_id})["state"] == "committed"


def check_syscall_contracts(client, syscall_snapshot, hello_snapshot, main, exports):
    read = exports["linux.syscalls.read"]
    write = exports["linux.syscalls.write"]
    workspace = client.call("open_workspace", {"snapshot_id": syscall_snapshot})
    report = client.call("verify_workspace", scope(workspace))["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED", report["status"]
    boundaries = {row["implementation_hash"]: row for row in report["syscall_boundaries"]}
    facts = {row["syscall_contract"]["entry"]["syscall"]: row["syscall_contract"]
             for row in boundaries.values() if row["status"] == "ASSUMED"}
    from syscall_coverage import REGISTRY, check_coverage, load

    registry = load(REGISTRY)
    _, missing = check_coverage(registry)
    assert not missing, missing
    assert len(boundaries) == len(facts) == 358
    assert len(report["syscall_boundaries"]) == 358
    assert all(row["status"] == "ASSUMED" for row in report["syscall_boundaries"])
    for impl, entry in registry["wrappers"].items():
        if entry["state"] == "recorded":
            assert boundaries[impl]["status"] == "ASSUMED", boundaries[impl]
            assert boundaries[impl]["syscall_contract"]["entry"] == entry
    for name, mode in (
        ("rt_sigreturn", "restore_signal_context"),
        ("vfork", "shared_stack_child"),
        ("uretprobe", "return_probe_trampoline"),
    ):
        fact = facts[name]
        outcome = fact["entry"]["outcome"]
        assert outcome["kind"] == "dedicated_continuation"
        assert outcome["mode"]["kind"] == mode
        assert outcome["availability"] == "unavailable_in_generic_adapter"
        assert ("trap_primitive_contract_hash" in fact) == (name == "rt_sigreturn")
    abi = facts["getpriority"]["abi_call"]
    assert abi["word_bits"] == 64
    assert abi["number_register"] == abi["result_register"] == "rax"
    assert abi["argument_registers"] == ["rdi", "rsi", "rdx", "r10", "r8", "r9"]
    assert abi["clobbered_registers"] == ["rcx", "r11"]
    assert facts["getpriority"]["abi_error"]["min"] == -4095
    assert facts["getpriority"]["entry"]["outcome"] == {
        "kind": "value_range", "min_success": 1, "max_success": 40,
        "meaning": "kernel_nice", "can_fail": True,
    }
    assert facts["getpid"]["entry"]["outcome"]["min_success"] == 1
    assert facts["getppid"]["entry"]["outcome"]["min_success"] == 0
    assert not facts["gettid"]["entry"]["outcome"]["can_fail"]
    assert facts["getuid"]["entry"]["outcome"]["max_success"] == 2**32 - 1
    assert facts["mmap"]["entry"]["outcome"]["max_success"] == 2**56 - 1
    assert facts["exit"]["entry"]["outcome"] == {"kind": "no_normal_return"}
    assert facts["exit"]["entry"]["effects"] == ["terminate_thread"]
    assert facts["exit_group"]["entry"]["effects"] == ["terminate_thread_group"]
    for impl, access in [(read, "writable"), (write, "readable_initialized")]:
        fact = boundaries[impl]["syscall_contract"]["entry"]["outcome"]
        assert (fact["kind"], fact["max_success"]) == ("byte_count", 2147479552)
        assert (fact["count_parameter"], fact["buffer_parameter"], fact["buffer_access"]) == (
            "count", "buf", access,
        )

    hello = client.call("open_workspace", {"snapshot_id": hello_snapshot})
    report = client.call("verify_workspace", scope(hello))["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED", report
    boundary, = report["syscall_boundaries"]
    assert boundary["syscall_contract_hash"] == boundaries[write]["syscall_contract_hash"]
    call, = boundary["calls"]
    assert (call["caller_impl_hash"], call["callee_impl_hash"]) == (main["implHash"], write)
    assert call["caller_required_contract_hash"] == boundary["contract_hash"]

    syscall_version = workspace["version"]

    def rebind(version, predicate, name="write"):
        interface = f"linux.syscalls.{name}"
        implementation = exports[interface]
        return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, version, [
            {"op": "set_version", "version": version, "expected_version": syscall_version},
            {"op": "put_contract", "id": "domain", "rules": [
                {"kind": "ensures", "predicate": predicate},
            ]},
            {"op": "put_interface", "id": "api", "name": interface,
             "public_contract": local("domain")},
            {"op": "bind", "interface": local("api"), "implementation": implementation,
             "arch": "x86_64", "os": "linux", "expected_implementation": implementation},
        ]))

    bad = rebind("v6.12-rejected-domain", "abi_result_range(-4095, 0)")
    failure = client.call("commit_workspace", scope(bad), succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    verification = failure["verification"]
    assert verification["report"]["report"]["status"] == "REJECTED", verification
    rejected, = verification["failures"]
    assert rejected["kind"] == "syscall-result-domain" and rejected["contract_role"] == "public"
    assert rejected["evidence"]["counterexample"] == {"result": 1}, rejected
    assert rejected["function"]["impl_hash"] == write, rejected
    assert client.call("inspect_workspace", {"workspace_id": bad["workspace_id"]})["state"] == "open"

    workspace = client.call("open_workspace", {"snapshot_id": syscall_snapshot})
    priority = rebind("v6.12-priority-range", "abi_result_range(-4095, -1)", "getpriority")
    reply = client.call("verify_workspace", scope(priority))
    assert reply["report"]["report"]["status"] == "REJECTED", reply
    rejected, = reply["failures"]
    assert rejected["evidence"]["counterexample"] == {"result": 1}, rejected

    workspace = client.call("open_workspace", {"snapshot_id": syscall_snapshot})
    exit_range = rebind("v6.12-exit-range", "abi_result_range(0, 0)", "exit")
    report = client.call("verify_workspace", scope(exit_range))["report"]["report"]
    assert report["status"] == "UNSUPPORTED" and not report.get("syscall_checks"), report["status"]

    workspace = client.call("open_workspace", {"snapshot_id": syscall_snapshot})
    valid = rebind("v6.12-recorded-domain", "abi_result_range(-4095, 2147479552)")
    committed = client.call("commit_workspace", scope(valid))
    repinned = client.call("apply_change_set", apply_request(hello["workspace_id"], 0, "domain-pin", [
        {"op": "pin_dependency", "name": "linux.syscalls", "version": committed["version"],
         "expected_version": hello["manifest"]["dependencies"]["linux.syscalls"]},
    ]))
    report = client.call("verify_workspace", scope(repinned))["report"]["report"]
    assert report["status"] == "ASSUMPTIONS_RECORDED", report
    check, = report["syscall_checks"]
    assert (check["kind"], check["status"]) == ("call_refinement", "PROVED_UNDER_ASSUMPTION")
    assert check["caller_impl_hash"] == main["implHash"] and check["implementation_hash"] == write
    assert check["contract_hash"] == valid["identities"]["domain"]
    assert check["syscall_contract_hash"] == boundary["syscall_contract_hash"]


def check_syscall_words(artifact, exports, directory):
    source = Path(directory, "syscall-words.rs")
    source.write_text(f"""
use llmlang_native::{{{exports['linux.syscalls.read']} as read, {exports['linux.syscalls.write']} as write}};
use llmlang_native::{{{exports['linux.syscalls.getpid']} as getpid,
    {exports['linux.syscalls.gettid']} as gettid, {exports['linux.syscalls.getpriority']} as getpriority}};
use std::{{fs::File, os::fd::AsRawFd}};

fn main() {{
    let paths: Vec<_> = std::env::args_os().skip(1).collect();
    let input = File::open(&paths[0]).unwrap();
    let output = File::create(&paths[1]).unwrap();
    let mut bytes = [0u8; 8];
    let ptr = bytes.as_mut_ptr() as usize;
    let bad_fd = u32::MAX as usize;
    unsafe {{
        assert_eq!(getpid(), std::process::id() as isize);
        assert_eq!(gettid(), getpid());
        assert!((1..=40).contains(&getpriority(0, 0)));
        assert_eq!(read(bad_fd, ptr, bytes.len()), -9);
        assert_eq!(read(input.as_raw_fd() as usize, ptr, bytes.len()), 3);
        assert_eq!(read(input.as_raw_fd() as usize, ptr, bytes.len()), 0);
        assert_eq!(write(bad_fd, ptr, 3), -9);
        assert_eq!(write(output.as_raw_fd() as usize, ptr, 3), 3);
    }}
}}
""", encoding="utf-8")
    program = Path(directory, "syscall-words")
    subprocess.run(
        [os.environ["LLMLANG_REAL_RUSTC"], "--edition=2021", "--crate-name", "syscall_words",
         "--extern", f"llmlang_native={artifact}", "-o", program, source],
        check=True, timeout=30,
    )
    input_file, output_file = (Path(directory, name) for name in ("raw-input", "raw-output"))
    input_file.write_bytes(b"abc")
    assert execute(program, input_file, output_file) == (0, b"")
    assert output_file.read_bytes() == b"abc"


def check_stdlib_io(client, directory, built):
    snapshot = built["snapshot_id"]
    exports = built["exports"]
    assert set(exports) == STDLIB_SOURCE_EXPORTS | {
        "stdlib.io." + name for name in ("open", "read", "write", "seek", "close", "read_exact", "write_all")
    }
    workspace = client.call("open_workspace", {"snapshot_id": snapshot})
    dependency_check = client.call("create_package", {"name": "io-dependency-check", "language_version": "1.5.7.0.0"})
    legacy = {"op": "pin_dependency", "name": "stdlib",
              "snapshot_id": snapshot, "expected_snapshot_id": None}
    by_id = {"op": "pin_dependency", "name": "stdlib",
             "version": snapshot, "expected_version": None}
    for key, operation, code in [("legacy", legacy, "InvalidArguments"),
                                 ("by-id", by_id, "MissingDependency")]:
        result = client.call("apply_change_set", apply_request(
            dependency_check["workspace_id"], 0, key, [operation]), succeeds=False)
        assert result["code"] == code, result
    stdlib_version = workspace["version"]
    report = client.call("verify_workspace", scope(workspace))["report"]["report"]
    hosted = [row for row in report["primitive_boundaries"] if row["primitive"].startswith("builtin__file_")]
    assert {row["primitive"] for row in hosted} == {
        "builtin__file_" + operation for operation in ("open", "read", "write", "seek", "close")
    }
    assert all(row["status"] == "ASSUMED" and row["calls"] for row in hosted)

    workspace = client.call("create_package", {"name": "stdlib", "language_version": "1.5.7.0.0"})
    for body, message in [
        ("{ builtin__file_read(file, dst) }", "may only be used in package builtin"),
        ("{ host_io::read(file, dst) }", "has no interface"),
    ]:
        applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, body, [
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "read",
             "signature": '(file: "&mut File", dst: "&mut [U8]") -> Result<ReadOutcome,IoError>',
             "canonical_body": body, "provided_contract": local("plain"),
             "arch": "x86_64", "os": "linux"},
        ]), succeeds=False)
        assert message in applied["message"], applied

    fixtures = Path(__file__).with_name("fixtures")
    work = Path(directory, "stdlib-io")
    work.mkdir()
    os.mkfifo(work / "fifo")
    harness = work / "stdlib_io.rs"
    imports = [f"use llmlang_native::{symbol} as {name.rsplit('.', 1)[1]};"
               for name, symbol in exports.items() if name.startswith("stdlib.io.")]
    harness.write_text("\n".join(imports) + "\n" + (fixtures / "stdlib_io.rs").read_text())
    faults = work / "faults.o"
    subprocess.run(["cc", "-c", "-Wall", "-Wextra", "-Werror",
                    fixtures / "stdlib_io_faults.c", "-o", faults], check=True, timeout=30)
    rustc = os.environ["LLMLANG_REAL_RUSTC"]
    link = [rustc, "--edition=2021", "--extern", f"llmlang_native={built['artifact']}"]
    executable = work / "stdlib_io"
    subprocess.run([*link, harness, "-C", f"link-arg={faults}",
                    "-C", "link-arg=-Wl,--wrap=read,--wrap=write,--wrap=close",
                    "-o", executable], check=True, timeout=40)
    subprocess.run([executable], cwd=work, umask=0o027, check=True, timeout=10)

    check_stdlib_io_consumers(client, work, stdlib_version, "1.5.7.0.0")


def check_stdlib_io_consumers(client, work, stdlib_version, edition):
    (work / os.fsdecode(b"data-\xff")).write_bytes(b"x")

    # Exercise calls authored in LLMLang through the ordinary build path.
    body = """{
    let options = OpenOptions { access: FileAccess::ReadOnly, creation: FileCreation::OpenExisting,
                                truncate: false, append: false };
    let mut file = match stdlib::io::open(b"data-\\xff", options) {
        Ok(file) => file,
        Err(_) => return 1,
    };
    let mut buf = [0u8; 1];
    match stdlib::io::read(&mut file, &mut buf) {
        Ok(ReadOutcome::Bytes(1)) => (),
        _ => return 2,
    }
    match stdlib::io::close(file) {
        CLOSE_ARMS
    }
}"""
    cases = [
        ("Ok(()) => 0, Err(_) => 3,", True),
        ("Ok(()) => { stdlib::io::close(file); 0 }, Err(_) => 3,", False),
        ("Ok(()) => 0, Err(_) => { stdlib::io::close(file); 3 },", False),
    ]
    name = "io-check-source" if edition == "2.5.8.1.1" else "io-check"
    if stdlib_version in {"0.9.0", "0.9.1"}:
        name = "io-check-source-enums"
        for kind in ("FileAccess", "FileCreation", "ReadOutcome"):
            body = body.replace(f"{kind}::", f"constant::stdlib::{kind}::")
        body = body.replace("OpenOptions {", "record::stdlib::OpenOptions {")
    for version, (arms, succeeds) in enumerate(cases, 1):
        workspace = client.call("create_package", {"name": name, "language_version": edition})
        operations = [
            {"op": "set_version", "version": str(version), "expected_version": None},
            {"op": "pin_dependency", "name": "stdlib", "version": stdlib_version,
             "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
             "canonical_body": body.replace("CLOSE_ARMS", arms), "provided_contract": local("plain")},
            {"op": "put_interface", "id": "api", "name": "main", "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("main"),
             "expected_implementation": None},
            {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
        ]
        applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "io", operations))
        committed = client.call("commit_workspace", scope(applied))
        built = client.call("build_package", {
            "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
        }, succeeds=succeeds)
        if succeeds:
            subprocess.run([built["artifact"]], cwd=work, check=True, timeout=10)
        else:
            assert "use of moved value" in json.dumps(built), built


def stdlib_upgrade_behavior(client, snapshot, cases, phase):
    results = []
    for optimize in (False, True):
        level = "O3" if optimize else "O0"
        built = client.call("build_package", {
            "snapshot_id": snapshot, "target": "linux-x86_64", "optimize": optimize,
        })
        with run_timing.step("command", f"run-stdlib-upgrade-{phase}-{level}"):
            observed = []
            for directory in cases:
                result = subprocess.run([built["artifact"]], cwd=directory, capture_output=True, timeout=10)
                observed.append((result.returncode, result.stdout, result.stderr))
        results.append(observed)
    return results


def seed_legacy_dependency_pins(catalog, package, identifier, dependencies):
    program = catalog["snapshots"].pop(identifier)
    assert snapshot_id(program) == identifier
    manifest = program["manifest"]
    assert set(manifest["dependencies"]) == set(dependencies)
    manifest["dependencies"] = dependencies
    legacy = snapshot_id(program)
    assert legacy != identifier
    catalog["snapshots"][legacy] = program

    metadata_path = package / "package.json"
    metadata = json.loads(metadata_path.read_text())
    assert metadata["snapshot_id"] == identifier
    metadata["snapshot_id"] = legacy
    metadata_path.write_text(json.dumps(metadata))
    manifest_path = package / "manifest.json"
    archived_manifest = json.loads(manifest_path.read_text())
    archived_manifest["dependencies"] = dependencies
    manifest_path.write_text(json.dumps(archived_manifest))
    return legacy


def check_stdlib_v11_upgrade(executable, directory, python):
    root = Path(directory) / "stdlib-v11-upgrade"
    present, missing = root / "present", root / "missing"
    for case in (present, missing):
        case.mkdir(parents=True)
    (present / "payload").write_bytes(b"Q")
    archives = {
        "builtin": PACKAGES / "builtin-0.3.4",
        "linux.syscalls": PACKAGES / "linux.syscalls-v6.12-5",
        "stdlib": PACKAGES / "stdlib-0.7.0",
    }
    original = {name: read_package(archive) for name, archive in archives.items()}
    manifest = json.loads(original["stdlib"]["manifest.json"])
    assert manifest["profile"] == "llmlang.spg.tables.v11"
    state = root / "baseline"
    with server(executable, state, python) as client:
        imported = {name: client.call("import_package", {"path": str(archive)})
                    for name, archive in archives.items()}
        assert imported["stdlib"]["version"] == "0.7.0"
        consumer = publish_package(client.call, "stdlib_upgrade_probe", {"stdlib": imported["stdlib"]}, [
            *export("main", "() -> ExitStatus", """{
                let options = OpenOptions { access: FileAccess::ReadOnly, creation: FileCreation::OpenExisting,
                                            truncate: false, append: false };
                let mut file = match stdlib::io::open(b"payload", options) {
                    Ok(file) => file,
                    Err(_) => return 1,
                };
                let mut buffer = [0u8; 1];
                match stdlib::io::read(&mut file, &mut buffer) {
                    Ok(ReadOutcome::Bytes(1)) if buffer[0] == 81u8 => (),
                    _ => return 2,
                }
                match stdlib::io::read(&mut file, &mut buffer) {
                    Ok(ReadOutcome::Eof) => (),
                    _ => return 3,
                }
                match stdlib::io::close(file) {
                    Ok(()) => 0,
                    Err(_) => 4,
                }
            }"""),
        ])
        before = stdlib_upgrade_behavior(client, consumer["snapshot_id"], (present, missing), "archived")
    assert before == [[(0, b"", b""), (1, b"", b"")]] * 2, before

    consumer_path = Path(consumer["package_path"])
    consumer_bytes = read_package(consumer_path)
    offline = root / "offline"
    shutil.copytree(state, offline, ignore=shutil.ignore_patterns("artifacts", "lock"))
    managed_stdlib = offline / "packages" / "stdlib" / imported["stdlib"]["version"]
    managed_stdlib.parent.mkdir(exist_ok=True)
    shutil.copytree(archives["stdlib"], managed_stdlib)
    managed_consumer = offline / consumer_path.relative_to(state)
    catalog_file = offline / "state.json"
    catalog = json.loads(catalog_file.read_text())
    catalog["workspaces"] = {}
    legacy_stdlib = seed_legacy_dependency_pins(catalog, managed_stdlib, imported["stdlib"]["snapshot_id"], {
        name: imported[name]["snapshot_id"] for name in manifest["dependencies"]
    })
    legacy_consumer = seed_legacy_dependency_pins(catalog, managed_consumer, consumer["snapshot_id"], {
        "stdlib": legacy_stdlib,
    })
    catalog_file.write_text(json.dumps(catalog))
    with run_timing.step("command", "migrate-stdlib-v11-copy"):
        receipt = json.loads(subprocess.check_output([
            executable, "--state-dir", offline, "--python", python, "--migrate-v11-copy",
        ], text=True, timeout=90))

    current = json.loads(catalog_file.read_text())["snapshots"]
    migrated_stdlib = receipt["snapshot_ids"][legacy_stdlib]
    migrated_consumer = receipt["snapshot_ids"][legacy_consumer]
    assert migrated_stdlib != legacy_stdlib and migrated_consumer != legacy_consumer, receipt
    assert receipt["smoke_snapshot_id"] == migrated_consumer, receipt
    assert current[migrated_stdlib]["manifest"]["dependencies"] == manifest["dependencies"]
    assert current[migrated_consumer]["manifest"]["dependencies"] == {"stdlib": "0.7.0"}

    with server(executable, root / "fresh", python) as client:
        for name in ("builtin", "linux.syscalls"):
            client.call("import_package", {"path": str(archives[name])})
        stdlib = client.call("import_package", {"path": str(managed_stdlib)})
        assert stdlib["snapshot_id"] == migrated_stdlib and stdlib["version"] == "0.7.0", stdlib
        reimported = client.call("import_package", {"path": str(managed_consumer)})
        assert reimported["snapshot_id"] == migrated_consumer, reimported
        after = stdlib_upgrade_behavior(client, migrated_consumer, (present, missing), "reimported")
    assert after == before, (before, after)
    assert {name: read_package(archive) for name, archive in archives.items()} == original
    assert read_package(consumer_path) == consumer_bytes


def check_retired_simd_consumer(executable, directory):
    root = Path(directory) / "retired-simd-consumer"
    archive = PACKAGES / "builtin-0.3.1"
    original = read_package(archive)
    provider = "a4c388660d3ba4a200bd974b527a4bbaf4ffefee801bd0a78a3875862d4811cf"
    required = "728dcba091d9735ac7f90b9f4d8eba2b3bbe7adf4f771d7b5daa220d004765c4"
    primitive = "builtin__simd_extrq_u64"
    python = root / "unavailable-python"
    state = root / "author"
    with server(executable, state, python) as client:
        imported = client.call("import_package", {"path": str(archive)})
        assert imported["snapshot_id"] == json.loads(original["package.json"])["snapshot_id"], imported
        assert imported["version"] == "0.3.1" and imported["verification_status"] == "unchecked", imported
        workspace = client.call("create_package", {"name": "retired_simd_consumer", "language_version": "2.5.8.1.1"})
        edited = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, "retired-simd", [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "pin_dependency", "name": "builtin", "version": imported["version"],
                 "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": [
                    {"kind": "ensures", "predicate": "result >= 0"},
                ]},
                *export("probe", "(word: U64, index: U8, length: U8) -> U64",
                        "{ builtin::simd_extrq_u64(word, index, length) }"),
            ],
        ))
        caller = edited["identities"]["probe"]
        request = scope(edited)
        with run_timing.step("scenario", "retired SIMD consumer required proof"):
            verification = client.call("verify_workspace", request)
        result = verification["report"]
        report = result["report"]
        assert result["ok"] is False and report["status"] == "UNSUPPORTED", verification
        boundary, = (row for row in report["primitive_boundaries"] if row["implementation_hash"] == provider)
        assert boundary["primitive"] == primitive and boundary["status"] == "UNSUPPORTED", boundary
        assert "primitive_contract_hash" not in boundary and "primitive_contract" not in boundary, boundary
        edge, = boundary["calls"]
        assert edge["caller_impl_hash"] == caller and edge["callee_impl_hash"] == provider, edge
        assert edge["caller_required_contract_hash"] == required, edge
        assert any(row.get("implementation_hash") == caller
                   and row.get("contract_hash") == edited["identities"]["plain"]
                   and row.get("primitive_implementation_hashes") == [provider]
                   for row in report["unsupported"]), report
        with run_timing.step("scenario", "retired SIMD consumer publication"):
            denied = client.call("commit_workspace", request, succeeds=False)
        assert denied["code"] == "VerificationFailed", denied
        assert denied["verification"]["failures"] == verification["failures"], denied

    # Exercise build validation for a catalog entry with no publication proof.
    # Use the exact program generated by MCP authoring in a disposable copy.
    offline = root / "unchecked"
    shutil.copytree(state, offline, ignore=shutil.ignore_patterns("lock", "artifacts", "proof-cache"))
    catalog_file = offline / "state.json"
    catalog = json.loads(catalog_file.read_text())
    program = catalog["workspaces"][workspace["workspace_id"]]["program"]
    snapshot = snapshot_id(program)
    catalog["snapshots"][snapshot] = program
    catalog_file.write_text(json.dumps(catalog))
    with server(executable, offline, python) as client:
        for optimize in (False, True):
            with run_timing.step("scenario", f"retired SIMD consumer build O{3 if optimize else 0}"):
                denied = client.call("build_package", {
                    "snapshot_id": snapshot, "target": "linux-x86_64", "optimize": optimize,
                }, succeeds=False)
            assert denied["code"] == "InvalidArguments" and denied["message"].endswith(f": {primitive}"), denied
    assert not list((offline / "artifacts").iterdir())
    assert read_package(archive) == original


def check_linux_io_constants(client):
    companion = client.call("import_package", {"path": str(LINUX_CONSTANTS)})
    assert companion["version"] == "1.0.0", companion
    expected_literals = {
        "LINUX_AT_FDCWD": {"type": "I32", "signedValue": "-100"},
        "LINUX_O_CLOEXEC": {"type": "I32", "signedValue": str(0o2000000)},
        "LINUX_O_NONBLOCK": {"type": "I32", "signedValue": str(0o4000)},
        "LINUX_O_NOCTTY": {"type": "I32", "signedValue": str(0o400)},
        "LINUX_CREATION_MODE": {"type": "U16", "unsignedValue": str(0o666)},
    }
    linux_rows = json.loads((LINUX_CONSTANTS / "constants.json").read_text())
    assert {row["name"]: row["canonicalDeclaration"] for row in linux_rows} == {
        f"linux.syscalls.constants.{name}": {"literal": declaration}
        for name, declaration in expected_literals.items()
    }
    return companion["version"], linux_rows


def check_source_stdlib_io(client, directory, capture, package=PACKAGES / "stdlib"):
    package_enums = (package / "constants.json").is_file()
    companion_version, linux_rows = check_linux_io_constants(client) if package_enums else (None, ())
    snapshot = client.call("import_package", {"path": str(package)})
    built = client.call("build_package", {
        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
    })
    names = ("open", "read", "write", "seek", "close", "read_exact", "write_all")
    assert set(built["exports"]) == STDLIB_SOURCE_EXPORTS | {"stdlib.io." + name for name in names}
    exports = {name: built["exports"]["stdlib.io." + name] for name in names}
    source = capture.read_text()
    assert "mod llmlang_io" not in source
    assert ("pub enum IoError" not in source) == package_enums
    for row in linux_rows:
        assert f"pub const Constant_{row['constantHash']}" in source, row["name"]
    for syscall in ("openat", "fstat", "stat", "read", "write", "lseek", "close"):
        assert f"llmlang_syscall_{syscall}__" in source, syscall

    structures = json.loads((package / "structures.json").read_text())
    def declared_name(row):
        fields = row["canonicalDeclaration"]["objectValue"]["fields"]
        return next(field["value"]["stringValue"] for field in fields if field["key"] == "name")

    aliases = {declared_name(row).removeprefix("stdlib."): f"Record_{row['structImplHash']}"
               for row in structures}
    constants = package / "constants.json"
    if package_enums:
        enum_names = {"FileAccess", "FileCreation", "IoError", "ReadOutcome", "SeekFrom"}
        assert set(aliases) == {"File", "OpenOptions", "TransferError"}
        manifest = json.loads((package / "manifest.json").read_text())
        assert manifest["profile"] == "llmlang.spg.tables.v14", manifest
        assert manifest["dependencies"]["linux.syscalls.constants"] == companion_version, manifest
        constant_rows = json.loads(constants.read_text())
        assert {row["name"] for row in constant_rows} == {f"stdlib.{name}" for name in enum_names}
        assert all("enumeration" in row["canonicalDeclaration"] for row in constant_rows), constant_rows
        enum_aliases = {
            row["name"].removeprefix("stdlib."): f"Constant_{row['constantHash']}"
            for row in constant_rows
        }
        aliases.update(enum_aliases)
    expected_aliases = {"File"}
    if package_enums:
        expected_aliases.update(("FileAccess", "FileCreation", "IoError", "OpenOptions",
                                 "ReadOutcome", "SeekFrom", "TransferError"))
    assert set(aliases) == expected_aliases
    work = Path(directory, f"source-stdlib-io-{snapshot['version']}")
    work.mkdir()
    run_timing.scenario(check_stdlib_source, Path(built["artifact"]), built["exports"], work)
    os.mkfifo(work / "fifo")
    harness = work / "stdlib_io.rs"
    imports = [f"use llmlang_native::{symbol} as {name};" for name, symbol in exports.items()]
    imports.extend(f"use llmlang_native::{item} as {name};" for name, item in aliases.items())
    fixture = Path(__file__).with_name("fixtures") / "stdlib_io.rs"
    harness.write_text("\n".join(imports) + "\n" + fixture.read_text())
    executable = work / "stdlib_io"
    rustc = os.environ["LLMLANG_REAL_RUSTC"]
    compile_harness = [rustc, "--edition=2021", "--cfg", "llmlang_raw_syscalls"]
    if package_enums:
        compile_harness.extend(("--cfg", "llmlang_package_enums"))
    subprocess.run([*compile_harness, "--cfg", "llmlang_uninstrumented_syscalls",
                    "--extern", f"llmlang_native={built['artifact']}", harness,
                    "-o", executable], check=True, timeout=40)
    subprocess.run([executable], cwd=work, umask=0o027, preexec_fn=limit_file_size, check=True, timeout=10)

    optimized = client.call("build_package", {
        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64", "optimize": True,
    })
    assert optimized["exports"] == built["exports"]
    optimized_work = work / "optimized"
    optimized_work.mkdir()
    os.mkfifo(optimized_work / "fifo")
    executable = optimized_work / "stdlib_io"
    subprocess.run([*compile_harness, "--cfg", "llmlang_uninstrumented_syscalls",
                    "-C", "opt-level=3", "--extern", f"llmlang_native={optimized['artifact']}",
                    harness, "-o", executable], check=True, timeout=40)
    subprocess.run([executable], cwd=optimized_work, umask=0o027, preexec_fn=limit_file_size,
                   check=True, timeout=10)

    # Recompile the same generated source with only the raw syscall boundary
    # replaced to exercise deterministic kernel outcomes.
    faults = work / "faults.o"
    subprocess.run(["cc", "-DLLMLANG_RAW_SYSCALL_TEST", "-c", "-Wall", "-Wextra", "-Werror",
                    fixture.with_name("stdlib_io_faults.c"), "-o", faults], check=True, timeout=30)
    shim = """unsafe fn raw_syscall(number: usize, args: [usize; 6]) -> isize {
        extern "C" { fn script_raw_syscall(number: usize, args: *const usize) -> isize; }
        unsafe { script_raw_syscall(number, args.as_ptr()) }
    }"""
    anchor = "unsafe fn raw_syscall(number: usize, args: [usize; 6]) -> isize {"
    assert source.count(anchor) == 1
    instrumented = work / "instrumented.rs"
    instrumented.write_text(source.replace(anchor, anchor.replace("raw_syscall", "raw_syscall_host"))
                            + "\n" + shim)
    library = work / "libllmlang_native_instrumented.rlib"
    subprocess.run([rustc, "--edition=2021", "--crate-name", "llmlang_native", "--crate-type", "rlib",
                    "-A", "warnings", "-o", library, instrumented], check=True, timeout=40)
    executable = work / "stdlib_io_instrumented"
    subprocess.run([*compile_harness, "--extern", f"llmlang_native={library}", harness,
                    "-C", f"link-arg={faults}", "-C", "link-arg=-Wl,--wrap=read,--wrap=write,--wrap=close",
                    "-o", executable], check=True, timeout=40)
    fault_work = work / "scripted"
    fault_work.mkdir()
    os.mkfifo(fault_work / "fifo")
    subprocess.run([executable], cwd=fault_work, umask=0o027, preexec_fn=limit_file_size,
                   check=True, timeout=10)
    check_stdlib_io_consumers(client, work, snapshot["version"], "2.5.8.1.1")
    from resource_ownership_target import check_resource_ownership
    syscalls_version = json.loads((package / "manifest.json").read_text())["dependencies"]["linux.syscalls"]
    check_resource_ownership(client, snapshot["version"], syscalls_version, package_enums)
    if package_enums:
        check_enum_rejections(client, snapshot["version"])


def check_enum_rejections(client, stdlib_version):
    for name, body, stage, diagnostic in [
        ("enum_arity", "{ let v = constant::stdlib::ReadOutcome::Bytes(); 0 }",
         "apply", "wrong enum constructor arity"),
        ("enum_match", """{
            match constant::stdlib::ReadOutcome::Eof {
                constant::stdlib::ReadOutcome::Eof => 0,
            }
        }""", "build", "non-exhaustive patterns"),
    ]:
        workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
        operations = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "pin_dependency", "name": "stdlib", "version": stdlib_version, "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
             "canonical_body": body, "provided_contract": local("plain")},
            {"op": "put_interface", "id": "api", "name": "main", "public_contract": local("plain")},
            {"op": "bind", "interface": local("api"), "implementation": local("main"),
             "expected_implementation": None},
        ]
        result = client.call("apply_change_set", apply_request(
            workspace["workspace_id"], 0, name, operations), succeeds=stage != "apply")
        if stage == "build":
            snapshot = client.call("commit_workspace", scope(result))
            result = client.call("build_package", {
                "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
            }, succeeds=False)
        assert diagnostic in result["message"], result


def check_simd(client, directory, capture, qemu=None):
    workspace = client.call("create_package", {"name": "simdcheck", "language_version": "1.5.7.0.0"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "plain", "rules": []}]
    for name in ("builtin", "libm"):
        dependency = client.call("import_package", {"path": str(PACKAGES / name)})
        operations.append({"op": "pin_dependency", "name": name, "version": dependency["version"],
                           "expected_version": None})
    cases = [
        ("sat", "(a: ReadBlock<U8,16>, b: ReadBlock<U8,16>, out: WriteBlock<U8,16>) -> Unit", """{
    let x: Vector<U8,16> = libm::simd_load_u8x16(a);
    let y: Vector<U8,16> = libm::simd_load_u8x16(b);
    libm::simd_store_u8x16(out, libm::simd_add_sat_u8x16(x, y))
}"""),
        ("reverse", "(source: ReadBlock<I32,4>, out: WriteBlock<I32,4>) -> Unit", """{
    let value = libm::simd_load_i32x4(source);
    let reversed = libm::simd_shuffle_i32x4(value, 0x1bu8);
    libm::simd_store_i32x4(out, reversed)
}"""),
        ("shuffle_words", "(source: ReadBlock<I32,4>, control: U8, out: WriteBlock<I32,4>) -> Unit", """
{
    let value = libm::simd_load_i32x4(source);
    libm::simd_store_i32x4(out, libm::simd_shuffle_i32x4(value, control))
}"""),
        ("shuffle_pair", "(a: ReadBlock<I32,4>, b: ReadBlock<I32,4>, control: U8, out: WriteBlock<I32,4>) -> Unit", """
{
    let left = libm::simd_load_i32x4(a);
    let right = libm::simd_load_i32x4(b);
    libm::simd_store_i32x4(out, libm::simd_shufps_bits_i32x4(left, right, control))
}"""),
        ("has_sse3", "() -> Bool", '{ cpu_supports("sse3") }'),
        ("crc", "(acc: U32, word: U32) -> U32", "{ libm::simd_crc32c_u32(acc, word) }"),
        ("extract", "(word: U64, index: U8, length: U8) -> U64",
         "{ libm::simd_extrq_u64(word, index, length) }"),
        ("has_ssse3", "() -> Bool", '{ cpu_supports("ssse3") }'),
        ("has_sse41", "() -> Bool", '{ cpu_supports("sse4.1") }'),
        ("has_sse42", "() -> Bool", '{ cpu_supports("sse4.2") }'),
        ("has_sse4a", "() -> Bool", '{ cpu_supports("sse4a") }'),
        ("has_sse2", "() -> Bool", '{ cpu_supports("sse2") }'),
        ("extract_raw", "(word: U64, control: U64) -> U64",
         '{ asm_xmm_u64("extrq {dst}, {src}", word, control) }'),
        ("xor", "(a: U64, b: U64) -> U64",
         '{ asm_xmm_u64("pxor {dst}, {src}", a, b) }'),
    ]
    for kind, lanes, suffix in (("U8", 16, "u8x16"), ("I16", 8, "i16x8"), ("I32", 4, "i32x4")):
        signature = f"(value: {kind}, out: WriteBlock<{kind},{lanes}>) -> Unit"
        body = f"{{ libm::simd_store_{suffix}(out, libm::simd_splat_{suffix}(value)) }}"
        cases.append((f"splat_{suffix}", signature, body))
    for name, operation, kind, lanes, suffix in (
        ("wrap8", "add_wrap", "U8", 16, "u8x16"),
        ("wrap16", "add_wrap", "I16", 8, "i16x8"),
        ("wrap32", "add_wrap", "I32", 4, "i32x4"),
        ("sat16", "add_sat", "I16", 8, "i16x8"),
        ("multiply", "mul_wrap", "I32", 4, "i32x4"),
        ("shuffle_bytes", "pshufb", "U8", 16, "u8x16"),
        ("horizontal_add", "haddpd_bits", "I32", 4, "i32x4"),
    ):
        signature = f"(a: ReadBlock<{kind},{lanes}>, b: ReadBlock<{kind},{lanes}>, out: WriteBlock<{kind},{lanes}>) -> Unit"
        body = f"""{{
    let x = libm::simd_load_{suffix}(a);
    let y = libm::simd_load_{suffix}(b);
    libm::simd_store_{suffix}(out, libm::simd_{operation}_{suffix}(x, y))
}}"""
        cases.append((name, signature, body))
    for name, signature, body in cases:
        operations.extend([
            {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
             "provided_contract": local("plain")},
            {"op": "put_interface", "id": f"{name}_api", "name": f"simdcheck.{name}",
             "public_contract": local("plain")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ])
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "simd", operations))
    ids = applied["identities"]
    for case, signature, source in [
        ("raw", "(value: U8) -> Vector<U8,16>", "{ builtin__simd_splat_u8x16(value) }"),
        ("unsupported", "(value: Vector<I16,16>) -> Unit", "{ () }"),
        ("asm-memory", "() -> U64", '{ asm_xmm_u64("movq {dst}, [{src}]", 0u64, 0u64) }'),
        ("asm-vector-memory", "(value: Vector<U8,16>) -> Vector<U8,16>",
         '{ asm_xmm_v128("paddb {dst}, [{src}]", value, value) }'),
        ("cpu-unknown", "() -> Bool", '{ cpu_supports("sse4aa") }'),
        ("cpu-dynamic", "() -> Bool", '{ let name = "sse4a"; cpu_supports(name) }'),
        ("asm-template", "() -> U64", '{ let template = "pxor {dst}, {src}"; asm_xmm_u64(template, 0u64, 0u64) }'),
    ]:
        rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 1, case, [
            {"op": "put_function", "id": case, "signature": signature, "canonical_body": source,
             "provided_contract": ids["plain"]},
        ]), succeeds=False)
        expected = "ValidationFailed" if case == "raw" else "InvalidArguments"
        assert rejected["code"] == expected, rejected
    report = client.call("verify_workspace", scope(applied))["report"]["report"]
    primitives = {row["primitive"]: row for row in report["primitive_boundaries"]}
    assert not any(name.startswith("builtin__simd_") for name in primitives)
    assert primitives["register_asm"]["status"] == "ASSUMED"
    assert primitives["cpu_supports"]["status"] == "ASSUMED"
    committed = client.call("commit_workspace", scope(applied))
    built = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64"})
    rustc = os.environ["LLMLANG_REAL_RUSTC"]
    optimized = Path(directory, "libsimd_optimized.rlib")
    subprocess.run([rustc, "--edition=2021", "--crate-type", "rlib", "--crate-name", "llmlang_native",
                    "-C", "opt-level=3", capture, "-o", optimized], check=True, timeout=40)
    harness = Path(directory, "simd-interface.rs")
    imports = [f"use llmlang_native::{symbol} as {name.split('.')[-1]};"
               for name, symbol in built["exports"].items()]
    harness.write_text("\n".join(imports) + """
#[no_mangle]
#[inline(never)]
pub fn simd_check_sat(a: &[u8; 16], b: &[u8; 16], out: &mut [u8; 16]) {
    sat(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_wrap8(a: &[u8; 16], b: &[u8; 16], out: &mut [u8; 16]) {
    wrap8(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_wrap16(a: &[i16; 8], b: &[i16; 8], out: &mut [i16; 8]) {
    wrap16(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_wrap32(a: &[i32; 4], b: &[i32; 4], out: &mut [i32; 4]) {
    wrap32(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_sat16(a: &[i16; 8], b: &[i16; 8], out: &mut [i16; 8]) {
    sat16(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_reverse(input: &[i32; 4], out: &mut [i32; 4]) {
    reverse(input, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_extrq(word: u64, index: u8, length: u8) -> u64 {
    extract(word, index, length)
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_extrq_raw(word: u64, control: u64) -> u64 {
    extract_raw(word, control)
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_crc(acc: u32, word: u32) -> u32 {
    crc(acc, word)
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_multiply(a: &[i32; 4], b: &[i32; 4], out: &mut [i32; 4]) {
    multiply(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_shuffle_bytes(a: &[u8; 16], b: &[u8; 16], out: &mut [u8; 16]) {
    shuffle_bytes(a, b, out);
}
#[no_mangle]
#[inline(never)]
pub fn simd_check_horizontal_add(a: &[i32; 4], b: &[i32; 4], out: &mut [i32; 4]) {
    horizontal_add(a, b, out);
}
fn guard_pages() {
    use core::ffi::c_void;
    extern "C" {
        fn getpagesize() -> i32;
        fn mmap(addr: *mut c_void, len: usize, prot: i32, flags: i32, fd: i32, offset: isize) -> *mut c_void;
        fn mprotect(addr: *mut c_void, len: usize, prot: i32) -> i32;
        fn munmap(addr: *mut c_void, len: usize) -> i32;
    }
    unsafe {
        let size = getpagesize() as usize;
        let page = mmap(core::ptr::null_mut(), size * 3, 0, 0x22, -1, 0).cast::<u8>();
        assert_ne!(page as usize, usize::MAX);
        let writable = page.add(size);
        assert_eq!(mprotect(writable.cast(), size, 3), 0);
        for start in [writable, writable.add(size - 16)] {
            let block = &mut *start.cast::<[u8; 16]>();
            splat_u8x16(250, block);
            let mut out = [0; 16];
            simd_check_sat(block, &[10; 16], &mut out);
            assert_eq!(out, [255; 16]);
            simd_check_sat(&[240; 16], &[3; 16], block);
            assert_eq!(*block, [243; 16]);

            let block = &mut *start.cast::<[i16; 8]>();
            splat_i16x8(i16::MAX, block);
            let mut out = [0; 8];
            simd_check_wrap16(block, &[1; 8], &mut out);
            simd_check_sat16(&out, &[-1; 8], block);
            assert_eq!(*block, [i16::MIN; 8]);

            let block = &mut *start.cast::<[i32; 4]>();
            splat_i32x4(i32::MAX, block);
            let mut out = [0; 4];
            simd_check_wrap32(block, &[1; 4], &mut out);
            simd_check_reverse(&out, block);
            assert_eq!(*block, [i32::MIN; 4]);
        }
        assert_eq!(munmap(page.cast(), size * 3), 0);
    }
}
fn main() {
    let mut bytes = [0u8; 16];
    simd_check_sat(std::hint::black_box(&[250; 16]), &[10; 16], &mut bytes);
    assert_eq!(bytes, [255; 16]);
    for x in 0..=u8::MAX {
        for y in 0..=u8::MAX {
            let a = std::array::from_fn(|i| x.wrapping_add(i as u8));
            let b = std::array::from_fn(|i| y.wrapping_sub(3 * i as u8));
            simd_check_sat(&a, &b, &mut bytes);
            assert_eq!(bytes, std::array::from_fn(|i| a[i].saturating_add(b[i])));
            simd_check_wrap8(&a, &b, &mut bytes);
            assert_eq!(bytes, std::array::from_fn(|i| a[i].wrapping_add(b[i])));
        }
    }
    for x in [i16::MIN, -32767, -1, 0, 1, 32766, i16::MAX] {
        for y in [i16::MIN, -32767, -1, 0, 1, 32766, i16::MAX] {
            let a = [x, y, x, y, x, y, x, y];
            let b = [y, x, y, x, y, x, y, x];
            let mut out = [0; 8];
            simd_check_wrap16(&a, &b, &mut out);
            assert_eq!(out, std::array::from_fn(|i| a[i].wrapping_add(b[i])));
            simd_check_sat16(&a, &b, &mut out);
            assert_eq!(out, std::array::from_fn(|i| a[i].saturating_add(b[i])));
        }
    }
    let a = [i32::MIN, i32::MAX, 0x33333333, -1];
    let b = [-1, 1, 3, 42];
    let mut out = [0; 4];
    simd_check_wrap32(&a, &b, &mut out);
    assert_eq!(out, std::array::from_fn(|i| a[i].wrapping_add(b[i])));
    let mut ints = [0i32; 4];
    simd_check_reverse(std::hint::black_box(&[3, 1, 4, 2]), &mut ints);
    assert_eq!(ints, [2, 4, 1, 3]);
    assert_eq!(simd_check_crc(0, 0x12345678), 0xfa745634);
    assert_eq!(!simd_check_crc(!0, u32::from_le_bytes(*b"1234")), 0xf63af4ee);
    let a = std::hint::black_box([i32::MIN, i32::MAX, 0x33333333, -1]);
    let b = [-1, i32::MAX, 7, 42];
    simd_check_multiply(&a, &b, &mut ints);
    assert_eq!(ints, std::array::from_fn(|i| a[i].wrapping_mul(b[i])));
    let source = std::hint::black_box(std::array::from_fn(|i| i as u8 + 10));
    for mask in 0..=u8::MAX {
        let control = std::array::from_fn(|i| mask.wrapping_add(i as u8 * 7));
        simd_check_shuffle_bytes(&source, &control, &mut bytes);
        assert_eq!(bytes, control.map(|byte| if byte >= 128 { 0 } else { source[(byte & 15) as usize] }));
    }
    guard_pages();
    let x = [i32::MIN, 29, i32::MAX, -7];
    let y = [20, 13, -32, i32::MIN];
    for control in 0..=u8::MAX {
        let lane = |i| ((control >> (2 * i)) & 3u8) as usize;
        shuffle_words(&x, control, &mut ints);
        assert_eq!(ints, std::array::from_fn(|i| x[lane(i)]));
        shuffle_pair(&x, &y, control, &mut ints);
        assert_eq!(ints, [x[lane(0)], x[lane(1)], y[lane(2)], y[lane(3)]]);
    }
    let transport = |words: [u64; 2]| -> [i32; 4] {
        std::array::from_fn(|i| (words[i / 2] >> ((i % 2) * 32)) as i32)
    };
    for (x, y, expected) in [
        ([1.0f64.to_bits(), 2.0f64.to_bits()], [3.0f64.to_bits(), 4.0f64.to_bits()],
         [3.0f64.to_bits(), 7.0f64.to_bits()]),
        ([(-0.0f64).to_bits(); 2], [1, 1], [(-0.0f64).to_bits(), 2]),
        ([f64::INFINITY.to_bits(), f64::NEG_INFINITY.to_bits()], [0xfff0_0000_0000_0001, 0],
         [0x7ff8_0000_0000_0000; 2]),
    ] {
        simd_check_horizontal_add(&transport(x), &transport(y), &mut ints);
        assert_eq!(ints, transport(expected));
    }
    let mut original = 0u32;
    let mut observed = 0u32;
    let host = 0xbfc1u32;
    unsafe {
        core::arch::asm!("stmxcsr [{}]", in(reg) &mut original);
        core::arch::asm!("ldmxcsr [{}]", in(reg) &host);
    }
    simd_check_horizontal_add(&transport([1, 1]), &transport([1, 1]), &mut ints);
    unsafe {
        core::arch::asm!("stmxcsr [{}]", in(reg) &mut observed);
        core::arch::asm!("ldmxcsr [{}]", in(reg) &original);
    }
    assert_eq!(observed, host);
    assert_eq!(ints, transport([2, 2]));
    let word = std::hint::black_box(0xf654_32ff_1200_ffea_u64);
    let sse4a = has_sse4a();
    assert_eq!(sse4a, std::is_x86_feature_detected!("sse4a"));
    assert!(has_sse2());
    if let Some(expected) = std::env::args().nth(1) {
        let enabled = expected == "enabled";
        assert_eq!(sse4a, expected != "baseline");
        assert_eq!([has_sse3(), has_ssse3(), has_sse41(), has_sse42()], [enabled; 4]);
    }
    for index in 0..=u8::MAX {
        for length in 0..=u8::MAX {
            let start = index % 64;
            let width = match length % 64 {
                0 => 64 - start,
                count => count.min(64 - start),
            };
            let expected = ((u128::from(word) >> start) % (1u128 << width)) as u64;
            assert_eq!(simd_check_extrq(word, index, length), expected, "{index}, {length}");
            let control = (u64::from(start) << 8) | u64::from(width & 63);
            if sse4a {
                assert_eq!(simd_check_extrq_raw(word, control), expected);
            }
        }
    }
    assert_eq!(xor(word, 0x1234), word ^ 0x1234);
}
""")
    for label, artifact, level in [("draft", built["artifact"], "0"), ("optimized", optimized, "3")]:
        program = Path(directory, f"simd-{label}")
        subprocess.run([rustc, "--edition=2021", "--extern", f"llmlang_native={artifact}",
                        "-C", f"opt-level={level}", harness, "-o", program], check=True, timeout=30)
        assert execute(program) == (0, b"")
        if qemu:
            for cpu, expected in (
                ("qemu64,-pni,-ssse3,-sse4.1,-sse4.2,-sse4a", "baseline"),
                ("qemu64,-pni,-ssse3,-sse4.1,-sse4.2,+sse4a", "sse4a"),
                ("qemu64,+pni,+ssse3,+sse4.1,+sse4.2,+sse4a", "enabled"),
            ):
                subprocess.run([qemu, "-cpu", cpu, program, expected], check=True, timeout=30)
        if level == "3":
            asm = subprocess.check_output(["objdump", "-d", program], text=True)
            sections = re.split(r"(?m)^\s*[0-9a-f]+ <([^>]+)>:\s*$", asm)
            for name, mnemonic in [
                ("sat", "paddusb"),
                ("wrap8", "paddb"),
                ("wrap16", "paddw"),
                ("wrap32", "paddd"),
                ("sat16", "paddsw"),
                ("reverse", "pshufd|shufps"),
            ]:
                kernel, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                           if symbol == f"simd_check_{name}")
                assert re.search(rf"\b(?:{mnemonic})\b", kernel), (name, kernel)
                assert re.search(r"\b(?:movdqu|movups|movupd)\b", kernel), kernel
                assert not re.search(r"\bcallq?\b", kernel), kernel

            kernel, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                       if symbol == "simd_check_extrq")
            assert "llmlang_source_" not in kernel, kernel
            assert re.search(r"\bextrq\s+%xmm", kernel), kernel
            raw, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                    if symbol == "simd_check_extrq_raw")
            assert re.search(r"\bextrq\s+%xmm", raw), raw
            assert not re.search(r"\b(?:j[a-z]+|callq?|cpuid)\b", raw), raw

            for name, mnemonic in [("crc", "crc32"), ("multiply", "pmulld"), ("shuffle_bytes", "pshufb")]:
                kernel, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                           if symbol == f"simd_check_{name}")
                assert re.search(rf"\b{mnemonic}\b", kernel), (name, kernel)

            kernel, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                       if symbol == "simd_check_horizontal_add")
            for mnemonic in ("haddpd", "addpd", "stmxcsr", "ldmxcsr"):
                assert re.search(rf"\b{mnemonic}\b", kernel), kernel


    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    after_lowering = client.call("verify_workspace", scope(workspace))["report"]["report"]
    assert after_lowering["primitive_boundaries"] == report["primitive_boundaries"]
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "simd-unmodeled-proof", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        {"op": "put_contract", "id": "prove", "rules": [{"kind": "ensures", "predicate": True}]},
        {"op": "put_function", "id": "unproved", "signature": "(value: U8) -> Vector<U8,16>",
         "canonical_body": "{ libm::simd_splat_u8x16(value) }", "provided_contract": local("prove")},
    ]))
    rejected = client.call("commit_workspace", scope(applied), succeeds=False)
    assert rejected["verification"]["report"]["report"]["status"] == "UNSUPPORTED", rejected

    workspace = client.call("create_package", {"name": "builtin", "language_version": "1.5.7.0.0"})
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "unregistered-simd", [
        {"op": "set_version", "version": "test-unregistered-simd", "expected_version": None},
        {"op": "put_contract", "id": "other_contract", "rules": [{"kind": "requires", "predicate": True}]},
        {"op": "put_function", "id": "wrapper", "signature": "(value: U8) -> Vector<U8,16>",
         "arch": "x86_64", "os": "linux", "canonical_body": "{ builtin__simd_splat_u8x16(value) }",
         "provided_contract": local("other_contract")},
        {"op": "put_interface", "id": "api", "name": "builtin.simd_splat_u8x16",
         "public_contract": local("other_contract")},
        {"op": "bind", "interface": local("api"), "implementation": local("wrapper"),
         "arch": "x86_64", "os": "linux", "expected_implementation": None},
    ]))
    rejected = client.call("commit_workspace", scope(applied), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    failures = rejected["verification"]["failures"]
    assert any(row["kind"] == "primitive-conformance"
               and row["function"]["impl_hash"] == applied["identities"]["wrapper"] for row in failures), rejected


def check_native_concurrency(client, directory, capture, executable):
    run_timing.scenario(check_atomics, client, directory, capture, executable)
    run_timing.scenario(check_host_threads, client, directory, executable)


def exercise(executable, directory, qemu=None, suite="all"):
    compiler = Path(directory, "rustc")
    capture = Path(directory, "captured.rs")
    compile_tmp = Path(directory, "compiler-tmp")
    compile_tmp.mkdir()
    compiler.write_text(
        f"#!{sys.executable}\n"
        "import os, sys\n"
        "from pathlib import Path\n"
        "source = Path(sys.argv[-1]).resolve()\n"
        "assert source.parent.parent == Path(os.environ['TMPDIR']).resolve()\n"
        "Path(os.environ['LLMLANG_CAPTURE']).write_bytes(source.read_bytes())\n"
        "compiler = os.environ['LLMLANG_REAL_RUSTC']\n"
        "os.execv(compiler, [compiler, *sys.argv[1:]])\n",
        encoding="utf-8",
    )
    compiler.chmod(0o700)
    os.environ["LLMLANG_REAL_RUSTC"] = shutil.which(os.environ.get("RUSTC", "rustc"))
    os.environ["LLMLANG_CAPTURE"] = str(capture)
    os.environ["RUSTC"] = str(compiler)
    os.environ["TMPDIR"] = str(compile_tmp)

    builtin = PACKAGES / "builtin"
    dependency = PACKAGES / "linux.syscalls"
    stdlib = PACKAGES / "stdlib-0.6.4"
    original_dependencies = {
        path: read_package(path)
        for path in (builtin, dependency, LINUX_CONSTANTS, stdlib, PACKAGES / "stdlib-0.6.0",
                     PACKAGES / "stdlib", PACKAGES / "stdlib-0.7.0")
    }
    state = Path(directory, "state")
    unavailable_python = Path(directory, "unavailable-python")
    if suite == "concurrency":
        with server(executable, state, unavailable_python) as client:
            check_native_concurrency(client, directory, capture, executable)
        assert all(read_package(path) == original for path, original in original_dependencies.items())
        return

    with server(executable, state, unavailable_python) as client:
        hello = EXAMPLES / "0001-hello-world"
        echo_args = EXAMPLES / "0002-echo"
        calculator = EXAMPLES / "0003-calculator"
        syscall_hello = EXAMPLES / "0009-syscall-hello-world"
        balance_transfer = EXAMPLES / "0010-balance-transfer"
        programs = sorted(EXAMPLES.glob("000[4-8]-syscall-*"))
        assert len(programs) == 5
        missing = client.call("import_package", {"path": str(dependency)}, succeeds=False)
        assert missing["code"] == "MissingDependency", missing
        run_timing.scenario(check_libm, client, directory, qemu)
        for package in [builtin, dependency, stdlib, hello, echo_args, calculator, syscall_hello,
                        balance_transfer, *programs]:
            before = read_package(package)
            manifest = json.loads(before["manifest.json"])
            assert manifest["profile"] == "llmlang.spg.tables.v11"
            assert manifest["language_version"] == "1.5.7.0.0"
            assert all("profile" not in row and "typedSignature" not in row
                       for row in json.loads(before["contracts.json"]))
            assert re.fullmatch(r"[0-9a-f]{64}", manifest["language_component_registry_digest"])
            assert before["functions.dump"].startswith(b"LLSPG\x0b\r\n")
            assert all(row["functionSignatureContent"].startswith(("(", "<"))
                       for row in json.loads(before["function_signatures.json"]))
            imported = client.call("import_package", {"path": str(package)})
            assert imported["verification_status"] == "unchecked"
            build = client.call("build_package", {
                "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
            })
            assert build["verification_status"] == "unchecked"
            artifact = Path(build["artifact"])
            assert artifact.is_file() and artifact.is_relative_to(Path(directory, "state", "artifacts"))
            generated_source = capture.read_text()
            generated = set(NATIVE_EXPORT.findall(generated_source))
            assert not list(compile_tmp.iterdir()), "temporary source directory survived the build"
            assert read_package(package) == before, package
            if package in (builtin, dependency, stdlib):
                assert "debug_artifact" not in build, build
            else:
                freestanding = package.name in {
                    "0006-syscall-pipe-poll", "0008-syscall-tcp-echo", "0009-syscall-hello-world",
                }
                assert ("#![no_std]" in generated_source) == freestanding, package
                run_timing.scenario(check_executable, artifact, Path(build["debug_artifact"]), freestanding)
            if package == builtin:
                assert artifact.suffix == ".rlib" and not generated
                run_timing.scenario(check_builtin, artifact, build["exports"], directory)
                builtin_symbols = build["exports"]
                declared = selected_exports(before)
                builtin_exports = {name: declared[name] for name in builtin_symbols}
                source_exports = {name: impl for name, impl in declared.items() if name not in builtin_symbols}
                assert len(declared) == 92 and len(source_exports) == 32
                assert "builtin.sqrt_f64" in builtin_exports and "builtin.len" in source_exports
                syscall_impl = builtin_exports["builtin.syscall"]
                assert not any(name.startswith("builtin.simd_") for name in declared)
                hosted_io = {source_exports[f"builtin.file_{operation}"]
                             for operation in ("open", "read", "write", "seek", "close")}
                assert {row["implHash"] for row in json.loads(before["bindings.json"])
                        if (row["arch"], row["os"]) == ("x86_64", "linux")} == {syscall_impl} | hosted_io
                functions = {row["implHash"]: row["canonicalBody"]
                             for row in json.loads(before["functions.json"])}
                ordinary = {name for name, impl in declared.items() if "builtin__" not in functions[impl]}
                assert not ordinary
                continue

            reachable_builtin = {name for name, symbol in builtin_symbols.items()
                                 if re.search(rf"\bfn {symbol}\s*(?:<[^>]+>\s*)?\(", generated_source)}
            if package == dependency:
                syscall_snapshot = imported["snapshot_id"]
                assert {(row["arch"], row["os"]) for row in json.loads(before["bindings.json"])} == {("x86_64", "linux")}
                assert reachable_builtin == {"builtin.syscall"}
                raw_functions = json.loads((package / "functions.json").read_bytes())
                assert len(raw_functions) == 358
                assert all(row["canonicalBody"].startswith("{\n")
                           for row in raw_functions)
                assert all("builtin::syscall(" in row["canonicalBody"]
                           for row in raw_functions)
                assert all("builtin__" not in row["canonicalBody"] for row in raw_functions)
                obligations = json.loads((package / "verification_obligations.json").read_bytes())
                assert {row["callerImplHash"] for row in obligations
                        if row["calleeImplHash"] == syscall_impl} == {
                    row["implHash"] for row in raw_functions}
                builtin_trap = builtin_exports["builtin.trap"]
                restorer, = (row["implHash"] for row in raw_functions
                             if "builtin::trap()" in row["canonicalBody"])
                extra, = (row for row in obligations if row["calleeImplHash"] != syscall_impl)
                assert (extra["callerImplHash"], extra["calleeImplHash"]) == (restorer, builtin_trap)
                assert artifact.suffix == ".rlib"
                assert len(generated) == 355
                assert {"rt_sigreturn", "vfork", "uretprobe"}.isdisjoint(generated)
                run_timing.scenario(check_syscall_words, artifact, build["exports"], directory)
                linux_exports = selected_exports(before)
                continue

            if package == stdlib:
                assert artifact.suffix == ".rlib"
                assert not generated and not reachable_builtin
                assert "stdlib.write_bytes" not in selected_exports(before)
                run_timing.scenario(check_stdlib_io, client, directory, build)
                run_timing.scenario(check_stdlib_source, artifact, build["exports"], directory)
                stdlib_exports = selected_exports(before)
                continue

            functions = {row["implHash"]: row for row in json.loads(before["functions.json"])}
            main_binding, = json.loads(before["bindings.json"])
            main = functions[main_binding["implHash"]]
            assert (main_binding["arch"], main_binding["os"]) == ("", "")
            assert selected_exports(before) == {f"{package.name}.main": main["implHash"]}
            body = main["canonicalBody"]
            assert isinstance(body, str) and body.startswith("{") and body.endswith("}")
            assert "builtin__" not in body
            assert "typedSignature" not in main
            signatures = json.loads((package / "function_signatures.json").read_bytes())
            signature = next(row for row in signatures
                             if row["functionSignatureHash"] == main["functionSignatureHash"])
            assert signature["functionSignatureContent"].endswith(" -> ExitStatus")
            obligations = json.loads((package / "verification_obligations.json").read_bytes())
            assert all(row["callerImplHash"] in functions for row in obligations)
            obligations = [row for row in obligations if row["kind"] == "call_compatibility"]
            main_obligations = [row for row in obligations if row["callerImplHash"] == main["implHash"]]
            if package == balance_transfer:
                assert len(obligations) == len(main_obligations) + 1
            else:
                assert obligations == main_obligations
            main_object = read_object(
                client, f"llmlang://snapshot/{imported['snapshot_id']}/object/functions/{main['implHash']}",
            )
            assert main_object["row"]["canonical_body"] == body
            assert {link["uri"].rsplit("/", 1)[-1].replace("%3A", ":")
                    for link in main_object["outgoing"] if link["relation"] == "Callee"} == {
                        row["calleeImplHash"] for row in main_obligations
                    }
            callee_pins = {row["calleeImplHash"] for row in main_obligations}
            linux_calls = {name.rsplit(".", 1)[-1] for name, impl in linux_exports.items()
                           if impl in callee_pins}
            builtin_calls = {name for name, impl in builtin_exports.items() if impl in callee_pins}
            source_calls = {name for name, impl in source_exports.items()
                            if name not in builtin_exports and impl in callee_pins}
            assert source_calls == {
                f"builtin.{name}" for name in re.findall(r"\bbuiltin::(\w+)\(", body)
                if f"builtin.{name}" not in builtin_exports
            }, (package, source_calls)
            stdlib_calls = {name for name, impl in stdlib_exports.items() if impl in callee_pins}
            assert stdlib_calls == {f"stdlib.{name}" for name in re.findall(r"\bstdlib::(\w+)\(", body)}
            local_calls = callee_pins & functions.keys()
            assert (len(linux_calls) + len(builtin_calls) + len(source_calls) + len(stdlib_calls) + len(local_calls)
                    == len(callee_pins)), (package, obligations)
            reachable_linux = linux_calls
            assert generated == reachable_linux, (package, generated, reachable_linux)
            expected_builtin = builtin_calls | ({"builtin.syscall"} if reachable_linux else set())
            assert reachable_builtin == expected_builtin, (package, reachable_builtin, expected_builtin)
            payload = bytes(range(256)) * 83 + b"\x00\xff"
            if package == hello:
                assert callee_pins == {builtin_exports["builtin.write"]}
                check_native_edits(client, imported["snapshot_id"], main, before,
                                   builtin_exports["builtin.write"])
            elif package == syscall_hello:
                assert callee_pins == {linux_exports["linux.syscalls.write"], source_exports["builtin.len"]}
                run_timing.scenario(check_syscall_contracts, client, syscall_snapshot, imported["snapshot_id"], main, linux_exports)
            if package in (hello, syscall_hello):
                assert execute(artifact) == (0, b"Hello, world!\n")
                assert execute(artifact, "ignored", data=b"ignored") == (0, b"Hello, world!\n")
                with open("/dev/full", "wb") as full:
                    assert execute(artifact, stdout=full) == (1, None)
                read_end, write_end = os.pipe()
                os.close(read_end)
                try:
                    assert execute(artifact, stdout=write_end) == (1, None)
                finally:
                    os.close(write_end)
            elif package == echo_args:
                assert linux_calls == {"write"}
                assert source_calls == {"builtin.join", "builtin.push", "builtin.len"}
                assert execute(artifact) == (0, b"\n")
                assert execute(artifact, b"\xff", b"", "two words") == (0, b"\xff  two words\n")
            elif package == calculator:
                assert linux_calls == {"read", "write"} and len(local_calls) == 4
                run_timing.scenario(check_calculator, artifact)
            elif package == balance_transfer:
                assert builtin_calls == {"builtin.write"}
                assert stdlib_calls == {"stdlib.is_ascii_digit", "stdlib.is_empty", "stdlib.and_then"}
                assert not linux_calls
                assert len(local_calls) == 3 and main["implHash"] not in local_calls
                run_timing.scenario(check_balance_transfer, artifact)
            elif package.name == "0004-syscall-echo":
                read_impl = linux_exports["linux.syscalls.read"]
                wrapper = next(link for link in main_object["outgoing"]
                               if link["relation"] == "Callee"
                               and link["uri"].rsplit("/", 1)[-1].replace("%3A", ":") == read_impl)
                wrapper_object = read_object(client, wrapper["uri"])
                assert any(link["relation"] == "Callee"
                           and link["uri"].rsplit("/", 1)[-1].replace("%3A", ":") == syscall_impl
                           for link in wrapper_object["outgoing"])
                assert execute(artifact) == (0, b"")
                assert execute(artifact, data=payload) == (0, payload)
                read_end, write_end = os.pipe()
                os.close(read_end)
                try:
                    assert execute(artifact, data=b"broken output", stdout=write_end, errno=32) == (1, None)
                finally:
                    os.close(write_end)
            elif package.name == "0005-syscall-copy":
                path = Path(directory, "source")
                path.write_bytes(payload)
                dest = Path(directory, "destination")
                assert execute(artifact, path, dest) == (0, b"")
                assert dest.read_bytes() == payload
                assert execute(artifact, path, dest, errno=17) == (1, b"")
                assert dest.read_bytes() == payload
                assert execute(artifact, path, Path(directory, "missing", "destination"), errno=2) == (1, b"")
                limited = Path(directory, "limited")
                assert execute(artifact, path, limited, errno=27, preexec_fn=limit_file_size) == (1, b"")
                assert limited.read_bytes() == payload[:FILE_LIMIT]
                path.write_bytes(b"")
                empty = Path(directory, "empty")
                assert execute(artifact, path, empty) == (0, b"")
                assert empty.read_bytes() == b""
            elif package.name == "0007-syscall-child":
                assert execute(artifact) == (23, b"")
            elif package.name == "0008-syscall-tcp-echo":
                assert execute(artifact) == (0, b"LLMLang TCP echo\x00\xff\n")
            else:
                assert execute(artifact) == (0, b"")
        run_timing.scenario(check_source_stdlib_io, client, directory, capture, PACKAGES / "stdlib")
        run_timing.scenario(check_simd, client, directory, capture, qemu)
        if suite == "all":
            check_native_concurrency(client, directory, capture, executable)
        assert all(read_package(path) == original for path, original in original_dependencies.items())
    run_timing.scenario(check_retired_simd_consumer, executable, directory)
    run_timing.scenario(check_stdlib_v11_upgrade, executable, Path(directory), sys.executable)
    run_timing.scenario(check_syscall_file_abi, executable, Path(directory), sys.executable)
    run_timing.scenario(check_managed_balance_transfer, executable, Path(directory), sys.executable)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--qemu", help="Run the SIMD artifact with SSE4a enabled and disabled")
    parser.add_argument("--suite", choices=("all", "packages", "concurrency"), default="all",
                        help="Run the whole suite, the package checks, or the native concurrency checks")
    args = parser.parse_args()
    label = "native-build-e2e" if args.suite == "all" else f"native-build-e2e-{args.suite}"
    with run_timing.run(label), tempfile.TemporaryDirectory() as directory:
        exercise(args.server.resolve(), directory, args.qemu, args.suite)
    if args.suite == "all":
        print("Native package build, reachability, execution, and read-only package checks passed")
    else:
        print(f"Native MCP suite passed ({args.suite})")
