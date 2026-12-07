"""Migrate and exercise the real echo entry point with an affine byte owner."""

import json
from pathlib import Path
import subprocess

from mcp_e2e import apply_request, local, read_object, scope
from stdlib_io_packages import APPEND_BYTE_BODY, append_byte_declarations


ECHO_BUFFER_BODY = r"""{
    let maximum: Usize = !0usize;
    let mut capacity: Usize = 1;
    let mut separator = false;
    for arg in &args[..] {
        let length = slice::len(arg);
        if length > maximum - capacity { builtin::trap(); }
        capacity = capacity + length;
        if separator {
            if capacity == maximum { builtin::trap(); }
            capacity = capacity + 1;
        }
        separator = true;
    }
    let mut owner: ByteAllocation = match allocation::try_bytes(capacity) {
        Some(value) => value,
        None => builtin::trap(),
    };
    let output = allocation::bytes_mut(&mut owner);
    let mut prefix: Usize = 0;
    let mut separator = false;
    for arg in &args[..] {
        if separator {
            prefix = stdlib::append_byte(output, prefix, b' ');
        }
        for byte in &arg[..] {
            prefix = stdlib::append_byte(output, prefix, *byte);
        }
        separator = true;
    }
    prefix = stdlib::append_byte(output, prefix, b'\n');
    if prefix != capacity { builtin::trap(); }
    let mut stream = match stdlib::io::stdout() {
        Ok(file) => file,
        Err(_) => return 1,
    };
    match stdlib::io::write_all(&mut stream, &output[..prefix]) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}
"""


def echo_allocation_edits(client, workspace, baseline_files, stdlib_version, *, version="echo-byte-allocation"):
    metadata = json.loads(baseline_files["package.json"])
    binding, = json.loads(baseline_files["bindings.json"])
    old = binding["implHash"]
    functions = json.loads(baseline_files["functions.json"])
    main, = (row for row in functions if row["implHash"] == old)
    assert ("builtin::join(args, &b' ')" in main["canonicalBody"]
            or "stdlib::join(args, b' ')" in main["canonicalBody"])
    assert "builtin::push" in main["canonicalBody"] or "stdlib::push_value" in main["canonicalBody"]
    signature, = (
        row["functionSignatureContent"] for row in json.loads(baseline_files["function_signatures.json"])
        if row["functionSignatureHash"] == main["functionSignatureHash"]
    )
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{old}"
    return [
        {"op": "set_version", "version": version,
         "expected_version": metadata["selection"]["version"]},
        {"op": "pin_dependency", "name": "stdlib", "version": stdlib_version,
         "expected_version": json.loads(baseline_files["manifest.json"])["dependencies"]["stdlib"]},
        {"op": "put_function", "id": "echo", "signature": signature,
         "canonical_body": ECHO_BUFFER_BODY, "provided_contract": main["providedContractHash"],
         "arch": main["arch"], "os": main["os"]},
        {"op": "bind", "interface": binding["interfaceHash"], "implementation": local("echo"),
         "expected_implementation": old, "arch": binding["arch"], "os": binding["os"]},
        *([{"op": "set_entry_point", "implementation": local("echo"), "expected_implementation": old}]
          if metadata["selection"]["entry_point"] == old else []),
        {"op": "remove_object", "table": "functions", "identity": old,
         "expected_hash": read_object(client, uri)["content_hash"]},
    ]


def edit_workspace(client, workspace, key, operations):
    return scope(client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], key, operations,
    )))


def check_allocated_echo(client, baseline, baseline_files, baseline_artifact, stdlib):
    # Publish a new stdlib version with the same IO layout and dependencies as
    # the active snapshot, so the real caller changes only its buffer path.
    workspace = client.call("open_workspace", {"snapshot_id": stdlib["snapshot_id"]})
    shipped = Path(__file__).resolve().parents[3] / "packages" / "stdlib" / "interfaces.json"
    already_published = any(row["name"] == "stdlib.append_byte"
                            for row in json.loads(shipped.read_text()))
    updated = edit_workspace(client, workspace, "echo-append-byte", [
        {"op": "set_version", "version": "echo-append-byte", "expected_version": workspace["version"]},
        *([] if already_published else append_byte_declarations()),
    ])
    report = client.call("verify_workspace", updated)["report"]
    assert report["ok"], report
    checked = [
        row for row in report["report"]["sequence_checks"]
        if row["predicate"] == "append_initialized_byte(dst, prefix, byte)"
    ]
    assert {row["kind"] for row in checked} == {"body_conformance", "public_refinement"}, checked
    assert all(row["status"] == "VERIFIED" and "primitive_assumptions" not in row for row in checked), checked
    provider = client.call("commit_workspace", updated)

    mutation = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
    invalid = edit_workspace(client, mutation, "echo-append-byte-mutation", [
        {"op": "set_version", "version": "echo-append-byte-mutation", "expected_version": None},
        *append_byte_declarations(APPEND_BYTE_BODY.replace("dst[prefix]", "dst[0]")),
    ])
    failure = client.call("commit_workspace", invalid, succeeds=False)
    assert failure["code"] == "VerificationFailed", failure
    checks = failure["verification"]["report"]["report"]["sequence_checks"]
    assert len(checks) == 2 and all(
        check["reason"] == "a verification condition has a countermodel" for check in checks
    ), checks

    workspace = client.call("open_workspace", {"snapshot_id": baseline["snapshot_id"]})
    updated = edit_workspace(client, workspace, "echo-byte-owner", echo_allocation_edits(
        client, workspace, baseline_files, provider["version"]))
    report = client.call("verify_workspace", {**updated, "run_process_cases": True})["report"]
    assert report["ok"], report
    checked = [
        row for row in report["report"]["sequence_checks"]
        if row["predicate"] == "append_initialized_byte(dst, prefix, byte)"
        and row["kind"] == "call_refinement"
    ]
    assert checked and all(row["status"] == "VERIFIED" for row in checked), report
    assert {row["primitive"] for row in report["report"]["primitive_boundaries"]}.isdisjoint(
        {"builtin__join", "builtin__push"}
    ), report
    migrated = client.call("commit_workspace", {**updated, "run_process_cases": True})
    built = client.call("build_package", {
        "snapshot_id": migrated["snapshot_id"], "target": "linux-x86_64",
    })

    cases = (
        (),
        (b"",),
        (b"", b""),
        (b"\xff", b"", b"two words"),
        (b"\x80\xff", b"line\nbreak", b""),
        (bytes(range(1, 256)) * 3, b"\xff"),
    )
    for args in cases:
        for artifact in (baseline_artifact, built["artifact"]):
            observed = subprocess.run([artifact, *args], capture_output=True, timeout=10)
            assert (observed.returncode, observed.stdout, observed.stderr) == (
                0, b" ".join(args) + b"\n", b"",
            ), (args, observed)
    for name, mode in (("/dev/full", "wb"), ("/dev/null", "rb")):
        for artifact in (baseline_artifact, built["artifact"]):
            with Path(name).open(mode) as target:
                observed = subprocess.run([artifact, "write"], stdout=target, stderr=subprocess.PIPE, timeout=10)
                assert (observed.returncode, observed.stderr) == (1, b""), observed

    return provider, migrated
