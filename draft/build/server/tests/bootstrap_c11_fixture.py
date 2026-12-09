"""Compile and compare separate consumers of emitted C11 and Rust."""

import hashlib
import os
from pathlib import Path
import subprocess


STDIN_IMPLEMENTATION = "1def22ee7f2db40428cb005299282c463161130f11b4b4b469960e7c9bafb480"
CONTRACT = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
CONSUMER = Path(__file__).with_name("fixtures") / "bootstrap_c11_scalar_consumer.c"

RUST_CONSUMER = b"""
fn main() {
    use std::io::{self, BufRead};
    for line in io::stdin().lock().lines() {
        let number = line.unwrap().parse::<i32>().unwrap();
        match scalar(number) {
            Some(value) => println!("ok:{value}"),
            None => println!("overflow"),
        }
    }
}
"""


def invoke(binary, data):
    result = subprocess.run([binary], input=data, capture_output=True, timeout=10)
    return result.returncode, result.stdout, result.stderr


def compare_consumers(work, level, c, rust, values, expected):
    data = "".join(f"{value}\n" for value in values).encode()
    wanted = "".join("overflow\n" if value is None else f"ok:{value}\n" for value in expected).encode()
    return compile_and_compare(work, level, c, rust + RUST_CONSUMER, CONSUMER, data, wanted)


def compile_and_compare(work, level, c, rust, c_consumer, data, wanted):
    modules = (c,) if isinstance(c, bytes) else c
    cc = os.environ.get("CC", "cc")
    sources = [c_consumer]
    for index, module in enumerate(modules):
        source = work / f"generated_{index}.c"
        source.write_bytes(module)
        sources.append(source)
    c_binary = work / "c_consumer"
    flags = (f"-O{level}", "-std=c11", "-pedantic-errors", "-Wall", "-Wextra", "-Werror")
    objects = []
    for index, filename in enumerate(sources):
        object_file = work / f"object_{index}.o"
        subprocess.run([cc, *flags, "-c", filename, "-o", object_file], check=True, timeout=30)
        objects.append(object_file)
    subprocess.run([cc, *objects, "-o", c_binary], check=True, timeout=30)

    rust_source = work / "generated.rs"
    rust_source.write_bytes(rust)
    rust_binary = work / "rust_consumer"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
        rust_source, "-o", rust_binary,
    ], check=True, timeout=30)

    reference = invoke(rust_binary, data)
    assert reference[0] == 0 and reference[2] == b"", reference
    if wanted is not None:
        assert reference[1] == wanted
    assert invoke(c_binary, data) == reference
    return hashlib.sha256(b"".join(modules)).hexdigest()


def compiler_package(client, fixture, *, prepared_span=False):
    from libc_fixtures import export, publish_package
    from mcp_e2e import local

    mode = str(prepared_span).lower()
    source = f'{{ call("{STDIN_IMPLEMENTATION}", "{CONTRACT}", {mode}) as I32 }}'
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
