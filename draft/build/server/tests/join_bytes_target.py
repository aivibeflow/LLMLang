"""Exercise the ordinary byte join through a pinned package and native callers."""

import argparse
import os
from pathlib import Path
import subprocess
import tempfile

from libc_fixtures import export, publish_package
from mcp_e2e import server
from run_timing import run, scenario
from stdlib_io_packages import join_bytes_declarations


BUILTIN = Path(__file__).resolve().parents[3] / "packages" / "builtin"


def check_byte_join(client, directory):
    builtin = client.call("import_package", {"path": str(BUILTIN)})
    stdlib = publish_package(client.call, "stdlib", {"builtin": builtin}, join_bytes_declarations())
    caller = publish_package(client.call, "bytejoin", {"stdlib": stdlib}, export(
        "bytejoin.main", "(values: LaunchArgs) -> ExitStatus", r"""{
    let output = stdlib::join(values, 0x80u8);
    if &output[..] == b"\x80\xff\x80\x80\xfe" { 0 } else { 1 }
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
