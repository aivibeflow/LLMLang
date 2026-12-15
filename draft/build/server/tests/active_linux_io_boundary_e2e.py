"""Run the shipped stdlib hello-world and locate its unified admission limits."""

import argparse
import errno
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import DRAFT, local, scope
from unified_duplicates_e2e import create, session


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
                                      "unified profile does not admit the AbiResult type")
    print("Shipped Linux hello-world wrote exact bytes and returned 1 on full stdout")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="unified-conformance server")
    args = parser.parse_args()
    exercise(args.server.resolve(strict=True))
