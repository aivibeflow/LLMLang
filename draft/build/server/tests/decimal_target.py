"""Verify decimal digits and compare the ordinary byte formatter to Rust."""

import os
from pathlib import Path
import subprocess

from decimal_package import (
    DIGITS_BODY, DIGITS_CONTRACT, PACKAGE, WRITE_CONTRACT, WRITE_DIGITS_BODY, author, digit_formula,
)
from libc_fixtures import export, publish_package
from mcp_e2e import DRAFT
import run_timing


def check_decimal(client, directory):
    builtin = client.call("import_package", {"path": str(DRAFT / "packages" / "builtin")})
    correct = author(client.call, builtin_version=builtin["version"])
    report = client.call("verify_workspace", correct)["report"]
    assert report["ok"], report
    checks = report["report"]["record_result_checks"]
    assert {"body_conformance", "public_refinement"} <= {row["kind"] for row in checks}, checks
    assert all(row["status"] == "VERIFIED" for row in checks), checks
    suffix = [row for row in report["report"]["sequence_checks"] if row["predicate"] == WRITE_CONTRACT]
    assert {"body_conformance", "public_refinement"} <= {row["kind"] for row in suffix}, suffix
    assert all(row["status"] == "VERIFIED" for row in suffix), suffix
    package = client.call("commit_workspace", correct)

    least_digit = f"({digit_formula(0, 'u64')}) as U8"
    incorrect = author(client.call, "incorrect-digit", DIGITS_BODY.replace(
        least_digit, f"({digit_formula(0, 'u64')} + 1u64) as U8",
    ))
    rejected = client.call("commit_workspace", incorrect, succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    report = rejected["verification"]["report"]["report"]
    assert report["status"] == "REJECTED", report
    body = next(row for row in report["record_result_checks"] if row["kind"] == "body_conformance")
    assert body["result"]["digit_00"] != body["expected"]["digit_00"], body

    overflowing = author(
        client.call, "out-of-range-digit", DIGITS_BODY.replace(least_digit, "256u64 as U8"),
        DIGITS_CONTRACT.replace(f"digit_00 = {digit_formula(0)}", "digit_00 = 256"),
    )
    rejected = client.call("commit_workspace", overflowing, succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    report = rejected["verification"]["report"]["report"]
    assert report["status"] == "REJECTED", report
    body = next(row for row in report["record_result_checks"] if row["kind"] == "body_conformance")
    assert str(body["result"]["digit_00"]) == str(body["expected"]["digit_00"]) == "256", body

    for version, before, after in (
        ("drop-first-nonzero", "ascii[first] == 48u8", "ascii[first] != 48u8"),
        ("repeat-first-digit", "dst[end] = ascii[first]", "dst[end] = ascii[0]"),
    ):
        mutated = author(client.call, version, suffix_body=WRITE_DIGITS_BODY.replace(before, after))
        rejected = client.call("commit_workspace", mutated, succeeds=False)
        assert rejected["code"] == "VerificationFailed", rejected
        checks = rejected["verification"]["report"]["report"]["sequence_checks"]
        assert any(row["predicate"] == WRITE_CONTRACT and row["kind"] == "body_conformance"
                   and row.get("reason") == "a verification condition has a countermodel"
                   for row in checks), checks

    caller = publish_package(client.call, "decimal_probe", {PACKAGE: package}, export(
        "decimal_probe.main", "() -> ExitStatus", """{
    let mut dst = [99u8; 23];
    let start = decimal::write(&mut dst, 0u64);
    if start != 22 || &dst[start..] != &b"0"[..] || dst[start - 1] != 99u8 { return 1; }
    let start = decimal::write(&mut dst, 18446744073709551615u64);
    if start != 3 || &dst[start..] != &b"18446744073709551615"[..] || dst[start - 1] != 99u8 {
        return 2;
    }
    let mut too_short = [99u8; 19];
    if decimal::write(&mut too_short, 17u64) != 19 || too_short != [99u8; 19] { return 3; }
    if decimal::to_string(0u64) == "0" &&
        decimal::to_string(18446744073709551615u64) == "18446744073709551615" { 0 } else { 4 }
}""",
    ))
    build = client.call("build_package", {
        "snapshot_id": caller["snapshot_id"], "target": "linux-x86_64",
    })
    subprocess.run([build["artifact"]], check=True, timeout=10)

    library = client.call("build_package", {
        "snapshot_id": package["snapshot_id"], "target": "linux-x86_64",
    })
    check_formatter(library, Path(directory))


def check_formatter(library, root):
    function = library["exports"]["decimal.write"]
    text = library["exports"]["decimal.to_string"]
    source = root / "decimal-oracle.rs"
    executable = root / "decimal-oracle"
    source.write_text(f"""
use llmlang_native::{function} as decimal_write;
use llmlang_native::{text} as decimal_text;

fn check(value: u64) {{
    let mut bytes = [0xffu8; 31];
    let start = decimal_write(&mut bytes, value);
    assert!(start < bytes.len());
    assert!(bytes[..start].iter().all(|byte| *byte == 0xff));
    let expected = value.to_string();
    assert_eq!(&bytes[start..], expected.as_bytes());
    assert_eq!(decimal_text(value), expected);
}}

fn main() {{
    for value in [0, 1, 9, 10, 11, u64::MAX - 1, u64::MAX] {{ check(value); }}
    for exponent in 1..=19 {{
        let power = 10u64.pow(exponent);
        for value in [power - 1, power, power + 1] {{ check(value); }}
    }}
    let mut sample = 0x3f254ab781d5ea03u64;
    for _ in 0..8192 {{
        sample = sample.wrapping_mul(6364136223846793005).wrapping_add(1);
        check(sample);
    }}
}}
""", encoding="utf-8")
    compiler = os.environ.get("LLMLANG_REAL_RUSTC", os.environ.get("RUSTC", "rustc"))
    with run_timing.step("compiler", "decimal Rust oracle"):
        subprocess.run(
            [compiler, "--edition=2021", "--extern", f"llmlang_native={library['artifact']}",
             source, "-o", executable], check=True, timeout=30,
        )
    subprocess.run([executable], check=True, timeout=10)
