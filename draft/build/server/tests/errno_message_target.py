"""Compare ordinary errno diagnostics with the historical native implementation."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from decimal_package import WRITE_CONTRACT, stdlib_decimal_declarations
from libc_errno_message import ERRNO_MESSAGE_BODY, errno_message_declarations
from mcp_e2e import apply_request, read_object, scope, server
from run_timing import run, scenario


DRAFT = Path(__file__).resolve().parents[3]


def stdlib_with_decimal_proofs(client, stdlib):
    package = DRAFT / "packages" / "stdlib"
    interfaces = {row["name"]: row["interfaceHash"]
                  for row in json.loads((package / "interfaces.json").read_text())}
    workspace = client.call("open_workspace", {"snapshot_id": stdlib["snapshot_id"]})
    names = ("decimal_digits", "write_decimal_digits")
    if all(f"stdlib.{name}" in interfaces for name in names):
        bindings = {row["interfaceHash"]: row["implHash"]
                    for row in json.loads((package / "bindings.json").read_text())}
        digits, suffix = (bindings[interfaces[f"stdlib.{name}"]] for name in names)
    else:
        workspace = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "errno-stdlib-decimal", [
            {"op": "set_version", "version": "errno-stdlib-decimal", "expected_version": stdlib["version"]},
            *stdlib_decimal_declarations(),
        ]))
        digits, suffix = (workspace["identities"][name] for name in ("digits", "write_digits"))
    verified = client.call("verify_workspace", scope(workspace))["report"]
    assert verified["ok"], verified
    report = verified["report"]
    checks = (
        [row for row in report["record_result_checks"] if row["implementation_hash"] == digits],
        [row for row in report["sequence_checks"]
         if row["implementation_hash"] == suffix and row["predicate"] == WRITE_CONTRACT],
    )
    for rows in checks:
        assert {"body_conformance", "public_refinement"} <= {row["kind"] for row in rows}, rows
        assert all(row["status"] == "VERIFIED" for row in rows), rows
    if "identities" in workspace:
        stdlib = client.call("commit_workspace", scope(workspace))
    return stdlib, {digits, suffix}


def check_errno_message(client, root):
    packages = {}
    for name in ("builtin", "syscalls", "stdlib", "libc"):
        packages[name] = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
    stdlib, providers = stdlib_with_decimal_proofs(client, packages["stdlib"])
    libc = packages["libc"]
    manifest = json.loads((DRAFT / "packages/libc/manifest.json").read_text())
    workspace = client.call("open_workspace", {"snapshot_id": libc["snapshot_id"]})
    for version, body, expected in (
        ("errno-message", ERRNO_MESSAGE_BODY, 0),
        ("errno-message-wrong-sign", ERRNO_MESSAGE_BODY.replace("errno < 0", "errno <= 0"), 1),
    ):
        edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, version, [
            {"op": "set_version", "version": version, "expected_version": libc["version"]},
            {"op": "pin_dependency", "name": "stdlib", "version": stdlib["version"],
             "expected_version": manifest["dependencies"].get("stdlib")},
            *errno_message_declarations(body),
        ]))
        library = client.call("commit_workspace", scope(edited))
        built = client.call("build_package", {
            "snapshot_id": library["snapshot_id"], "target": "linux-x86_64",
        })
        check_native(root, built, version, expected)
        if expected == 0:
            formatter = edited["identities"]["errno_message"]
            uri = f"llmlang://snapshot/{library['snapshot_id']}/object/functions/{formatter}"
            calls = read_object(client, uri)["outgoing"]
            assert providers <= {edge["uri"].rsplit("/", 1)[-1] for edge in calls
                                 if edge["relation"] == "Callee"}, calls
            check_callers(client, root, library, formatter)
            workspace = client.call("open_workspace", {"snapshot_id": libc["snapshot_id"]})


def check_native(root, built, version, expected):
    function = built["exports"]["libc.errno_message"]
    source = root / f"{version}.rs"
    executable = root / version
    source.write_text(f'''
use llmlang_native::{function} as errno_message;

fn check(value: isize) {{
    let expected = format!("Error: Kernel(Errno({{value}}))\\n");
    if errno_message(value) != expected.as_bytes() {{
        eprintln!("errno formatting mismatch for {{value}}");
        std::process::exit(1);
    }}
}}

fn main() {{
    for value in [0, -1, 1, isize::MIN, isize::MAX] {{ check(value); }}
    for exponent in 1..=18 {{
        let power = 10isize.pow(exponent);
        for value in [power - 1, power, power + 1] {{ check(value); check(-value); }}
    }}
    let mut sample = 0x3f254ab781d5ea03u64;
    for _ in 0..8192 {{
        sample = sample.wrapping_mul(6364136223846793005).wrapping_add(1);
        check(sample as isize);
    }}
}}
''', encoding="utf-8")
    compiler = os.environ.get("LLMLANG_REAL_RUSTC", os.environ.get("RUSTC", "rustc"))
    subprocess.run([compiler, "--edition=2021", "--extern", f"llmlang_native={built['artifact']}",
                    source, "-o", executable], check=True, timeout=30)
    observed = subprocess.run([executable], capture_output=True, timeout=10)
    assert observed.returncode == expected, observed
    if expected == 1:
        assert observed.stderr == b"errno formatting mismatch for 0\n", observed


def retarget_caller(client, name, libc, errno_message):
    package = DRAFT / "examples" / name
    imported = client.call("import_package", {"path": str(package)})
    workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    function, = json.loads((package / "functions.json").read_text())
    binding, = json.loads((package / "bindings.json").read_text())
    signature, = (row["functionSignatureContent"]
                  for row in json.loads((package / "function_signatures.json").read_text())
                  if row["functionSignatureHash"] == function["functionSignatureHash"])
    implementation = function["implHash"]
    original = function["canonicalBody"]
    assert original.count("builtin::errno_message(") == 1
    body = original.replace("builtin::errno_message(", "libc::errno_message(")
    body = re.sub(r"(?<![\w:])(read|write|openat|close)\(", r"syscalls::\1(", body)
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{implementation}"
    expected_hash = read_object(client, uri)["content_hash"]
    main = {"local": "main"}
    changed = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "errno-message", [
        {"op": "set_version", "version": f"{imported['version'].removesuffix('-join')}-errno-message",
         "expected_version": imported["version"]},
        {"op": "pin_dependency", "name": "libc", "version": libc["version"], "expected_version": None},
        {"op": "put_function", "id": "main", "signature": signature, "canonical_body": body,
         "provided_contract": function["providedContractHash"], "arch": function["arch"], "os": function["os"]},
        {"op": "bind", "interface": binding["interfaceHash"], "implementation": main,
         "expected_implementation": implementation, "arch": binding["arch"], "os": binding["os"]},
        {"op": "remove_object", "table": "functions", "identity": implementation, "expected_hash": expected_hash},
    ]))
    snapshot = client.call("commit_workspace", {**scope(changed), "run_process_cases": True})
    published_main = changed["identities"]["main"]
    object_uri = f"llmlang://snapshot/{snapshot['snapshot_id']}/object/functions/{published_main}"
    callers = read_object(client, object_uri)["outgoing"]
    assert any(link["relation"] == "Callee" and link["uri"].endswith(f"/{errno_message}")
               for link in callers), callers
    built = client.call("build_package", {"snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64"})
    return built["artifact"]


def check_callers(client, root, libc, errno_message):
    echo = retarget_caller(client, "0004-syscall-echo", libc, errno_message)
    read_end, write_end = os.pipe()
    os.close(read_end)
    try:
        result = subprocess.run([echo], input=b"broken output", stdout=write_end,
                                stderr=subprocess.PIPE, timeout=10)
    finally:
        os.close(write_end)
    assert (result.returncode, result.stderr) == (1, b"Error: Kernel(Errno(32))\n"), result

    copy = retarget_caller(client, "0005-syscall-copy", libc, errno_message)
    source = root / "source"
    source.write_bytes(b"data")
    result = subprocess.run([copy, source, root / "missing" / "destination"], capture_output=True, timeout=10)
    assert (result.returncode, result.stdout, result.stderr) == (1, b"", b"Error: Kernel(Errno(2))\n"), result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as work, run("errno-message-native"):
        root = Path(work)
        with server(args.server.resolve(), root / "state") as client:
            scenario(check_errno_message, client, root)
