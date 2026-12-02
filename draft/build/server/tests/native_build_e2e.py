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

DRAFT = Path(__file__).resolve().parents[3]
EXAMPLES = DRAFT / "examples"
PACKAGES = DRAFT / "packages"
NATIVE_EXPORT = re.compile(r"pub unsafe fn llmlang_syscall_(\w+)__[0-9a-f]{64}\s*\(")
FILE_LIMIT = 4096
CLI_CASES = (
    DRAFT.parent / "research/language-design/PROTOTYPES/CLI-WORKLOADS-01/run.py"
)


def read_package(path):
    return {file.name: file.read_bytes() for file in sorted(path.iterdir())}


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


def check_libm(client, directory):
    package = PACKAGES / "libm"
    original = read_package(package)
    primitives = client.call("import_package", {"path": str(PACKAGES / "builtin")})
    imported = client.call("import_package", {"path": str(package)})
    built = client.call("build_package", {
        "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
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
    exports = built["exports"]
    assert set(exports) == {f"libm.{name}" for name in names | aliases.keys()}, exports
    implementations = selected_exports(original)
    for alias, operation in aliases.items():
        assert implementations[f"libm.{alias}"] == implementations[f"libm.{operation}"]
        assert exports[f"libm.{alias}"] == exports[f"libm.{operation}"]
    harness = Path(directory, "libm-test.rs")
    small_float_cases = (Path(__file__).parent / "fixtures/libm_small_float.rs").read_text(encoding="utf-8")
    imports = "\n".join(f"use llmlang_native::{exports[f'libm.{name}']} as {name};"
                        for name in sorted(names) if not name.endswith("_f80"))
    harness.write_text(imports + """
fn main() {
    check_f32();
    check_small_floats();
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

    workspace = client.call("create_package", {"name": "mathcheck", "language_version": "1.5.7.0.0"})
    edits = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "use-libm", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "libm", "snapshot_id": imported["snapshot_id"],
         "expected_snapshot_id": None},
        {"op": "pin_dependency", "name": "builtin", "snapshot_id": primitives["snapshot_id"],
         "expected_snapshot_id": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
         "canonical_body": """{
    let root: F64 = libm::sqrt_f64(libm::fabs(-9.0));
    let input: U32 = 0x4180_0000u32;
    let narrow: F32 = libm::sqrtf(builtin::from_bits_f32(input));
    let half: F16 = libm::sqrtf16(builtin::from_bits_f16(0x4400u16));
    let tiny: F8E4M3FN = libm::ceil_e4m3fn(builtin::from_f32_e4m3fn(1.5));
    let wide: F8E5M2 = libm::round_ties_even_e5m2(builtin::from_f64_e5m2(2.5));
    if root == 3.0 && narrow == 4.0 && builtin::to_f64_f16(half) == 2.0
        && builtin::to_bits_e4m3fn(tiny) == 0x40u8 && builtin::to_f32_e5m2(wide) == 2.0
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
    unpin = {"op": "unpin_dependency", "name": dependency, "expected_snapshot_id": pin}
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
    assert len(boundaries) == 358 and len(facts) == 20
    assert sum(row["status"] == "UNMODELED" for row in boundaries.values()) == 338
    assert all(any("/man2/" in url for url in fact["entry"]["sources"]) for fact in facts.values())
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

    def rebind(version, predicate, name="write"):
        interface = f"linux.syscalls.{name}"
        implementation = exports[interface]
        return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, version, [
            {"op": "set_version", "version": version, "expected_version": "v6.12"},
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
        {"op": "pin_dependency", "name": "linux.syscalls", "snapshot_id": committed["snapshot_id"],
         "expected_snapshot_id": "v6.12"},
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


def check_simd(client, directory, capture):
    workspace = client.call("create_package", {"name": "simdcheck", "language_version": "1.5.7.0.0"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "plain", "rules": []}]
    for name in ("builtin", "stdlib"):
        dependency = client.call("import_package", {"path": str(PACKAGES / name)})
        operations.append({"op": "pin_dependency", "name": name, "snapshot_id": dependency["snapshot_id"],
                           "expected_snapshot_id": None})
    cases = [
        ("sat", "(a: ReadBlock<U8,16>, b: ReadBlock<U8,16>, out: WriteBlock<U8,16>) -> Unit", """{
    let x: Vector<U8,16> = stdlib::simd_load_u8x16(a);
    let y: Vector<U8,16> = builtin::simd_load_u8x16(b);
    stdlib::simd_store_u8x16(out, stdlib::simd_add_sat_u8x16(x, y))
}"""),
        ("reverse", "(source: ReadBlock<I32,4>, out: WriteBlock<I32,4>) -> Unit", """{
    let value = builtin::simd_load_i32x4(source);
    let reversed = builtin::simd_shuffle_i32x4(value, 0x1bu8);
    builtin::simd_store_i32x4(out, reversed)
}"""),
        ("crc", "(word: U32) -> U32", "{ builtin::simd_crc32c_u32(0u32, word) }"),
    ]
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
    ]:
        rejected = client.call("apply_change_set", apply_request(workspace["workspace_id"], 1, case, [
            {"op": "put_function", "id": case, "signature": signature, "canonical_body": source,
             "provided_contract": ids["plain"]},
        ]), succeeds=False)
        expected = "ValidationFailed" if case == "raw" else "InvalidArguments"
        assert rejected["code"] == expected, rejected
    report = client.call("verify_workspace", scope(applied))["report"]["report"]
    boundary = next(row for row in report["primitive_boundaries"] if row["primitive"] == "builtin__simd_add_sat_u8x16")
    assert boundary["status"] == "ASSUMED" and boundary["calls"], boundary
    store = next(row for row in report["primitive_boundaries"] if row["primitive"] == "builtin__simd_store_u8x16")
    assert "mutate_receiver" in store["primitive_contract"]["effects"], store
    load = next(row for row in report["primitive_boundaries"] if row["primitive"] == "builtin__simd_load_u8x16")
    assert "read_block" in load["primitive_contract"]["effects"], load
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
pub fn simd_check_reverse(input: &[i32; 4], out: &mut [i32; 4]) {
    reverse(input, out);
}
fn main() {
    let mut bytes = [0u8; 16];
    simd_check_sat(std::hint::black_box(&[250; 16]), &[10; 16], &mut bytes);
    assert_eq!(bytes, [255; 16]);
    let mut ints = [0i32; 4];
    simd_check_reverse(std::hint::black_box(&[3, 1, 4, 2]), &mut ints);
    assert_eq!(ints, [2, 4, 1, 3]);
    assert_eq!(crc(0x12345678), 0xfa745634);
}
""")
    for label, artifact, level in [("draft", built["artifact"], "0"), ("optimized", optimized, "3")]:
        program = Path(directory, f"simd-{label}")
        subprocess.run([rustc, "--edition=2021", "--extern", f"llmlang_native={artifact}",
                        "-C", f"opt-level={level}", harness, "-o", program], check=True, timeout=30)
        assert execute(program) == (0, b"")
        if level == "3":
            asm = subprocess.check_output(["objdump", "-d", program], text=True)
            sections = re.split(r"(?m)^\s*[0-9a-f]+ <([^>]+)>:\s*$", asm)
            for name, mnemonic in [("sat", "paddusb"), ("reverse", "pshufd|shufps")]:
                kernel, = (body for symbol, body in zip(sections[1::2], sections[2::2])
                           if symbol == f"simd_check_{name}")
                assert re.search(rf"\b(?:{mnemonic})\b", kernel), kernel
                assert re.search(r"\b(?:movdqu|movups|movupd)\b", kernel), kernel
                assert not re.search(r"\bcallq?\b", kernel), kernel

    workspace = client.call("open_workspace", {"snapshot_id": committed["snapshot_id"]})
    after_lowering = client.call("verify_workspace", scope(workspace))["report"]["report"]
    assert after_lowering["primitive_boundaries"] == report["primitive_boundaries"]
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "simd-unmodeled-proof", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        {"op": "put_contract", "id": "prove", "rules": [{"kind": "ensures", "predicate": True}]},
        {"op": "put_function", "id": "unproved", "signature": "(value: U8) -> Vector<U8,16>",
         "canonical_body": "{ builtin::simd_splat_u8x16(value) }", "provided_contract": local("prove")},
    ]))
    rejected = client.call("commit_workspace", scope(applied), succeeds=False)
    assert rejected["verification"]["report"]["report"]["status"] == "UNSUPPORTED", rejected

    workspace = client.call("create_package", {"name": "builtin", "language_version": "1.5.7.0.0"})
    applied = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "unregistered-simd", [
        {"op": "set_version", "version": "0.3.1", "expected_version": None},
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


def check_structure_records(executable, directory):
    """C03 acceptance: construct and read records through committed and built
    packages; observe declaration-ordered initializers, reverse-order cleanup
    after a failed path, move-once semantics for forbidden-Copy records; and
    compare the derived C layout with an independently compiled C fixture."""
    root = Path(directory, "record-state")

    def structure(op_id, name, fields, policy="structural"):
        return {"op": "put_structure", "id": op_id,
                "declaration": {"name": name, "fields": fields, "parents": [],
                                "field_access": "open", "copy_policy": policy},
                "representation_requirements": {"representation": "c"}}

    def function(op_id, signature, body):
        return [
            {"op": "put_contract", "id": f"{op_id}_contract", "rules": []},
            {"op": "put_function", "id": op_id, "signature": signature,
             "canonical_body": body, "provided_contract": local(f"{op_id}_contract")},
        ]

    def binding(op_id, function_id):
        return [
            {"op": "put_interface", "id": f"{op_id}_api", "name": f"probe.{op_id}",
             "public_contract": local(f"{op_id}_contract")},
            {"op": "bind", "interface": local(f"{op_id}_api"),
             "implementation": local(function_id), "expected_implementation": None},
        ]

    declarations = [
        structure("seal", "trace.Seal", [{"name": "id", "type": "I64"}], policy="forbidden"),
        structure("pair", "trace.Pair",
                  [{"name": "left", "type": "I64"}, {"name": "right", "type": "I64"}]),
        structure("hold", "trace.Hold",
                  [{"name": "first", "type": {"local": "seal"}},
                   {"name": "second", "type": {"local": "seal"}}]),
        # Internal and trailing padding, plus a nested case in the C fixture.
        structure("padded", "geom.Padded",
                  [{"name": "tag", "type": "U8"}, {"name": "whole", "type": "I64"},
                   {"name": "half", "type": "I16"}, {"name": "flag", "type": "Bool"}]),
        structure("nested", "geom.Nested",
                  [{"name": "flag", "type": "Bool"},
                   {"name": "inside", "type": {"local": "padded"}}]),
    ]
    bindings = [
        {"op": "bind_structure", "name": "trace.Seal", "structure": local("seal"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "trace.Pair", "structure": local("pair"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "trace.Hold", "structure": local("hold"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "geom.Padded", "structure": local("padded"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "geom.Nested", "structure": local("nested"),
         "expected_structure": None},
    ]
    # The effect marker: marked(n) aborts with the marker on stderr, so a
    # marker reached in the output proves everything sequenced before it ran.
    marked = [
        *function("marked", "(marker: I64) -> IoResult", """{
    let leak = [0u8];
    Err(leak[marker as Usize] as I32)
}"""),
        *binding("marked", "marked"),
    ]

    def author(client, name, extra):
        def qualify(operations):
            fixed = []
            for operation in operations:
                operation = json.loads(json.dumps(operation))
                if operation.get("op") == "put_interface":
                    operation["name"] = f"{name}.{operation['name'].split('.', 1)[1]}"
                fixed.append(operation)
            return fixed

        extra = qualify(extra)
        workspace = client.call("create_package", {"name": name, "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        applied = client.call("apply_change_set", apply_request(wid, 0, "declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            *declarations,
            *bindings,
        ]))
        revision = applied["revision"]
        applied = client.call("apply_change_set", apply_request(wid, revision, "functions", extra))
        report = client.call("verify_workspace", scope(workspace, applied["revision"]))["report"]
        assert report["ok"], (name, report)
        committed = client.call("commit_workspace", scope(workspace, applied["revision"]))
        return client.call("build_package", {"snapshot_id": committed["snapshot_id"],
                                             "target": "linux-x86_64"})

    success = marked + [
        # Declaration-ordered initializers: the second initializer reads the
        # member the first one initialized, so the aggregate values depend on
        # the order.
        *function("make_pair", "(a: I64) -> trace.Pair", """{
    let left = a;
    let right = left + 5;
    trace::Pair { left: left, right: right }
}"""),
        *binding("make_pair", "make_pair"),
        *function("read_sum", "(p: trace.Pair) -> I64", r"{ p.left + p.right }"),
        *binding("read_sum", "read_sum"),
        # A consuming operation over a forbidden-Copy record: the value moves
        # in exactly once and each component is destroyed once.
        *function("retire", "(s: trace.Seal) -> I64", r"{ s.id }"),
        *binding("retire", "retire"),
        *function("assemble", "(first: trace.Seal, second: trace.Seal) -> trace.Hold",
                  r"{ trace::Hold { first: first, second: second } }"),
        *binding("assemble", "assemble"),
        *function("main", "() -> ExitStatus", """{
    let pair = make_pair(5);
    let copy = pair;
    let total = read_sum(copy) + read_sum(pair);
    let seal = trace::Seal { id: 7 };
    let retired = retire(seal);
    let first = trace::Seal { id: 1 };
    let second = trace::Seal { id: 2 };
    let hold = assemble(first, second);
    let padded = geom::Padded { tag: 1, whole: 2, half: 3, flag: true };
    let nested = geom::Nested { flag: true, inside: padded };
    if total != 30 { marked(91); }
    if retired != 7 { marked(92); }
    if hold.first.id != 1 { marked(93); }
    if hold.second.id != 2 { marked(94); }
    if padded.whole != 2 { marked(95); }
    if nested.inside.half != 3 { marked(96); }
    0
}"""),
        *binding("main", "main"),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ]
    cleanup = marked + [
        *function("terminate", "(marker: I64) -> Never", """{
    marked(marker);
    loop {}
}"""),
        *binding("terminate", "terminate"),
        *function("discard", "(s: trace.Seal) -> I64", r"{ s.id }"),
        *binding("discard", "discard"),
        # The failure path consumes the initialized components in reverse
        # declaration order, exactly once, and proves the completed cleanup
        # with the terminal marker: the guards would abort with 78 and 79 if
        # either consuming operation had observed the wrong component.
        *function("checked", "(bad: Bool) -> trace.Hold", """{
    let first = trace::Seal { id: 1 };
    let second = trace::Seal { id: 2 };
    if bad {
        let after_second = discard(second);
        let after_first = discard(first);
        if after_second != 2 { marked(78); }
        if after_first != 1 { marked(79); }
        terminate(77);
    }
    trace::Hold { first: first, second: second }
}"""),
        *binding("checked", "checked"),
        *function("main", "() -> ExitStatus", """{
    let hold = checked(true);
    if hold.first.id == 1 {
        0
    } else {
        1
    }
}"""),
        *binding("main", "main"),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ]
    failed_init = marked + [
        # The failing initializer aborts at the second member; the first
        # initialized component is destroyed once and no later effect runs.
        *function("checked", "(divisor: I64) -> trace.Hold", """{
    let first = trace::Seal { id: 1 };
    let second = trace::Seal { id: 2 / divisor };
    trace::Hold { first: first, second: second }
}"""),
        *binding("checked", "checked"),
        *function("main", "() -> ExitStatus", """{
    let hold = checked(0);
    if hold.first.id == 1 {
        0
    } else {
        1
    }
}"""),
        *binding("main", "main"),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ]

    def panics_with(artifact, needle):
        result = subprocess.run([artifact], capture_output=True, timeout=10)
        assert result.returncode == 101, (artifact, result.returncode, result.stderr)
        stderr = result.stderr.decode()
        assert needle in stderr, (needle, stderr)

    with server(executable, root, "python3") as client:
        success = author(client, "records", success)
        assert execute(success["artifact"]) == (0, b""), "record construction and reads failed"
        cleanup = author(client, "records-cleanup", cleanup)
        # The cleanup run must show the terminal marker (77) and not the
        # diagnostic guards (78, 79).
        panics_with(cleanup["artifact"], "index is 77")
        failed = author(client, "records-failed-init", failed_init)
        # The failed-initializer run must show the division failure at the
        # failing initializer.
        panics_with(failed["artifact"], "divide by zero")

        # The derived C layout against an independently compiled fixture.
        layouts = success["structures"]
        padded = layouts["geom.Padded"]
        assert padded == {"alignment": 8, "size": 24, "stride": 24, "fields": [
            {"name": "tag", "offset": 0}, {"name": "whole", "offset": 8},
            {"name": "half", "offset": 16}, {"name": "flag", "offset": 18},
        ]}, padded
        nested = layouts["geom.Nested"]
        assert nested["fields"] == [
            {"name": "flag", "offset": 0}, {"name": "inside", "offset": 8},
        ] and (nested["size"], nested["alignment"]) == (32, 8), nested

        source = Path(directory, "layout-fixture.c")
        source.write_text(
            "#include <stddef.h>\n"
            "#include <stdint.h>\n"
            "#include <stdio.h>\n"
            "struct Padded { uint8_t tag; int64_t whole; int16_t half; _Bool flag; };\n"
            "struct Nested { _Bool flag; struct Padded inside; };\n"
            "int main(void) {\n"
            '    printf("size=%zu align=%zu stride=%zu\\n", sizeof(struct Padded),\n'
            "            _Alignof(struct Padded), sizeof(struct Padded));\n"
            '    printf("tag=%zu whole=%zu half=%zu flag=%zu\\n",\n'
            "            offsetof(struct Padded, tag), offsetof(struct Padded, whole),\n"
            "            offsetof(struct Padded, half), offsetof(struct Padded, flag));\n"
            '    printf("nested=%zu inside=%zu\\n", _Alignof(struct Nested),\n'
            "            offsetof(struct Nested, inside));\n"
            "    return 0;\n"
            "}\n",
            encoding="utf-8",
        )
        program = Path(directory, "layout-fixture")
        subprocess.run(["gcc", str(source), "-o", program], check=True, timeout=30)
        observed = subprocess.check_output([program], text=True, timeout=10)
        expected = (
            "size=24 align=8 stride=24\n"
            "tag=0 whole=8 half=16 flag=18\n"
            "nested=8 inside=8\n"
        )
        assert observed == expected, observed


HOLD_SLOT_SIGNATURE = '(self: {"self":"shared"}) -> I64'
CREDIT_SLOT_SIGNATURE = '(self: {"self":"exclusive"}, amount: I64) -> I64'
USE_SLOT_SIGNATURE = '(self: {"self":"owning"}) -> I64'


def check_dynamic_handles(client, directory):
    """C10 acceptance on the built artifact: two providers for one protocol
    through the same call-site shape, per-instance state, alternate
    selection, one provider over independent receivers, explicitly shared
    referenced state through two shared handles, and a consuming slot that
    consumes the owning handle once. Every wrong observation aborts with a
    distinct marker on stderr; a clean exit proves each dispatch selected
    its handle's exact provider and mutated its own receiver."""
    root = Path(directory, "dispatch")

    def function(op_id, signature, body, rules=None):
        return [
            {"op": "put_contract", "id": f"{op_id}_contract", "rules": rules or []},
            {"op": "put_function", "id": op_id, "signature": signature,
             "canonical_body": body,
             "provided_contract": local(f"{op_id}_contract")},
            {"op": "put_interface", "id": f"{op_id}_api", "name": f"probe.{op_id}",
             "public_contract": local(f"{op_id}_contract")},
            {"op": "bind", "interface": local(f"{op_id}_api"),
             "implementation": local(op_id), "expected_implementation": None},
        ]

    def qualify(name, operations):
        fixed = []
        for operation in json.loads(json.dumps(operations)):
            if operation.get("op") == "put_interface":
                operation["name"] = f"{name}.{operation['name'].split('.', 1)[1]}"
            fixed.append(operation)
        return fixed

    marked = function("marked", "(marker: I64) -> IoResult", """{
    let leak = [0u8];
    Err(leak[marker as Usize] as I32)
}""")

    # The driver bodies spell the implementation pin placeholders IMPL_A and
    # IMPL_B; the author loop substitutes the exact identities the protocol
    # batch computed.
    def driver_body(template, impl_a, impl_b):
        return template.replace("IMPL_A", impl_a[7:]).replace("IMPL_B", impl_b[7:])

    driver_bodies = {
        "grow_a": "{ let h = protocol_handle(\"IMPL_A\", held); return h.credit(3); }",
        "grow_b": "{ let h = protocol_handle(\"IMPL_B\", held); return h.credit(3); }",
        "independent": "{ let h1 = protocol_handle(\"IMPL_A\", first);"
                       " let h2 = protocol_handle(\"IMPL_A\", second);"
                       " let left = h1.credit(3);"
                       " let right = h2.credit(1);"
                       " left + right }",
        "shared_state": "{ let h1 = protocol_handle(\"IMPL_A\", &held);"
                        " let h2 = protocol_handle(\"IMPL_B\", &held);"
                        " let first = h1.hold();"
                        " let second = h2.hold();"
                        " first + second }",
        "consume": "{ let h = protocol_handle(\"IMPL_A\", held); return h.use_up(); }",
    }
    driver_signatures = {
        "grow_a": "(held: probe.Account) -> I64",
        "grow_b": "(held: probe.Account) -> I64",
        "independent": "(first: probe.Account, second: probe.Account) -> I64",
        "shared_state": "(held: probe.Account) -> I64",
        "consume": "(held: probe.Account) -> I64",
    }

    def author(client, name):
        workspace = client.call("create_package", {"name": name, "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        applied = client.call("apply_change_set", apply_request(wid, 0, "declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_state_contract", "id": "account_contract", "kind": "structure",
             "state_signature": {
                 "roles": [{"name": "self", "shape": {"fields": [
                     {"name": "balance", "type": "I64"}]}}],
                 "compatibility": "static"},
             "rules": [{"kind": "invariant",
                        "predicate": "self.balance >= 0 && self.balance <= 1000000000",
                        "check_boundary": "operation_exit"}]},
            {"op": "put_structure", "id": "account",
             "declaration": {"name": "probe.Account",
                             "fields": [{"name": "balance", "type": "I64"}],
                             "parents": [], "field_access": "owner",
                             "copy_policy": "structural"},
             "contract_hash": local("account_contract"),
             "representation_requirements": {}},
            {"op": "bind_structure", "name": "probe.Account",
             "structure": local("account"), "expected_structure": None},
        ]))
        account = applied["identities"]["account"]
        revision = client.call("apply_change_set", apply_request(
            wid, applied["revision"], "version",
            [{"op": "set_version", "version": "1.1", "expected_version": "1"}]))["revision"]
        protocol = client.call("apply_change_set", apply_request(wid, revision, "protocol", [
            {"op": "put_contract", "id": "hold_slot", "rules": [
                {"kind": "ensures", "predicate": "result >= 0"}]},
            {"op": "put_contract", "id": "credit_slot", "rules": [
                {"kind": "requires", "predicate": "amount >= 0"},
                {"kind": "requires", "predicate": "amount <= 1000"},
                {"kind": "ensures", "predicate": "result >= 0"}]},
            {"op": "put_contract", "id": "use_slot", "rules": [
                {"kind": "ensures", "predicate": "result >= 0"}]},
            {"op": "put_protocol", "id": "protocol", "name": "probe.Growth",
             "slots": [
                 {"name": "hold", "signature": HOLD_SLOT_SIGNATURE,
                  "public_contract": local("hold_slot")},
                 {"name": "credit", "signature": CREDIT_SLOT_SIGNATURE,
                  "public_contract": local("credit_slot")},
                 {"name": "use_up", "signature": USE_SLOT_SIGNATURE,
                  "public_contract": local("use_slot")},
             ]},
            {"op": "put_contract", "id": "provider_a_hold", "rules": [
                {"kind": "ensures", "predicate": "result >= 0"},
                {"kind": "ensures", "predicate": "result <= 1000000000"}]},
            {"op": "put_function", "id": "hold_a",
             "signature": "(self: &probe.Account) -> I64",
             "canonical_body": "{ self.balance }",
             "provided_contract": local("provider_a_hold")},
            {"op": "put_function", "id": "use_a",
             "signature": "(self: probe.Account) -> I64",
             "canonical_body": "{ let taken = self.balance; taken }",
             "provided_contract": local("provider_a_hold")},
            {"op": "put_contract", "id": "provider_a_credit", "rules": [
                {"kind": "requires", "predicate": "amount >= 0"},
                {"kind": "requires", "predicate": "amount <= 1000"},
                {"kind": "ensures", "predicate": "result >= 0"},
                {"kind": "ensures", "predicate": "result <= 1000000000"}]},
            {"op": "put_function", "id": "credit_a",
             "signature": "(self: &mut probe.Account, amount: I64) -> I64",
             "canonical_body":
                 "{ if self.balance <= 999999000 { self.balance = self.balance + amount; } self.balance }",
             "provided_contract": local("provider_a_credit")},
            {"op": "put_contract", "id": "provider_b_hold", "rules": [
                {"kind": "ensures", "predicate": "result >= 0"},
                {"kind": "ensures", "predicate": "result <= 1000000000"}]},
            {"op": "put_function", "id": "hold_b",
             "signature": "(self: &probe.Account) -> I64",
             "canonical_body": "{ let value = self.balance; value }",
             "provided_contract": local("provider_b_hold")},
            {"op": "put_function", "id": "use_b",
             "signature": "(self: probe.Account) -> I64",
             "canonical_body": "{ self.balance - 0 }",
             "provided_contract": local("provider_b_hold")},
            {"op": "put_contract", "id": "provider_b_credit", "rules": [
                {"kind": "requires", "predicate": "amount >= 0"},
                {"kind": "requires", "predicate": "amount <= 1000"},
                {"kind": "ensures", "predicate": "result >= 0"},
                {"kind": "ensures", "predicate": "result <= 1000000000"}]},
            {"op": "put_function", "id": "credit_b",
             "signature": "(self: &mut probe.Account, amount: I64) -> I64",
             "canonical_body":
                 "{ if self.balance + amount + amount <= 1000000000 { self.balance = self.balance + amount + amount; } self.balance }",
             "provided_contract": local("provider_b_credit")},
            {"op": "put_protocol_implementation", "id": "impl_a",
             "protocol": local("protocol"), "structure": account,
             "providers": {"hold": local("hold_a"), "credit": local("credit_a"),
                           "use_up": local("use_a")}},
            {"op": "put_protocol_implementation", "id": "impl_b",
             "protocol": local("protocol"), "structure": account,
             "providers": {"hold": local("hold_b"), "credit": local("credit_b"),
                           "use_up": local("use_b")}},
        ]))
        impl_a = protocol["identities"]["impl_a"]
        impl_b = protocol["identities"]["impl_b"]
        revision = client.call("apply_change_set", apply_request(
            wid, protocol["revision"], "version-2",
            [{"op": "set_version", "version": "1.2", "expected_version": "1.1"}]))["revision"]
        drivers = [
            *marked,
            *function("make_account", "(amount: I64) -> probe.Account", """{
    if amount < 0 { return probe::Account { balance: 0 }; }
    if amount > 1000000000 { return probe::Account { balance: 1000000000 }; }
    return probe::Account { balance: amount };
}"""),
        ]
        for op_id in ("grow_a", "grow_b", "independent", "shared_state", "consume"):
            drivers.extend(function(
                op_id,
                driver_signatures[op_id],
                driver_body(driver_bodies[op_id], impl_a, impl_b),
            ))
        # The entry point observes every runtime behavior; any wrong value
        # aborts with its marker on stderr.
        drivers.extend(function("main", "() -> ExitStatus", """{
    let a = make_account(1);
    let first = grow_a(a);
    if first != 4 { marked(71); }
    let b = make_account(1);
    let second = grow_b(b);
    if second != 7 { marked(72); }
    let left = make_account(1);
    let right = make_account(1);
    let both = independent(left, right);
    if both != 6 { marked(73); }
    let shared = make_account(1);
    let observed = shared_state(shared);
    if observed != 2 { marked(74); }
    let consumed = make_account(1);
    let used = consume(consumed);
    if used != 1 { marked(75); }
    0
}"""))
        drivers.append({"op": "set_entry_point",
                        "implementation": local("main"), "expected_implementation": None})
        applied = client.call("apply_change_set", apply_request(
            wid, revision, "drivers", qualify(name, drivers)))
        report = client.call("verify_workspace", scope(workspace, applied["revision"]))["report"]
        assert report["ok"], (name, report)
        committed = client.call("commit_workspace", scope(workspace, applied["revision"]))
        built = client.call("build_package", {"snapshot_id": committed["snapshot_id"],
                                              "target": "linux-x86_64"})
        artifact = Path(built["artifact"])
        assert set(built["protocol_implementations"]) == {impl_a, impl_b}, built
        return artifact

    artifact = author(client, "dispatch")
    assert execute(artifact) == (0, b"")



def check_inherited_records(executable, directory):
    """C08 acceptance: ordered parent subobjects on the built artifact —
    qualified access reaches the diamond's distinct base slots, a unique
    inherited name resolves unqualified, teardown observes the reverse order
    (own fields first, then the parents), construction fails partway through
    the parent initializers, and the derived C layout keeps two separate
    base subobjects, compared against an independently compiled C fixture."""
    root = Path(directory, "inherit-state")

    def structure(op_id, name, fields, parents):
        return {"op": "put_structure", "id": op_id,
                "declaration": {"name": name, "fields": fields, "parents": parents,
                                "field_access": "open", "copy_policy": "structural"},
                "representation_requirements": {"representation": "c"}}

    def function(op_id, signature, body):
        return [
            {"op": "put_contract", "id": f"{op_id}_contract", "rules": []},
            {"op": "put_function", "id": op_id, "signature": signature,
             "canonical_body": body, "provided_contract": local(f"{op_id}_contract")},
            {"op": "put_interface", "id": f"{op_id}_api", "name": f"probe.{op_id}",
             "public_contract": local(f"{op_id}_contract")},
            {"op": "bind", "interface": local(f"{op_id}_api"),
             "implementation": local(op_id), "expected_implementation": None},
        ]

    def binding(op_id, function_id):
        return [
            {"op": "put_interface", "id": f"{op_id}_api", "name": f"probe.{op_id}",
             "public_contract": local(f"{op_id}_contract")},
            {"op": "bind", "interface": local(f"{op_id}_api"),
             "implementation": local(function_id), "expected_implementation": None},
        ]

    declarations = [
        structure("base", "trace.Base", [{"name": "id", "type": "I64"}], []),
        # A second field keeps Mark's type identity distinct from Base's: the
        # structural identity covers member kinds only, and one layout
        # descriptor per type and target profile would otherwise collide.
        structure("mark", "trace.Mark",
                  [{"name": "tag", "type": "I64"}, {"name": "kind", "type": "Bool"}], []),
        structure("left", "trace.Left",
                  [{"name": "extra", "type": "I64"}],
                  [{"name": "d", "struct_impl_hash": {"local": "base"}},
                   {"name": "m", "struct_impl_hash": {"local": "mark"}}]),
        structure("right", "trace.Right",
                  [{"name": "extra", "type": "I64"}],
                  [{"name": "d", "struct_impl_hash": {"local": "base"}}]),
        structure("child", "trace.Child",
                  [{"name": "own", "type": "I64"}],
                  [{"name": "left", "struct_impl_hash": {"local": "left"}},
                   {"name": "right", "struct_impl_hash": {"local": "right"}}]),
    ]
    bindings = [
        {"op": "bind_structure", "name": "trace.Base", "structure": local("base"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "trace.Mark", "structure": local("mark"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "trace.Left", "structure": local("left"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "trace.Right", "structure": local("right"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "trace.Child", "structure": local("child"),
         "expected_structure": None},
    ]
    # The effect marker: marked(n) aborts with the marker on stderr, so a
    # marker reached in the output proves everything sequenced before it ran.
    marked = [
        *function("marked", "(marker: I64) -> IoResult", """{
    let leak = [0u8];
    Err(leak[marker as Usize] as I32)
}"""),
    ]

    def author(client, name, extra):
        def qualify(operations):
            fixed = []
            for operation in operations:
                operation = json.loads(json.dumps(operation))
                if operation.get("op") == "put_interface":
                    operation["name"] = f"{name}.{operation['name'].split('.', 1)[1]}"
                fixed.append(operation)
            return fixed

        extra = qualify(extra)
        workspace = client.call("create_package", {"name": name, "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        applied = client.call("apply_change_set", apply_request(wid, 0, "declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            *declarations,
            *bindings,
        ]))
        revision = applied["revision"]
        applied = client.call("apply_change_set", apply_request(wid, revision, "functions", extra))
        report = client.call("verify_workspace", scope(workspace, applied["revision"]))["report"]
        assert report["ok"], (name, report)
        committed = client.call("commit_workspace", scope(workspace, applied["revision"]))
        return client.call("build_package", {"snapshot_id": committed["snapshot_id"],
                                             "target": "linux-x86_64"})

    success = marked + [
        # Parent initialization is explicit and declaration-ordered: the
        # factory moves the parent subobjects into the literal first.
        *function("make_child",
                  "(id: I64, tag: I64, left_extra: I64, right_id: I64, right_extra: I64, own: I64) -> trace.Child",
                  """{
    let left = trace::Left { d: trace::Base { id: id }, m: trace::Mark { tag: tag, kind: true }, extra: left_extra };
    let right = trace::Right { d: trace::Base { id: right_id }, extra: right_extra };
    trace::Child { left: left, right: right, own: own }
}"""),
        # Teardown of the whole value observes every part exactly once in
        # the reverse order: the own field first, then the parents and their
        # base subobjects; the guards prove which slot each read took.
        *function("retire", "(child: trace.Child) -> I64", """{
    let own = child.own;
    let right_extra = child.right.extra;
    let right_id = child.right.d.id;
    let left_extra = child.left.extra;
    let left_id = child.left.d.id;
    let left_tag = child.tag;
    if own != 3 { marked(78); }
    if right_extra != 5 { marked(79); }
    if right_id != 4 { marked(80); }
    if left_extra != 2 { marked(81); }
    if left_id != 1 { marked(82); }
    if left_tag != 9 { marked(83); }
    0
}"""),
        *function("main", "() -> ExitStatus", """{
    let child = make_child(1, 9, 2, 4, 5, 3);
    // Qualified access reaches the diamond's distinct base slots.
    if child.left.d.id != 1 { marked(91); }
    if child.right.d.id != 4 { marked(92); }
    if child.left.d.id + child.right.d.id != 5 { marked(93); }
    // A unique inherited name resolves without qualification.
    if child.tag != 9 { marked(94); }
    let retired = retire(child);
    if retired != 0 { marked(95); }
    0
}"""),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ]
    cleanup = marked + [
        # The failure path consumes the initialized parts in reverse
        # initialization order — the own field first, then the parents —
        # exactly once each; the guards would abort with 78 and 79 if either
        # consumption had observed the wrong part.
        *function("checked", "(bad: Bool) -> trace.Child", """{
    let left = trace::Left { d: trace::Base { id: 1 }, m: trace::Mark { tag: 9, kind: true }, extra: 2 };
    let right = trace::Right { d: trace::Base { id: 4 }, extra: 5 };
    if bad {
        let after_own = 3;
        let after_right = right.extra + right.d.id;
        let after_left = left.extra + left.d.id + left.m.tag;
        if after_own != 3 { marked(78); }
        if after_right != 9 { marked(79); }
        if after_left != 12 { marked(80); }
        terminate(77);
    }
    trace::Child { left: left, right: right, own: 3 }
}"""),
        *function("terminate", "(marker: I64) -> Never", """{
    marked(marker);
    loop {}
}"""),
        *function("main", "() -> ExitStatus", """{
    let child = checked(true);
    if child.own == 3 {
        0
    } else {
        1
    }
}"""),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ]
    failed_init = marked + [
        # The failing initializer aborts at the SECOND parent initializer:
        # construction got past the first parent and failed partway through
        # the parent initialization, before the own field.
        *function("checked", "(divisor: I64) -> trace.Child", """{
    let left = trace::Left { d: trace::Base { id: 1 }, m: trace::Mark { tag: 9, kind: true }, extra: 2 };
    let right = trace::Right { d: trace::Base { id: 1 / divisor }, extra: 5 };
    trace::Child { left: left, right: right, own: 3 }
}"""),
        *function("main", "() -> ExitStatus", """{
    let child = checked(0);
    if child.own == 3 {
        0
    } else {
        1
    }
}"""),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ]

    def panics_with(artifact, needle):
        result = subprocess.run([artifact], capture_output=True, timeout=10)
        assert result.returncode == 101, (artifact, result.returncode, result.stderr)
        stderr = result.stderr.decode()
        assert needle in stderr, (needle, stderr)

    with server(executable, root, "python3") as client:
        success = author(client, "inherit", success)
        assert execute(success["artifact"]) == (0, b""), "diamond construction and reads failed"
        cleanup = author(client, "inherit-cleanup", cleanup)
        # The cleanup run must show the terminal marker (77) and not the
        # diagnostic guards (78, 79, 80).
        panics_with(cleanup["artifact"], "index is 77")
        failed = author(client, "inherit-failed-init", failed_init)
        # The failed-initializer run must show the division failure at the
        # failing parent initializer.
        panics_with(failed["artifact"], "divide by zero")

        # The diamond's derived C layout: two distinct base subobjects plus
        # the own field, compared with the independently compiled fixture.
        layouts = success["structures"]
        child = layouts["trace.Child"]
        assert child == {"alignment": 8, "size": 56, "stride": 56, "fields": [
            {"name": "left", "offset": 0}, {"name": "right", "offset": 32},
            {"name": "own", "offset": 48},
        ]}, child

        source = Path(directory, "inherit-layout-fixture.c")
        source.write_text(
            "#include <stddef.h>\n"
            "#include <stdint.h>\n"
            "#include <stdio.h>\n"
            "struct Base { int64_t id; };\n"
            "struct Mark { int64_t tag; _Bool kind; };\n"
            "struct Left { struct Base d; struct Mark m; int64_t extra; };\n"
            "struct Right { struct Base d; int64_t extra; };\n"
            "struct Child { struct Left left; struct Right right; int64_t own; };\n"
            "int main(void) {\n"
            '    printf("size=%zu align=%zu stride=%zu\\n", sizeof(struct Child),\n'
            "            _Alignof(struct Child), sizeof(struct Child));\n"
            '    printf("left=%zu right=%zu own=%zu\\n",\n'
            "            offsetof(struct Child, left), offsetof(struct Child, right),\n"
            "            offsetof(struct Child, own));\n"
            '    printf("left_d=%zu left_m=%zu right_d=%zu\\n",\n'
            "            offsetof(struct Left, d), offsetof(struct Left, m),\n"
            "            offsetof(struct Right, d));\n"
            "    return 0;\n"
            "}\n",
            encoding="utf-8",
        )
        program = Path(directory, "inherit-layout-fixture")
        subprocess.run(["gcc", str(source), "-o", program], check=True, timeout=30)
        observed = subprocess.check_output([program], text=True, timeout=10)
        expected = (
            "size=56 align=8 stride=56\n"
            "left=0 right=32 own=48\n"
            "left_d=0 left_m=8 right_d=0\n"
        )
        assert observed == expected, observed


def check_c_abi_client(executable, directory):
    """C11: the structure ABI story against the supported native interop
    configuration (linux-x86_64). The committed package carries C-layout
    records; the server derives their size, alignment, and field offsets;
    an independently compiled C client - a separate gcc invocation sharing
    no generated code - re-derives the same layout from its own struct
    definitions and consumes the exchanged field values. The simulated
    coverage stays the C03 layout-table comparison; byte-level interchange
    is outside this slice because the structure edition exposes no raw-byte
    view of records (a documented gap)."""
    root = Path(directory, "abi-client")
    structure_declarations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_structure", "id": "padded",
         "declaration": {"name": "cabi.Padded",
                         "fields": [{"name": "tag", "type": "U8"},
                                    {"name": "whole", "type": "I64"},
                                    {"name": "half", "type": "I16"},
                                    {"name": "flag", "type": "Bool"}],
                         "parents": [], "field_access": "open",
                         "copy_policy": "structural"},
         "representation_requirements": {"representation": "c"}},
        {"op": "put_structure", "id": "nested",
         "declaration": {"name": "cabi.Nested",
                         "fields": [{"name": "flag", "type": "Bool"},
                                    {"name": "inside", "type": {"local": "padded"}}],
                         "parents": [], "field_access": "open",
                         "copy_policy": "structural"},
         "representation_requirements": {"representation": "c"}},
        {"op": "bind_structure", "name": "cabi.Padded", "structure": local("padded"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "cabi.Nested", "structure": local("nested"),
         "expected_structure": None},
    ]
    program = [
        {"op": "put_contract", "id": "main_contract", "rules": []},
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
         "canonical_body": """{
    let padded = cabi::Padded { tag: 42, whole: 1, half: 300, flag: true };
    let nested = cabi::Nested { flag: true, inside: padded };
    let mut report = builtin::to_owned("");
    builtin::push_str(report, &builtin::to_string(padded.tag as U64));
    builtin::push(report, ' ');
    builtin::push_str(report, &builtin::to_string(padded.whole as U64));
    builtin::push(report, ' ');
    builtin::push_str(report, &builtin::to_string(padded.half as U64));
    builtin::push(report, ' ');
    builtin::push_str(report, &builtin::to_string(nested.inside.tag as U64));
    builtin::push(report, ' ');
    builtin::push_str(report, &builtin::to_string(nested.inside.whole as U64));
    builtin::push(report, '\\n');
    let _ = builtin::write(1, &report);
    0
}""",
         "provided_contract": local("main_contract")},
        {"op": "put_interface", "id": "main_api", "name": "abi-client.main",
         "public_contract": local("main_contract")},
        {"op": "bind", "interface": local("main_api"),
         "implementation": local("main"), "expected_implementation": None},
        {"op": "set_entry_point", "implementation": local("main"),
         "expected_implementation": None},
    ]
    with server(executable, root, "python3") as client:
        classes = client.call("import_package", {"path": str(PACKAGES / "builtin-classes")})
        workspace = client.call("create_package", {"name": "abi-client",
                                                   "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        client.call("apply_change_set", apply_request(wid, 0, "declarations", [
            {"op": "pin_dependency", "name": "builtin",
             "snapshot_id": classes["snapshot_id"], "expected_snapshot_id": None},
            *structure_declarations,
        ]))
        applied = client.call("apply_change_set", apply_request(wid, 1, "program", program))
        report = client.call("verify_workspace", scope(workspace, applied["revision"]))["report"]
        assert report["ok"], report
        committed = client.call("commit_workspace", scope(workspace, applied["revision"]))
        built = client.call("build_package", {"snapshot_id": committed["snapshot_id"],
                                              "target": "linux-x86_64"})
        padded = built["structures"]["cabi.Padded"]
        nested = built["structures"]["cabi.Nested"]
        assert padded["size"] == 24 and padded["alignment"] == 8, padded
        assert [field["offset"] for field in padded["fields"]] == [0, 8, 16, 18], padded
        assert nested["fields"][1] == {"name": "inside", "offset": 8}, nested

        # The field values the LLMLang artifact publishes.
        assert execute(built["artifact"]) == (0, b"42 1 300 42 1\n")

        # The independent C client: its own struct definitions, its own
        # compilation, its own layout derivation.
        source = Path(directory, "abi-client.c")
        source.write_text(
            "#include <stddef.h>\n"
            "#include <stdint.h>\n"
            "#include <stdio.h>\n"
            "#include <stdlib.h>\n"
            "#include <string.h>\n"
            "struct Padded { uint8_t tag; int64_t whole; int16_t half; _Bool flag; };\n"
            "struct Nested { _Bool flag; struct Padded inside; };\n"
            "static size_t want(char *text) { return strtoul(text, 0, 10); }\n"
            "int main(int argc, char **argv) {\n"
            "    if (argc != 8) return 2;\n"
            "    struct Padded p;\n"
            "    memset(&p, 0, sizeof p);\n"
            "    p.tag = 42; p.whole = 1; p.half = 300; p.flag = 1;\n"
            "    struct Nested n;\n"
            "    memset(&n, 0, sizeof n);\n"
            "    n.flag = 1; n.inside = p;\n"
            "    int failures = 0;\n"
            "    failures += sizeof(struct Padded) != want(argv[1]);\n"
            "    failures += _Alignof(struct Padded) != want(argv[2]);\n"
            "    failures += offsetof(struct Padded, tag) != want(argv[3]);\n"
            "    failures += offsetof(struct Padded, whole) != want(argv[4]);\n"
            "    failures += offsetof(struct Padded, half) != want(argv[5]);\n"
            "    failures += sizeof(struct Nested) != want(argv[6]);\n"
            "    failures += offsetof(struct Nested, inside) != want(argv[7]);\n"
            "    failures += p.tag != 42;\n"
            "    failures += p.whole != 1;\n"
            "    failures += p.half != 300;\n"
            "    failures += n.inside.whole != 1;\n"
            "    if (failures) {\n"
            '        fprintf(stderr, "abi mismatches: %d\\n", failures);\n'
            "        return 1;\n"
            "    }\n"
            '    printf("c-client tag=%zu whole=%zu half=%zu inside=%zu\\n",\n'
            "            offsetof(struct Padded, tag), offsetof(struct Padded, whole),\n"
            "            offsetof(struct Padded, half), offsetof(struct Nested, inside));\n"
            "    return 0;\n"
            "}\n",
            encoding="utf-8",
        )
        client_binary = Path(directory, "abi-client-c")
        subprocess.run(["gcc", str(source), "-o", client_binary], check=True, timeout=30)
        observed = subprocess.check_output(
            [str(client_binary), str(padded["size"]), str(padded["alignment"]),
             str(padded["fields"][0]["offset"]), str(padded["fields"][1]["offset"]),
             str(padded["fields"][2]["offset"]), str(nested["size"]),
             str(nested["fields"][1]["offset"])],
            text=True, timeout=10,
        )
        assert observed == "c-client tag=0 whole=8 half=16 inside=8\n", observed


def check_structure_operations(executable, directory):
    """C04 acceptance: committed, built, and executed receiver operations.
    The dot and qualified forms produce the same result, the receiver
    evaluates once before the arguments, an owning method consumes its
    receiver, two receivers keep independent state, and bound method values
    call their captured receivers under the ordinary rules."""
    root = Path(directory, "operation-state")

    def structure(op_id, name, fields, policy="structural"):
        return {"op": "put_structure", "id": op_id,
                "declaration": {"name": name, "fields": fields, "parents": [],
                                "field_access": "open", "copy_policy": policy},
                "representation_requirements": {"representation": "c"}}

    def operation(op_id, structure_local, signature, body):
        """A contract-free operation bound under its qualified name."""
        return [
            {"op": "put_contract", "id": f"{op_id}_contract", "rules": []},
            {"op": "put_function", "id": op_id, "signature": signature,
             "canonical_body": body, "provided_contract": local(f"{op_id}_contract")},
            {"op": "put_interface", "id": f"{op_id}_api",
             "name": f"probe.{structure_local}.{op_id}",
             "public_contract": local(f"{op_id}_contract")},
            {"op": "bind", "interface": local(f"{op_id}_api"),
             "implementation": local(op_id), "expected_implementation": None},
        ]

    def function(op_id, signature, body):
        return [
            {"op": "put_contract", "id": f"{op_id}_contract", "rules": []},
            {"op": "put_function", "id": op_id, "signature": signature,
             "canonical_body": body, "provided_contract": local(f"{op_id}_contract")},
            {"op": "put_interface", "id": f"{op_id}_api", "name": f"probe.{op_id}",
             "public_contract": local(f"{op_id}_contract")},
            {"op": "bind", "interface": local(f"{op_id}_api"),
             "implementation": local(op_id), "expected_implementation": None},
        ]

    declarations = [
        structure("pair", "probe.Pair",
                  [{"name": "left", "type": "I64"}, {"name": "right", "type": "I64"}]),
        structure("seal", "probe.Seal", [{"name": "id", "type": "I64"}], policy="forbidden"),
        {"op": "bind_structure", "name": "probe.Pair", "structure": local("pair"),
         "expected_structure": None},
        {"op": "bind_structure", "name": "probe.Seal", "structure": local("seal"),
         "expected_structure": None},
    ]
    marked = [
        *function("marked", "(marker: I64) -> IoResult", """{
    let leak = [0u8];
    Err(leak[marker as Usize] as I32)
}"""),
    ]

    program = marked + [
        # Associated operations: a shared reader, an exclusive mutator, an
        # owning consumer, a shared read of a forbidden-Copy record, a
        # snapshot factory over a shared receiver, an accumulator, and an
        # owning converter; plus the receiver-free factory.
        *operation("sum", "Pair", "(self: &probe.Pair) -> I64",
                   "{ self.left + self.right }"),
        *operation("bump", "Pair", "(self: &mut probe.Pair, amount: I64) -> I64",
                   "{ self.left = self.left + amount; self.left }"),
        *operation("snapshot", "Pair", "(self: &probe.Pair) -> probe.Pair",
                   "{ probe::Pair { left: self.left, right: self.right } }"),
        *operation("total_plus", "Pair", "(self: &probe.Pair, other: I64) -> I64",
                   "{ self.left + self.right + other }"),
        *operation("consume", "Seal", "(self: probe.Seal) -> I64", "{ self.id }"),
        *operation("recycle", "Seal", "(self: probe.Seal) -> probe.Pair",
                   "{ probe::Pair { left: self.id, right: 0 } }"),
        *operation("make", "Pair", "(left: I64, right: I64) -> probe.Pair",
                   "{ probe::Pair { left: left, right: right } }"),
        # The dot and qualified forms of one operation.
        *function("via_dot", "(p: &probe.Pair) -> I64", r"{ p.sum() }"),
        *function("via_qualified", "(p: &probe.Pair) -> I64", r"{ operations::Pair::sum(p) }"),
        *function("main", "() -> ExitStatus", """{
    // Both forms select the same provider, contract, and result.
    let shared = operations::Pair::make(20, 22);
    let dot_total = via_dot(&shared);
    let qualified_total = via_qualified(&shared);
    if dot_total != 42 { marked(40); }
    if qualified_total != dot_total { marked(41); }

    // The receiver evaluates once, before the arguments: the snapshot
    // observes the pre-bump state (10 + 0) while the argument observes the
    // post-bump return (15), so the ordered sum is 25, not 30.
    let mut p = operations::Pair::make(10, 0);
    let ordered = p.snapshot().total_plus(p.bump(5));
    if ordered != 25 { marked(42); }

    // An owning method consumes its receiver exactly once.
    let seal = probe::Seal { id: 7 };
    let consumed = seal.consume();
    if consumed != 7 { marked(43); }

    // The same code binds to two separate receivers: mutating one changes
    // only that one.
    let mut first = operations::Pair::make(1, 0);
    let mut second = operations::Pair::make(2, 0);
    let bumped_first = first.bump(5);
    let bumped_second = second.bump(7);
    if bumped_first != 6 { marked(44); }
    if bumped_second != 9 { marked(45); }
    if first.sum() != 6 { marked(46); }
    if second.sum() != 9 { marked(47); }

    // A bound method value over a shared capture stays callable and leaves
    // the receiver usable.
    let read = first.sum;
    let once = read();
    let twice = read();
    if once + twice != 12 { marked(48); }

    // An exclusive bound value rewrites its captured receiver across calls;
    // the receiver stays frozen while the bound value is live, so the
    // mutation is observed through the bound calls alone.
    let mut add = second.bump;
    let step = add(1);
    let again = add(2);
    if step != 10 { marked(49); }
    if again != 12 { marked(50); }

    // An owning bound value consumes its captured receiver once, and the
    // consuming receiver expression of a dot call is evaluated exactly once
    // (the recycle below compiles and runs only under single evaluation).
    let retiring = probe::Seal { id: 3 };
    let retired = retiring.recycle().total_plus(0);
    if retired != 3 { marked(52); }
    let disposable = probe::Seal { id: 9 };
    let consume = disposable.consume;
    let finished = consume();
    if finished != 9 { marked(53); }
    0
}"""),
        {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
    ]

    def qualify(operations, name):
        fixed = []
        for operation in operations:
            operation = json.loads(json.dumps(operation))
            if operation.get("op") == "put_interface":
                operation["name"] = f"{name}.{operation['name'].split('.', 1)[1]}"
            fixed.append(operation)
        return fixed

    with server(executable, root, "python3") as client:
        workspace = client.call("create_package", {"name": "operations", "language_version": "1.5.8.0.0"})
        wid = workspace["workspace_id"]
        applied = client.call("apply_change_set", apply_request(wid, 0, "declarations", [
            {"op": "set_version", "version": "1", "expected_version": None},
            *declarations,
        ]))
        revision = applied["revision"]
        applied = client.call("apply_change_set",
                              apply_request(wid, revision, "functions", qualify(program, "operations")))
        report = client.call("verify_workspace", scope(workspace, applied["revision"]))["report"]
        assert report["ok"], report
        committed = client.call("commit_workspace", scope(workspace, applied["revision"]))
        built = client.call("build_package", {"snapshot_id": committed["snapshot_id"],
                                              "target": "linux-x86_64"})
        assert execute(built["artifact"]) == (0, b""), "receiver operations failed"


def exercise(executable, directory):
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

    with server(executable, Path(directory, "state"), "python3") as client:
        builtin = PACKAGES / "builtin"
        classes_builtin = PACKAGES / "builtin-classes"
        dependency = PACKAGES / "linux.syscalls"
        stdlib = PACKAGES / "stdlib"
        hello = EXAMPLES / "0001-hello-world"
        echo_args = EXAMPLES / "0002-echo"
        calculator = EXAMPLES / "0003-calculator"
        syscall_hello = EXAMPLES / "0009-syscall-hello-world"
        balance_transfer = EXAMPLES / "0010-balance-transfer"
        original_dependencies = {path: read_package(path) for path in (builtin, dependency, stdlib)}
        programs = sorted(EXAMPLES.glob("000[4-8]-syscall-*"))
        assert len(programs) == 5
        missing = client.call("import_package", {"path": str(dependency)}, succeeds=False)
        assert missing["code"] == "MissingDependency", missing
        check_libm(client, directory)
        # The ported 0010 package pins the structure-edition builtin subset;
        # register it (and its wrapper exports) before the loop reaches the
        # structure package.
        client.call("import_package", {"path": str(classes_builtin)})
        classes_exports = selected_exports(read_package(classes_builtin))
        for package in [builtin, dependency, stdlib, hello, echo_args, calculator, syscall_hello,
                        balance_transfer, *programs]:
            before = read_package(package)
            manifest = json.loads(before["manifest.json"])
            if package == balance_transfer:
                assert manifest["profile"] == "llmlang.spg.tables.v11"
                assert manifest["language_version"] == "1.5.8.0.0"
            else:
                assert manifest["profile"] == "llmlang.spg.tables.v10"
                assert manifest["language_version"] == "1.5.7.0.0"
            assert all("profile" not in row and "typedSignature" not in row
                       for row in json.loads(before["contracts.json"]))
            assert re.fullmatch(r"sha256:[0-9a-f]{64}", manifest["language_component_registry_digest"])
            assert before["functions.dump"].startswith(b"LLSPG\x0a\r\n")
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
                check_executable(artifact, Path(build["debug_artifact"]), freestanding)
            if package == builtin:
                assert artifact.suffix == ".rlib" and not generated
                check_builtin(artifact, build["exports"], directory)
                builtin_symbols = build["exports"]
                declared = selected_exports(before)
                builtin_exports = {name: declared[name] for name in builtin_symbols}
                source_exports = {name: impl for name, impl in declared.items() if name not in builtin_symbols}
                assert len(declared) == 128 and len(source_exports) == 52
                assert "builtin.sqrt_f64" in builtin_exports and "builtin.len" in source_exports
                syscall_impl = builtin_exports["builtin.syscall"]
                scoped = {impl for name, impl in source_exports.items() if name.startswith("builtin.simd_")}
                assert len(scoped) == 21
                assert {row["implHash"] for row in json.loads(before["bindings.json"])
                        if (row["arch"], row["os"]) == ("x86_64", "linux")} == {syscall_impl} | scoped
                assert all("builtin__" in row["canonicalBody"]
                           for row in json.loads(before["functions.json"]))
                continue

            reachable_builtin = {name for name, symbol in builtin_symbols.items()
                                 if re.search(rf"\bfn {symbol}\s*\(", generated_source)}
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
                check_syscall_words(artifact, build["exports"], directory)
                linux_exports = selected_exports(before)
                continue

            if package == stdlib:
                assert artifact.suffix == ".rlib"
                assert generated == {"write"}
                assert reachable_builtin == {"builtin.syscall"}
                stdlib_write = selected_exports(before)["stdlib.write_bytes"]
                continue

            if package == balance_transfer:
                # The structure-edition port: real Account structures under a
                # verified state contract, the scalar model contour, and the
                # ordinary user-visible behavior of the task. The committed
                # package carries the v11 tables and its proof cache.
                structures = json.loads((package / "structures.json").read_bytes())
                assert len(structures) == 1, structures
                runs = json.loads((package / "verification_runs.json").read_bytes())
                assert runs, "the committed proof cache must travel with the package"
                functions = {row["implHash"]: row for row in json.loads(before["functions.json"])}
                obligations = json.loads((package / "verification_obligations.json").read_bytes())
                assert {row["kind"] for row in obligations} == {
                    "call_compatibility", "body_conformance", "state_contract",
                }, sorted({row["kind"] for row in obligations})
                assert all(row["callerImplHash"] in functions for row in obligations
                           if row["kind"] != "state_contract"), obligations
                state_rows = [row for row in obligations if row["kind"] == "state_contract"]
                assert len(state_rows) == 1, obligations
                main = next(row for row in functions.values()
                            if "builtin::len(args)" in (row["canonicalBody"] or ""))
                main_binding, = (row for row in json.loads(before["bindings.json"])
                                 if row["implHash"] == main["implHash"])
                assert (main_binding["arch"], main_binding["os"]) == ("", "")
                assert selected_exports(before)["balance_transfer.main"] == main["implHash"]
                assert main["canonicalBody"].startswith("{")
                callee_pins = {row["calleeImplHash"] for row in obligations
                               if row["kind"] == "call_compatibility"}
                local_calls = callee_pins & functions.keys()
                # The Account operations (balance, evaluate, check_transfer,
                # publish) plus the model helper `apply` (called by `step`)
                # are the local callees; everything else is the
                # structure-edition builtin subset.
                assert len(local_calls) == 5 and main["implHash"] not in local_calls, local_calls
                classes_calls = {name for name, impl in classes_exports.items()
                                 if impl in callee_pins}
                assert len(classes_calls) + len(local_calls) == len(callee_pins), \
                    (classes_calls, local_calls)
                assert {"builtin.write", "builtin.len", "builtin.is_empty",
                        "builtin.is_ascii_digit", "builtin.to_owned",
                        "builtin.to_string", "builtin.push",
                        "builtin.push_str"} <= classes_calls, classes_calls
                assert "#![no_std]" not in generated_source, package
                check_executable(artifact, Path(build["debug_artifact"]), freestanding=False)
                check_balance_transfer(artifact)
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
            assert all(row["kind"] == "call_compatibility"
                       and row["callerImplHash"] in functions for row in obligations)
            main_obligations = [row for row in obligations if row["callerImplHash"] == main["implHash"]]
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
            local_calls = callee_pins & functions.keys()
            calls_stdlib_write = stdlib_write in callee_pins
            assert (len(linux_calls) + len(builtin_calls) + len(source_calls) + len(local_calls)
                    + calls_stdlib_write == len(callee_pins)), (package, obligations)
            reachable_linux = linux_calls | ({"write"} if calls_stdlib_write else set())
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
                check_syscall_contracts(client, syscall_snapshot, imported["snapshot_id"], main, linux_exports)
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
                assert callee_pins == {stdlib_write, source_exports["builtin.join"], source_exports["builtin.push"]}
                assert execute(artifact) == (0, b"\n")
                assert execute(artifact, b"\xff", b"", "two words") == (0, b"\xff  two words\n")
            elif package == calculator:
                assert linux_calls == {"read", "write"} and len(local_calls) == 4
                check_calculator(artifact)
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
        check_simd(client, directory, capture)
        check_structure_records(executable, directory)
        check_inherited_records(executable, directory)
        check_dynamic_handles(client, directory)
        check_structure_operations(executable, directory)
        check_c_abi_client(executable, directory)
        assert all(read_package(path) == original for path, original in original_dependencies.items())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as directory:
        exercise(args.server.resolve(), directory)
    print("Native package build, reachability, execution, and read-only package checks passed")
