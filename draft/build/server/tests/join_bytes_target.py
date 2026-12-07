"""Exercise the ordinary byte join through a pinned package and native callers."""

import argparse
import os
from pathlib import Path
import subprocess
import tempfile

from libc_fixtures import export, publish_package
from mcp_e2e import apply_request, scope, server
from run_timing import run, scenario
from stdlib_io_packages import COPY_BYTES_BODY, JOIN_BYTES_BODY, copy_bytes_declarations, join_bytes_declarations


BUILTIN = Path(__file__).resolve().parents[3] / "packages" / "builtin"


def check_byte_join(client, directory):
    builtin = client.call("import_package", {"path": str(BUILTIN)})
    stdlib = publish_package(client.call, "stdlib", {"builtin": builtin}, [
        *copy_bytes_declarations(), *join_bytes_declarations(),
    ])
    for version, predicate, declarations in (
        ("wrong-byte", "appends_bytes_within_capacity", [
            *copy_bytes_declarations(COPY_BYTES_BODY.replace("output, *byte", "output, 0u8")),
        ]),
        ("wrong-separator", "joins_byte_sequences", [
            *copy_bytes_declarations(),
            *join_bytes_declarations(JOIN_BYTES_BODY.replace("&mut output, separator", "&mut output, 0u8")),
        ]),
    ):
        mutant = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
        updates = client.call("apply_change_set", apply_request(mutant["workspace_id"], 0, version, [
            {"op": "set_version", "version": version, "expected_version": None},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            *declarations,
        ]))
        failure = client.call("commit_workspace", scope(updates), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        checks = [check for check in failure["verification"]["report"]["report"]["sequence_checks"]
                  if check["predicate"].startswith(predicate + "(")]
        assert checks and all(check["reason"] == "a verification condition has a countermodel"
                              for check in checks), checks
    caller = publish_package(client.call, "bytejoin", {"stdlib": stdlib}, export(
        "bytejoin.main", "(values: LaunchArgs) -> ExitStatus", r"""{
    let mut copy: Allocation<U8> = match allocation::try_values(4) {
        Some(copy) => copy,
        None => return 1,
    };
    if !stdlib::append_bytes(&mut copy, b"a\xff") { return 2; }
    if stdlib::append_bytes(&mut copy, b"xyz") { return 3; }
    if allocation::prefix(&copy) != b"a\xff" { return 4; }
    if !stdlib::append_bytes(&mut copy, b"\x00z") { return 5; }
    if allocation::prefix(&copy) != b"a\xff\x00z" { return 6; }
    let output = stdlib::join(values, 0x80u8);
    if &output[..] == b"\x80\xff\x80\x80\xfe" { 0 } else { 7 }
}"""))
    binary = client.call("build_package", {
        "snapshot_id": caller["snapshot_id"], "target": "linux-x86_64",
    })
    subprocess.run([os.fsencode(binary["artifact"]), b"", b"\xff", b"", b"\xfe"],
                   check=True, timeout=10)

    library = client.call("build_package", {
        "snapshot_id": stdlib["snapshot_id"], "target": "linux-x86_64",
    })
    path = directory / "check.rs"
    path.write_text(f"""
use llmlang_native::{library['exports']['stdlib.join']} as join;
fn main() {{
    let sample = [vec![], vec![0], vec![255], vec![0, 128, 10]];
    let mut args = Vec::new();
    for length in 0..=4 {{
        for pattern in 0..4usize.pow(length) {{
            args.clear();
            for index in 0..length {{
                args.push(sample[pattern / 4usize.pow(index) % 4].clone());
            }}
            for separator in [0, 10, 128, 255] {{
                assert_eq!(join(&args, separator), args.join(&separator));
            }}
        }}
    }}
}}
""", encoding="utf-8")
    executable = directory / "check"
    subprocess.run([os.environ.get("RUSTC", "rustc"), str(path), "--edition=2021",
                    "--extern", f"llmlang_native={library['artifact']}", "-o", str(executable)],
                   check=True, timeout=30)
    subprocess.run([executable], check=True, timeout=10)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    arguments = parser.parse_args()
    with tempfile.TemporaryDirectory() as work, run("byte-join-native"):
        directory = Path(work)
        with server(arguments.server.resolve(), directory / "state") as client:
            scenario(check_byte_join, client, directory)
