"""Verify an ordinary package that appends to a logical byte prefix."""

import subprocess

from byte_allocation_target import check_byte_allocation
from mcp_e2e import apply_request, local, scope


BODY = """{
    let capacity = slice::len(dst);
    if prefix < capacity {
        dst[prefix] = byte;
        prefix + 1
    } else {
        prefix
    }
}"""


def author(client, name, version, signature, body, rules):
    workspace = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, version, [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "contract", "rules": rules},
        {"op": "put_function", "id": "body", "signature": signature,
         "canonical_body": body, "provided_contract": local("contract")},
        {"op": "put_interface", "id": "interface", "name": f"{name}.append",
         "public_contract": local("contract")},
        {"op": "bind", "interface": local("interface"), "implementation": local("body"),
         "expected_implementation": None},
    ]))
    return scope(edited)


def check_byte_prefix(client):
    rules = [{"kind": "ensures", "predicate": "append_initialized_byte(dst, prefix, byte)"}]
    signature = '(dst: "&mut [U8]", prefix: Usize, byte: U8) -> Usize'
    verified = author(client, "byte_storage", "1", signature, BODY, rules)
    report = client.call("verify_workspace", verified)["report"]
    assert report["ok"] and report["report"]["status"] == "VERIFIED", report
    checks = report["report"]["sequence_checks"]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert all(row["status"] == "VERIFIED" for row in checks), checks
    package = client.call("commit_workspace", verified)

    reversed_branch = author(client, "byte_storage", "reversed-branch", signature, """{
    let length = slice::len(dst);
    if length <= prefix {
        prefix
    } else {
        dst[prefix] = byte;
        1 + prefix
    }
}""", rules)
    report = client.call("verify_workspace", reversed_branch)["report"]
    assert report["ok"] and report["report"]["status"] == "VERIFIED", report

    for version, before, after in (
        ("bad-index", "dst[prefix]", "dst[0]"),
        ("bad-value", "= byte;", "= 7u8;"),
        ("bad-result", "prefix + 1", "prefix + 2"),
        ("bad-bounds", "prefix < capacity", "prefix <= capacity"),
    ):
        invalid = author(client, "byte_storage", version, signature, BODY.replace(before, after), rules)
        failure = client.call("commit_workspace", invalid, succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        checks = failure["verification"]["report"]["report"]["sequence_checks"]
        assert len(checks) == 2 and all(
            row.get("reason") == "a verification condition has a countermodel" for row in checks
        ), checks

    workspace = client.call("create_package", {"name": "byte_prefix_probe", "language_version": "2.5.8.1.1"})
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "use-buffer", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "pin_dependency", "name": "byte_storage", "version": package["version"],
         "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "main", "signature": "() -> ExitStatus",
         "canonical_body": """{
    let mut dst = [12u8, 41u8, 99u8];
    let prefix = byte_storage::append(&mut dst, 1, 21u8);
    if prefix != 2 || dst != [12u8, 21u8, 99u8] { return 1; }
    let prefix = byte_storage::append(&mut dst, prefix, 53u8);
    if prefix != 3 || dst != [12u8, 21u8, 53u8] { return 2; }
    if byte_storage::append(&mut dst, prefix, 255u8) != prefix ||
        dst != [12u8, 21u8, 53u8] { return 3; }
    if byte_storage::append(&mut [], 0, 7u8) != 0 { return 4; }
    if byte_storage::append(&mut dst, 9, 255u8) == 9 &&
        dst == [12u8, 21u8, 53u8] { 0 } else { 5 }
}""", "provided_contract": local("plain")},
        {"op": "put_interface", "id": "entry", "name": "byte_prefix_probe.main",
         "public_contract": local("plain")},
        {"op": "bind", "interface": local("entry"), "implementation": local("main"),
         "expected_implementation": None},
    ]))
    committed = client.call("commit_workspace", scope(edited))
    built = client.call("build_package", {
        "snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
    })
    subprocess.run([built["artifact"]], check=True, timeout=10)
    check_byte_allocation(client, package)
