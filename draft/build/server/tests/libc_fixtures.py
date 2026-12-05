"""Import the libc snapshots and author C ABI integration fixtures."""

from pathlib import Path

from atomic_builtins import EDITION, PTHREAD_CREATE, PTHREAD_JOIN, publish as publish_builtins


ABI = "linux-x86_64-sysv"
FIXTURE_VERSION = "2.5.8.1.1-io.13"
ERRNO = "() -> CMutPtr<I32>"
PACKAGES = Path(__file__).resolve().parents[3] / "packages"


def export(name, signature, body, *, c_symbol=None, c_signature=None):
    plain = {"local": "plain"}
    interface = {"op": "put_interface", "id": f"{name}_interface", "name": name, "public_contract": plain}
    operations = [
        {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
         "provided_contract": plain, "arch": "x86_64", "os": "linux"},
        interface,
        {"op": "bind", "interface": {"local": interface["id"]}, "implementation": {"local": name},
         "expected_implementation": None, "arch": "x86_64", "os": "linux"},
    ]
    if c_symbol:
        declaration = {"abi": ABI, "symbol": c_symbol}
        if c_signature:
            declaration["signature"] = c_signature
        operations.append({"op": "put_export", "interface": {"local": interface["id"]},
                           "declaration": declaration})
    return operations


def publish_package(call, name, dependencies, declarations):
    workspace = call("create_package", {"name": name, "language_version": EDITION})
    operations = [
        {"op": "set_version", "version": FIXTURE_VERSION, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *({"op": "pin_dependency", "name": dependency, "version": package["version"],
           "expected_version": None} for dependency, package in dependencies.items()),
        *declarations,
    ]
    updated = call("apply_change_set", {
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": FIXTURE_VERSION, "operations": operations,
    })
    return call("commit_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": updated["revision"],
    })


def load_libc(call, *, pinned_fiber=False, blocking_offload=False, stackless_handoff=False):
    snapshots = {}
    for key, directory in (
        ("syscall_builtin", "builtin"),
        ("syscalls", "syscalls"),
        ("libc_runtime", "builtin.libc-runtime"),
        ("libc", "libc"),
    ):
        path = str(PACKAGES / directory)
        snapshots[key] = {**call("import_package", {"path": path}), "package_path": path}
    snapshots["builtin"] = publish_builtins(
        call, host_threads=True, libc=True, pinned_fiber=pinned_fiber,
        blocking_offload=blocking_offload, stackless_handoff=stackless_handoff,
    )
    return snapshots
