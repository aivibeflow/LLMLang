"""Native Darwin System ABI smoke for the unified conformance daemon."""

from copy import deepcopy
from hashlib import sha256
import os
from pathlib import Path
import platform
import stat
import subprocess

from mcp_e2e import apply_request, local, scope, server


TARGET = "macos-aarch64"
ABI = "macos-aarch64-c"
PACKAGE = "darwin_variadic_probe"
CALLS = (
    ("open", "unsafe (path: ByteSlice, flags: I32, mode: I32) -> I32",
     {"pointer_only": [0], "variadic_after": 2}),
    ("fcntl", "unsafe (fd: I32, command: I32, minimum: I32) -> I32",
     {"variadic_after": 2}),
)
PAYLOAD = b"Darwin variadic ABI\n"


def publish_probe(client):
    workspace = client.call("create_package", {
        "name": PACKAGE, "language_version": "2.5.8.1.1", "unified": True,
    })
    operations = [{"op": "put_import", "library": "System", "type": "shared_library_only"}]
    target = {"arch": "aarch64", "os": "macos"}
    for symbol, signature, attributes in CALLS:
        contract = f"{symbol}_contract"
        interface = f"{symbol}_api"
        operations.extend([
            {"op": "put_contract", "id": contract, "rules": [
                {"kind": "foreign_abi", "predicate": attributes},
                {"kind": "foreign_effect", "predicate": "acquire_descriptor"},
            ]},
            {"op": "put_function", "id": symbol, "signature": signature,
             "canonical_body": {"foreign": {
                 "library": "System", "type": "shared_library_only",
                 "symbol": symbol, "callingConvention": "C",
             }}, "provided_contract": local(contract), **target},
            {"op": "put_interface", "id": interface, "name": f"{PACKAGE}.{symbol}",
             "signature": signature, "public_contract": local(contract)},
            {"op": "bind", "interface": local(interface), "implementation": local(symbol),
             "expected_implementation": None, **target},
        ])
    candidate = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "system-variadic-probe", operations,
    ))
    return client.call("commit_workspace", scope(candidate))


def sdk_system_identity():
    sdk = Path(subprocess.check_output(
        ["xcrun", "--sdk", "macosx", "--show-sdk-path"], text=True, timeout=15,
    ).strip())
    for name in ("libSystem.tbd", "libSystem.dylib"):
        candidate = sdk / "usr" / "lib" / name
        if candidate.is_file():
            return sha256(candidate.read_bytes()).hexdigest()
    raise AssertionError(f"System provider is missing from SDK {sdk}")


def check_receipt(built, published, identity):
    assert "snapshot_id" not in published and "snapshot_id" not in built
    inputs = built["build_inputs"]
    assert inputs["package_name"] == PACKAGE and inputs["target"] == TARGET, inputs
    assert inputs["version_hash"] == published["version_hash"], inputs
    assert inputs["imports"] == published["imports"], inputs
    assert inputs["native_resolutions"] == built["native_resolutions"], built
    records = built["native_resolutions"]
    assert len(records) == 2 and {row["symbol"] for row in records} == {"open", "fcntl"}, records
    for row in records:
        assert row["owners"] == {PACKAGE: published["version_hash"]}, row
        assert (row["library"], row["type"], row["linkage"], row["provenance"]) == (
            "System", "shared_library_only", "shared", "system",
        ), row
        assert row["abi"] == ABI and row["identity"] == identity, row
        contract = row["contract"]
        assert (contract["target_abi"], contract["calling_convention"], contract["formula_version"]) == (
            ABI, "C", 2,
        ), row
        attributes = next(attributes for symbol, _, attributes in CALLS if symbol == row["symbol"])
        assert contract["attributes"] == attributes, row
        assert [value["placement"] for value in contract["parameters"]] == [
            {"registers": ["x0"]}, {"registers": ["x1"]},
            {"stack_slot": {"byte_offset": 0, "byte_size": 8}},
        ], row
    return inputs


def run_observed_calls(built, work):
    open_symbol = built["exports"][f"{PACKAGE}.open"]
    fcntl_symbol = built["exports"][f"{PACKAGE}.fcntl"]
    source = work / "variadic_probe.rs"
    source.write_text(f'''use std::fs::File;
use std::io::Write;
use std::os::fd::FromRawFd;

fn main() {{
    // Darwin O_WRONLY | O_CREAT | O_EXCL. The file must be new.
    let fd = unsafe {{ llmlang_native::{open_symbol}(b"created\\0", 0x0a01, 0o666) }};
    assert!(fd >= 0, "open failed: {{}}", std::io::Error::last_os_error());
    let original = unsafe {{ File::from_raw_fd(fd) }};
    // Darwin F_DUPFD_CLOEXEC with a nontrivial minimum.
    let duplicate = unsafe {{ llmlang_native::{fcntl_symbol}(fd, 67, 73) }};
    assert!(duplicate >= 73 && duplicate != fd, "unexpected duplicate: {{duplicate}}");
    let mut copied = unsafe {{ File::from_raw_fd(duplicate) }};
    use std::os::unix::fs::MetadataExt;
    assert_eq!(original.metadata().unwrap().ino(), copied.metadata().unwrap().ino());
    copied.write_all(b"Darwin variadic ABI\\n").unwrap();
    println!("{{duplicate}}");
}}
''', encoding="utf-8")
    probe = work / "variadic_probe"
    subprocess.run([
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target", "aarch64-apple-darwin",
        "--extern", f"llmlang_native={built['artifact']}", source, "-o", probe,
    ], check=True, timeout=45)
    duplicate = int(subprocess.check_output([probe], cwd=work, umask=0o027, text=True, timeout=15))
    assert duplicate >= 73
    created = work / "created"
    assert stat.S_IMODE(created.stat().st_mode) == 0o640
    assert created.read_bytes() == PAYLOAD
    return duplicate


def check_unified_variadic(executable, work):
    assert (platform.system(), platform.machine()) == ("Darwin", "arm64")
    identity = sdk_system_identity()
    with server(executable, work / "candidate", timeout=300) as client:
        published = publish_probe(client)
        request = {"package_name": PACKAGE, "target": TARGET}
        built = client.call("build_package", request)
        inputs = check_receipt(built, published, identity)
        replay = client.call("build_package", {**request, "expected_build_inputs": inputs})
        assert check_receipt(replay, published, identity) == inputs

        artifact = Path(replay["artifact"])
        digest = sha256(artifact.read_bytes()).hexdigest()
        wrong = deepcopy(inputs)
        pinned, = (row for row in wrong["native_resolutions"] if row["symbol"] == "fcntl")
        pinned["identity"] = ("1" if identity[0] == "0" else "0") + identity[1:]
        for field, value, diagnostic in (
            ("expected_native_resolutions", wrong["native_resolutions"], "recorded native resolution does not match"),
            ("expected_build_inputs", wrong, "recorded build inputs differ"),
        ):
            refusal = client.call("build_package", {**request, field: value}, succeeds=False)
            assert refusal["code"] == "MissingDependency" and diagnostic in refusal["message"], refusal
        assert sha256(artifact.read_bytes()).hexdigest() == digest

    duplicate = run_observed_calls(replay, work)
    print(f"Unified Darwin {published['version_hash']} used SDK System {identity}")
    print(f"open created mode 0640, fcntl returned descriptor {duplicate} for minimum 73")
