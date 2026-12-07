"""Reauthor the exact v8/v9 syscall-copy archive against verified hosted C strings."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, apply_request, local, scope, server
from mcp_upgrade_e2e import _connect_release, call
import run_timing
from stdlib_io_packages import EDITION, VERSION, operations, publish_declarations


ARCHIVES = {
    "8": (
        "sha256:8442149bb4e8bd39550e33fda538939f41e525c0c8765982efa2dfaec1aa71db",
        "8178733d692d7ada23cbb8f0a9206110200f7e61e4fdae0ff44d04e4b968c14a",
    ),
    "9": (
        "860c60eba591de6867b15a6f828664453b5779ae10ae234d08ab09254d6ef5bf",
        "89d9acdc33d1e9821e4aa693d76966208533f3b9e9bdfe5fbd4df6a339919f17",
    ),
}
ARCHIVE_SNAPSHOTS = {
    "8": "a0d9194f53e938db2d82fedcfa81e16a51137beacd556b0c37eaf20348ff7d43",
    "9": "f0ecacf6495f89dc174498800e4c175f7c48847ca940d21143924eb13d2d7eec",
}
ARCHIVE_BUILTINS = {
    "8": ("0.1.0", "sha256:f07799f88a86e254d4ae5d4c02583270ff21171fbd7e331f387dc15335c5d5d1"),
    "9": ("0.2.1", "2a57a5508fd4b62f4b5bbf2057230df429f5ef402b21397c8014818b2ea0235f"),
}
OLD_WRAPPER = "{\n    builtin__cstring_from_bytes(bytes)\n}"
SIGNATURE = "(args: LaunchArgs) -> ExitStatus"
OLD_CALL = "builtin::cstring_from_bytes("


def reauthor(implementation, body, edition):
    expected_implementation, expected_digest = ARCHIVES[edition]
    if implementation != expected_implementation or hashlib.sha256(body.encode()).hexdigest() != expected_digest:
        raise ValueError(f"unknown archived syscall-copy implementation for v{edition}")
    assert body.count(OLD_CALL) == 2
    body = body.replace(OLD_CALL, "stdlib::cstring_from_bytes(")
    for identifier in ("args", "buffer", "diagnostic"):
        body = body.replace(f"{identifier}.len()", f"slice::len({identifier})")
        body = body.replace(f"builtin::len({identifier})", f"slice::len({identifier})")
    for syscall in ("openat", "close", "read", "write"):
        body = re.sub(rf"\b{syscall}\([^()\n]*\)", lambda match: f"unsafe {{ {match[0]} }}", body)
    body = body.replace(
        "write(2, &diagnostic[..], slice::len(diagnostic));",
        "unsafe { write(2, &diagnostic[..], slice::len(diagnostic)) };",
    )
    assert body.count("unsafe {") == 8
    return body


def archive_source(draft, edition):
    fixture = draft / "examples/0005-syscall-copy"
    function, = json.loads((fixture / "functions.json").read_text())
    signature, = json.loads((fixture / "function_signatures.json").read_text())
    selection = json.loads((fixture / "package.json").read_text())
    if (selection["snapshot_id"] != ARCHIVE_SNAPSHOTS[edition]
            or signature["functionSignatureContent"] != SIGNATURE
            or function["functionSignatureHash"] != signature["functionSignatureHash"]):
        raise ValueError(f"unknown archived syscall-copy snapshot for v{edition}")
    return reauthor(function["implHash"], function["canonicalBody"], edition)


def legacy_build(executable, draft, edition, root):
    fixture = draft / "examples/0005-syscall-copy"
    body = archive_source(draft, edition)
    function, = json.loads((fixture / "functions.json").read_text())
    try:
        reauthor(function["implHash"], function["canonicalBody"] + " ", edition)
    except ValueError:
        pass
    else:
        raise AssertionError("altered archive body passed authentication")

    builtin, syscalls = (("builtin", "examples/linux.syscalls") if edition == "8"
                         else ("packages/builtin", "packages/linux.syscalls"))
    builtin_version, wrapper_hash = ARCHIVE_BUILTINS[edition]
    package_selection = json.loads((draft / builtin / "package.json").read_text())["selection"]
    wrapper, = (row for row in json.loads((draft / builtin / "functions.json").read_text())
                if row["implHash"] == wrapper_hash)
    if package_selection["version"] != builtin_version or wrapper["canonicalBody"] != OLD_WRAPPER:
        raise ValueError(f"unknown archived C-string provider for v{edition}")
    with _connect_release([str(executable), "--state-dir", str(root / "legacy-state")]) as client:
        for dependency in (builtin, syscalls):
            call(client, "import_package", {"path": str(draft / dependency)})
        imported = call(client, "import_package", {"path": str(fixture)})
        assert imported["snapshot_id"] == json.loads((fixture / "package.json").read_text())["snapshot_id"]
        old = call(client, "build_package", {
            "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
        })
        return body, old["artifact"]


def route_dependencies(client):
    packages = {}
    builtin = client.call("import_package", {"path": str(DRAFT / "packages/builtin")})
    workspace = client.call("open_workspace", {"snapshot_id": builtin["snapshot_id"]})
    wrapper, = (row for row in workspace["exports"] if row["name"] == "builtin.cstring_from_bytes")
    builtin_version = builtin["version"] + "-archive-without-cstring"
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], builtin_version, [
            {"op": "set_version", "version": builtin_version, "expected_version": builtin["version"]},
            {"op": "unbind", "name": wrapper["name"], "expected_implementation": wrapper["impl_hash"]},
        ],
    ))
    packages["builtin"] = client.call("commit_workspace", scope(edited))
    retired = client.call("open_workspace", {"snapshot_id": packages["builtin"]["snapshot_id"]})
    assert all(row["name"] != "builtin.cstring_from_bytes" for row in retired["exports"])

    syscalls = client.call("import_package", {"path": str(DRAFT / "packages/syscalls")})
    workspace = client.call("open_workspace", {"snapshot_id": syscalls["snapshot_id"]})
    syscalls_version = syscalls["version"] + "-archive-without-cstring"
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], syscalls_version, [
            {"op": "set_version", "version": syscalls_version, "expected_version": syscalls["version"]},
            {"op": "pin_dependency", "name": "builtin", "version": builtin_version,
             "expected_version": builtin["version"]},
        ],
    ))
    packages["syscalls"] = client.call("commit_workspace", scope(edited))

    stdlib_source = operations()
    for change in stdlib_source:
        if change["op"] == "pin_dependency":
            change["version"] = packages[change["name"]]["version"]
    packages["stdlib"] = publish_declarations(client.call, "stdlib", VERSION, stdlib_source)
    return packages


def commit_copy(client, name, body, packages, version="1"):
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    plain = local("plain")
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        {"op": "set_version", "version": version, "expected_version": None},
        *({"op": "pin_dependency", "name": dependency, "version": package["version"], "expected_version": None}
          for dependency, package in packages.items()),
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "main", "signature": SIGNATURE,
         "canonical_body": body, "provided_contract": plain},
        {"op": "put_interface", "id": "entry", "name": f"{name}.main", "public_contract": plain},
        {"op": "bind", "interface": local("entry"), "implementation": local("main"),
         "expected_implementation": None},
    ]))
    return client.call("commit_workspace", scope(edited))


def exercise_files(executable, directory):
    directory.mkdir()
    cwd = os.fsencode(directory)
    source = b"source-\xff"
    destination = b"destination-\xfe"
    payload = bytes(range(256)) * 129
    (directory / os.fsdecode(source)).write_bytes(payload)
    (directory / "empty").touch()
    long_name = b"a" * 4096
    args_list = (
        (), (source,), (source, destination, b"extra"),
        (source, destination), (source, destination),
        (b"nonexistent", b"never-created"), (source, b"missing/output"),
        (b"", b"empty-path-destination"), (source, b""),
        (long_name, b"long-source-destination"), (source, long_name),
        (b"empty", b"empty-output"),
    )
    outcomes = []
    for args in args_list:
        result = subprocess.run([executable, *args], cwd=cwd, capture_output=True, timeout=10)
        outcomes.append((result.returncode, result.stdout, result.stderr))
    files = {path.name: path.read_bytes() for path in directory.iterdir()}
    assert files[os.fsdecode(destination)] == payload
    assert files["empty-output"] == b""
    return outcomes, files


# Unix exec cannot supply NUL inside an argument. Construct the same slice
# values in the authored entry point before exercising the identical user code.
MALFORMED_INPUTS = r"""
    let args = if slice::len(args) == 0 {
        [&b"valid-source\0suffix"[..], &b"valid-destination"[..]]
    } else {
        [&b"valid-source"[..], &b"valid-destination\0suffix"[..]]
    };
"""


def check_interior_nul(executable, root):
    (root / "valid-source").write_bytes(b"must remain unchanged")
    for args in ([], ["destination"]):
        result = subprocess.run([executable, *args], cwd=root, capture_output=True, timeout=10)
        assert (result.returncode, result.stdout, result.stderr) == (2, b"", b""), result
    assert not (root / "valid-destination").exists()


def compare_archive(executable, old, draft, edition, root):
    body, legacy = legacy_build(old, draft, edition, root)
    before = exercise_files(legacy, root / "before")
    with server(executable, root / "author") as client:
        dependencies = route_dependencies(client)
        archive = commit_copy(client, "0005-syscall-copy", body, dependencies)
        malformed_body = "{" + MALFORMED_INPUTS + body.lstrip().removeprefix("{")
        harness = commit_copy(client, "syscall-copy-test", malformed_body, dependencies)
    with server(executable, root / "fresh") as client:
        for dependency in dependencies.values():
            client.call("import_package", {"path": dependency["package_path"]})
        for package in (archive, harness):
            imported = client.call("import_package", {"path": package["package_path"]})
            assert imported["snapshot_id"] == package["snapshot_id"]
        for optimize in (False, True):
            built = client.call("build_package", {
                "snapshot_id": archive["snapshot_id"], "target": "linux-x86_64", "optimize": optimize,
            })
            assert exercise_files(built["artifact"], root / f"after-{optimize}") == before
        built = client.call("build_package", {
            "snapshot_id": harness["snapshot_id"], "target": "linux-x86_64",
        })
        check_interior_nul(built["artifact"], root)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--new", required=True, type=Path)
    parser.add_argument("--old", required=True, type=Path)
    parser.add_argument("--old-draft", required=True, type=Path)
    parser.add_argument("--format", required=True, choices=ARCHIVES)
    args = parser.parse_args()
    with run_timing.run(f"archive-c-string-v{args.format}"), TemporaryDirectory() as directory:
        run_timing.scenario(compare_archive, args.new.resolve(), args.old.resolve(),
                            args.old_draft.resolve(), args.format, Path(directory))


if __name__ == "__main__":
    main()
