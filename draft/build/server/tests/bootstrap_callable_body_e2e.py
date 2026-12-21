"""Run callable Rust emitted by the LLMLang launcher against independent controls."""

import json
import os
import subprocess

from bootstrap_current_unified_boundary_e2e import probe
from bootstrap_scoped_command_projector_e2e import emitted_item
from bootstrap_stock_launcher_process_e2e import COMPILER
from mcp_e2e import DRAFT


RUNTIME = (DRAFT / "src/server/native_runtime_std.rs").read_bytes()
ERROR_ABI = b"#[derive(Debug, PartialEq, Eq)] pub enum LlmlangError { ArithmeticOverflow, DivisionByZero, InvalidInput }\n"
INTERNAL = "--internal-bootstrap-callable-v1"


def build(directory, name, source, level):
    rust = directory / f"{name}.rs"
    rust.write_bytes(source)
    binary = directory / name
    compiled = subprocess.run([
        os.getenv("RUSTC", "rustc"), "--edition=2021", "--target=x86_64-unknown-linux-gnu",
        "-C", "overflow-checks=yes", "-C", f"opt-level={level}", "--cap-lints", "allow",
        rust, "-o", binary,
    ], capture_output=True, timeout=90)
    assert compiled.returncode == 0, compiled.stderr.decode()[:4000]
    return binary


def compile_and_run(directory, rust, native, symbols, level):
    capacity, convert = symbols
    reference = b"".join(
        emitted_item(native, symbol).replace(symbol.encode(), f"reference_{index}".encode(), 1) + b"\n"
        for index, symbol in enumerate(symbols)
    )
    check = f"""
fn main() {{
    for length in [i32::MIN, -7, 0, 4, i32::MAX] {{
        for capacity in [i32::MIN, -7, 0, 4, i32::MAX] {{
            let expected = Ok(i32::from(capacity >= length));
            assert_eq!(reference_0(length, capacity), expected);
            assert_eq!({capacity}(length, capacity), expected);
        }}
    }}
    for sample in [&[][..], &[0][..], &[0, 255, 1, 128][..]] {{
        let mut actual_input = llmlang_allocate_values(16).unwrap();
        let mut reference_input = llmlang_allocate_values(16).unwrap();
        for &byte in sample {{
            llmlang_allocation_push(&mut actual_input, byte).unwrap();
            llmlang_allocation_push(&mut reference_input, byte).unwrap();
        }}
        let data = llmlang_allocation_prefix(&actual_input).as_ptr();
        let actual = {convert}(actual_input).unwrap();
        let expected = reference_1(reference_input).unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual, sample);
        assert_eq!(actual.as_ptr(), data);
    }}
}}
""".encode()
    support = b"type I32 = i32;\n" + ERROR_ABI + RUNTIME
    compiled = build(directory, "callable-consumer", support + reference + b"\n".join(rust) + check, level)
    result = subprocess.run([compiled], capture_output=True, timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (0, b"", b""), result


def requested_scope(scope):
    assert scope in (["", ""], ["x86_64", "linux"])
    return "portable" if scope == ["", ""] else "linux-x86_64"


def emission_controls(executable, unit, cases, pin, members, directory, observer, level):
    scope = {"capacity": "portable", "convert_reserved_output": "linux-x86_64"}
    results = {}
    items = []
    symbols = []
    bundle = cases["exact"][0]
    for leaf, wanted in scope.items():
        name = f"{COMPILER}.{leaf}"
        member = members[name]
        assert requested_scope(member["scope"]) == wanted
        arguments = ["--emit-package-callable", bundle, pin, name, member["implementation"], wanted]
        results[leaf], emitted = probe(executable, arguments, directory, f"emit-{leaf}")
        symbol = f"llmlang_source_{member['implementation']}"
        assert emitted.returncode == 0 and not emitted.stderr and emitted.stdout.startswith(f"pub fn {symbol}(".encode())
        assert b"core::result::Result<" in emitted.stdout
        symbols.append(symbol)
        items.append(emitted.stdout)

    compile_and_run(directory, items, unit, symbols, level)
    name = f"{COMPILER}.capacity"
    implementation = members[name]["implementation"]
    normal = ["--emit-package-callable", bundle, pin, name, implementation, "portable"]
    rejected = {
        "wrong-implementation": [*normal[:4], "0" * 64, "portable"],
        "wrong-scope": [*normal[:5], "linux-x86_64"],
        "wrong-version": [*normal[:2], "0" * 64, *normal[3:]],
        "unauthenticated-handoff": [INTERNAL, implementation, "(a: I32, b: I32) -> I32", "{return a;}"],
    }
    for path in ("wrong-provider-content", "malformed-index", "changed-text-same-claimed-identity"):
        rejected[path] = ["--emit-package-callable", cases[path][0], *normal[2:]]
    for fullname, owner in members.items():
        leaf = fullname.removeprefix(f"{COMPILER}.")
        if leaf not in scope:
            rejected[leaf] = ["--emit-package-callable", bundle, pin, fullname, owner["implementation"],
                              requested_scope(owner["scope"])]
    for label, args in rejected.items():
        results[label], result = probe(executable, args, directory, f"emit-refuse-{label}")
        assert (result.returncode, result.stdout, result.stderr) == (1, b"", b""), label

    # The selected emitted item is larger than the handoff argument copies.
    env = {**os.environ, "LD_PRELOAD": str(observer), "LLMLANG_TEST_DENY_BYTES": str(len(items[0]))}
    denied = subprocess.run([executable, *normal], capture_output=True, timeout=20, env=env)
    assert (denied.returncode, denied.stdout, denied.stderr) == (2, b"", b"launcher reservation denied\n"), denied
    results["output-reservation-denial"] = {"status": 2, "bytes": len(items[0]), "output_bytes": 0}
    return results


def syntax_controls(unit, directory):
    """Invoke the same named launcher on raw controls only in an isolated test image."""
    wrapper = b"fn main () { use std :: os :: unix :: ffi :: OsStringExt"
    assert unit.count(wrapper) == 1
    patched = unit.replace(wrapper, wrapper.replace(b"fn main", b"fn checked_package_main"), 1) + b"""
fn main() {
    use std::os::unix::ffi::OsStringExt;
    std::process::exit(llmlang_main(std::env::args_os().skip(1).map(OsStringExt::into_vec).collect()));
}
"""
    harness = build(directory, "syntax-probe", patched, 0)
    signature = "(a: I32, b: I32) -> I32"
    owner = "(input: Allocation<U8>) -> ByteVec"
    pin = "a" * 64
    cases = {
        "shared-multiple-guards": (signature, "{ if a <= b { return b; } if b != a {return 5_i32;} return a; }", 0),
        "overflowing-literal": (signature, "{ return 2147483648_i32; }", 1),
        "unknown-binding": (signature, "{return other;}", 1),
        "untyped-literal": (signature, "{return 4;}", 1),
        "bad-type": ("(a: U32, b: I32) -> I32", "{return a;}", 1),
        "missing-terminal-return": (signature, "{ if a > b { return a; } }", 1),
        "unknown-operation": (owner, "{ allocation::copy_values(input) }", 1),
        "owner-borrow": (owner, "{ allocation::into_values(&input) }", 1),
        "double-transfer": (owner, "{ allocation::into_values(input); allocation::into_values(input) }", 1),
    }
    records = {}
    for label, (prototype, body, expected) in cases.items():
        records[label], result = probe(harness, [INTERNAL, pin, prototype, body], directory, label)
        assert result.returncode == expected and not result.stderr, label
        if expected:
            assert not result.stdout, label
        else:
            symbol = f"llmlang_source_{pin}"
            consumer = (ERROR_ABI + result.stdout + f"""
fn main() {{
    assert_eq!({symbol}(5, 6), Ok(6));
    assert_eq!({symbol}(3, 3), Ok(3));
    assert_eq!({symbol}(20, 19), Ok(5));
}}
""".encode())
            binary = build(directory, "shared-guard-consumer", consumer, 0)
            assert subprocess.run([binary], capture_output=True, timeout=10, check=True).stdout == b""
    (directory / "syntax-controls.json").write_text(json.dumps(records, sort_keys=True, indent=2) + "\n")
