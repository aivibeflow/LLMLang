"""Run the shipped stdlib hello-world and locate its unified admission limits."""

import argparse
import errno
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import publish
from unified_duplicates_e2e import create, session
from unified_named_syscall_e2e import BODY, SIGNATURE
from unified_size_spelling_e2e import public_function


TARGET = "linux-x86_64"
PINS = {
    "builtin": ("0.4.32", "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f"),
    "syscalls": ("39", "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661"),
    "darwin_io": ("0.3.0", "ac4c18045c2193d6b5c91ae20c185424366a75f65809edc398011fcc0147e8a7"),
    "stdlib": ("0.9.42", "eee98608ddb8b3ee84c2617287605ecc103c93b2fb2907688598dc752a1e1b2f"),
}
# The application is selected from its checked-in entry point below.
HELLO = DRAFT / "examples" / "0001-hello-world"
HELLO_SNAPSHOT = "f4bc8826897d71c6dd6c8a14d2278a97eb1158052af500e57162b76c381deaa7"
ENTRY = "d410c6577582f3ae3d005fe518b1a0a328fb5c84887350d0f61c04b7b06026e3"
WRITE = "964206d68d5b014cbed8f8e84a1e256e89f3202e777b22cabbf7836c662edc88"
READ = "3c031b9d4aeaeabca997a31c3b7210f6c4631d06176e3a1ed3ca1d73007ee04e"


def restore(client):
    assert client.call("inspect_spg", {})["packages"] == []
    for name, (label, identifier) in PINS.items():
        imported = client.call("import_package", {"path": str(DRAFT / "packages" / name)})
        assert (imported["version"], imported["snapshot_id"]) == (label, identifier), imported
    imported = client.call("import_package", {"path": str(HELLO)})
    assert imported["snapshot_id"] == HELLO_SNAPSHOT, imported


def inspect(client, snapshot):
    return client.call("inspect_spg", {"snapshot_id": snapshot, "mode": "raw"})


def expect_authoring_boundary(client, archive, implementation, dependency, diagnostic):
    graph = inspect(client, archive)
    row = graph["tables"]["functions"][implementation]
    signature = graph["tables"]["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
    provider = inspect(client, PINS[dependency][1])
    binding_version, = provider["tables"]["versions"]
    workspace = create(client, f"linux-io-boundary-{dependency}")
    refused = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "source-and-actual-dependency",
        "operations": [
            {"op": "put_import", "library": dependency, "type": "native_package", "version": binding_version},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "original", "signature": signature,
             "canonical_body": row["canonicalBody"], "provided_contract": local("plain"),
             "arch": row["arch"], "os": row["os"]},
        ],
    }, succeeds=False)
    assert refused["code"] == "InvalidArguments" and diagnostic in refused["message"], refused
    still = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    assert still["revision"] == workspace["revision"], still
    print(f"{archive[:8]} via {dependency}: {refused['message']}")


def check_current_buffer_prototypes(client):
    syscalls = inspect(client, PINS["syscalls"][1])["tables"]
    builtin = inspect(client, PINS["builtin"][1])["tables"]
    version, = builtin["versions"]
    workspace = create(client, "syscalls")
    missing = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "historical-builtin-pin",
        "operations": [{"op": "put_import", "library": "builtin", "type": "native_package", "version": version}],
    }, succeeds=False)
    assert missing["code"] == "MissingDependency" and version in missing["message"], missing
    staged = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "retained-contract",
        "operations": [{"op": "put_contract", "id": "plain", "rules": []}],
    })
    plain = staged["identities"]["plain"]
    for name, implementation, kind in (("read", READ, "WriteBuffer"), ("write", WRITE, "ReadBuffer")):
        exact, = (item for item in syscalls["interfaces"].values() if item["name"] == f"syscalls.{name}")
        selected, = (item for item in syscalls["bindings"].values()
                     if item["interfaceHash"] == exact["interfaceHash"])
        row = syscalls["functions"][implementation]
        assert selected["implHash"] == implementation and (row["arch"], row["os"]) == ("x86_64", "linux")
        assert exact["publicContractHash"] == row["providedContractHash"] == plain
        historical = syscalls["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
        assert historical == f"(fd: U32, buf: {kind}<count>, count: Usize) -> AbiResult"
        signature = f"(fd: U32, buf: {kind}<count>, count: USize) -> I64"
        staged = client.call("apply_change_set", {
            **scope(staged), "idempotency_key": f"{name}-prototype",
            "operations": [{"op": "put_interface", "id": name, "name": f"syscalls.{name}",
                            "signature": signature, "public_contract": plain}],
        })
        draft = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"], "mode": "raw"})["tables"]
        interface = draft["interfaces"][staged["identities"][name]]
        stored = draft["function_signatures"][interface["functionSignatureHash"]]
        assert stored["functionSignatureContent"] == signature
        assert stored["functionSignatureHash"] != row["functionSignatureHash"]
        refusals = (
            ("historical-result", historical.replace("Usize", "USize"), "exact ordered dependent signature"),
            ("exact-count", signature, "exact builtin version pin"),
            ("wrong-count", signature.replace("<count>", "<fd>"), "exact ordered dependent signature"),
        )
        for label, candidate, diagnostic in refusals:
            error = client.call("apply_change_set", {
                **scope(staged), "idempotency_key": f"{name}-{label}",
                "operations": [{"op": "put_function", "id": name, "signature": candidate,
                                "canonical_body": row["canonicalBody"], "provided_contract": plain,
                                "arch": row["arch"], "os": row["os"]}],
            }, succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed") and diagnostic in error["message"], error
        current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert current["revision"] == staged["revision"] and not current["exports"], current
        print(f"syscalls.{name}: retained {stored['functionSignatureHash']}, adapter refused without an active builtin pin")


def check_active_adapter_gate(client, *, provider_body, expected_boundary):
    workspace = create(client, "builtin")
    setup = public_function("builtin", "syscall", SIGNATURE, provider_body)
    target = {"arch": "x86_64", "os": "linux"}
    setup[0].update(target)
    setup[2].update(target)
    staged = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "exact-raw-provider",
        "operations": [{"op": "put_contract", "id": "plain", "rules": []}, *setup],
    })
    provider = publish(client, staged)
    workspace = create(client, "syscalls")
    version = provider["version_hash"]

    def apply(key, operations, *, succeeds=False, revision=workspace):
        return client.call("apply_change_set", {
            **scope(revision), "idempotency_key": key, "operations": operations,
        }, succeeds=succeeds)

    dependency = {"op": "put_import", "library": "builtin", "type": "native_package", "version": version}
    wrong = apply("wrong-provider-pin", [{**dependency, "version": "f" * 64}])
    assert wrong["code"] == "MissingDependency", wrong
    staged = apply("exact-provider", [
        dependency, {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_interface", "id": "syscall", "name": "builtin.syscall",
         "signature": SIGNATURE, "public_contract": local("plain")},
    ], succeeds=True)
    for name, number, buffer in (("read", 0, "WriteBuffer"), ("write", 1, "ReadBuffer")):
        signature = f"(handle: U32, data: {buffer}<size>, size: USize) -> I64"
        body = f"{{ builtin::syscall({number}, handle, data, size) }}"
        function = {
            "op": "put_function", "id": name, "signature": signature,
            "canonical_body": body, "provided_contract": staged["identities"]["plain"], **target,
        }
        for label, changes, diagnostic in (
            ("exact", {}, expected_boundary),
            ("wrong-count", {"signature": signature.replace("<size>", "<handle>")}, "exact ordered dependent signature"),
            ("swapped", {"canonical_body": body.replace("data, size", "size, data")}, "exact ordered dependent signature"),
            ("other-number", {"canonical_body": body.replace(str(number), "3")}, "single returning Linux read/write"),
            ("wrong-mode", {"canonical_body": body.replace(str(number), str(1 - number))}, "exact ordered dependent signature"),
            ("wrong-target", {"arch": "aarch64", "os": "macos"}, "requires Linux x86-64"),
        ):
            error = apply(f"{name}-{label}", [{**function, **changes}], revision=staged)
            assert error["code"] in ("InvalidArguments", "ValidationFailed") and diagnostic in error["message"], error
    current = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    assert current["revision"] == staged["revision"] and not current["exports"], current
    print(f"Both named read/write bodies refused at: {expected_boundary}")


def observe(artifact):
    compiled = subprocess.run([artifact], capture_output=True, timeout=10)
    assert (compiled.returncode, compiled.stdout, compiled.stderr) == (0, b"Hello, world!\n", b""), compiled
    with open("/dev/full", "wb", buffering=0) as sink:
        try:
            os.write(sink.fileno(), b"x")
        except OSError as error:
            assert error.errno == errno.ENOSPC, error
        else:
            raise AssertionError("/dev/full accepted a byte")
        failed = subprocess.run([artifact], stdout=sink, stderr=subprocess.PIPE, timeout=10)
        assert (failed.returncode, failed.stderr) == (1, b""), failed


def exercise(binary):
    with TemporaryDirectory(prefix="llmlang-active-linux-io-") as temp:
        root = Path(temp)
        with session(binary, root / "unprovided") as client:
            refused = client.call("import_package", {"path": str(HELLO)}, succeeds=False)
            assert refused["code"] == "MissingDependency", refused
        with session(binary, root / "restored") as client:
            restore(client)
            graph = inspect(client, HELLO_SNAPSHOT)
            assert graph["manifest"]["dependencies"] == {"builtin": "0.4.32", "stdlib": "0.9.42"}, graph["manifest"]
            assert inspect(client, PINS["stdlib"][1])["manifest"]["dependencies"] == {
                "builtin": "0.4.32", "syscalls": "39", "darwin_io": "0.3.0",
            }
            built = client.call("build_package", {"snapshot_id": HELLO_SNAPSHOT, "target": TARGET})
            observe(built["artifact"])
            expect_authoring_boundary(client, HELLO_SNAPSHOT, ENTRY, "stdlib", "retained package requirements")
            expect_authoring_boundary(client, PINS["syscalls"][1], WRITE, "builtin",
                                      "unified scalar signatures require USize")
            check_current_buffer_prototypes(client)
        with session(binary, root / "active") as client:
            check_active_adapter_gate(client, provider_body=BODY,
                                      expected_boundary="syscall adapter requires an approved unified ADR-059 catalog")
        with session(binary, root / "substituted") as client:
            check_active_adapter_gate(client, provider_body="{ return 9; }",
                                      expected_boundary="not the exact registered builtin implementation")
    print("Shipped Linux hello-world wrote exact bytes and returned 1 on full stdout")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="unified-conformance server")
    args = parser.parse_args()
    exercise(args.server.resolve(strict=True))
