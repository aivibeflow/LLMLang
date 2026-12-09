"""Compile and compare separate consumers of emitted C11 and Rust."""

import hashlib
import os
from pathlib import Path
import subprocess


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
    cc = os.environ.get("CC", "cc")
    source = work / "generated.c"
    source.write_bytes(c)
    generated = work / "generated.o"
    consumer = work / "consumer.o"
    c_binary = work / "c_consumer"
    flags = (f"-O{level}", "-std=c11", "-pedantic-errors", "-Wall", "-Wextra", "-Werror")
    for filename, object_file in ((source, generated), (c_consumer, consumer)):
        subprocess.run([cc, *flags, "-c", filename, "-o", object_file], check=True, timeout=30)
    subprocess.run([cc, generated, consumer, "-o", c_binary], check=True, timeout=30)

    rust_source = work / "generated.rs"
    rust_source.write_bytes(rust)
    rust_binary = work / "rust_consumer"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C", f"opt-level={level}",
        rust_source, "-o", rust_binary,
    ], check=True, timeout=30)

    assert invoke(c_binary, data) == (0, wanted, b"") == invoke(rust_binary, data)
    return hashlib.sha256(c).hexdigest()
