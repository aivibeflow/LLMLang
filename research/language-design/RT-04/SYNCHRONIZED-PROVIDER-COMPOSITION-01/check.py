"""Replay three distinct provider composition probes against a prepared Toolchain."""
import ctypes
import hashlib
import json
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons
from atomic_builtins import publish
from c_import_target import VERSION, PLAIN, EDITION, binding
from c_pointer_target import function

TARGET = "linux-x86_64"
REGION = "synchronized_provider"
PROTOCOL = json.loads((HERE / "preregister.json").read_text())


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def command(*arguments, timeout=30, check=True):
    return subprocess.run(arguments, timeout=timeout, check=check, capture_output=True, text=True)


def package(client, name):
    return client.call("create_package", {"name": name, "language_version": EDITION})["workspace_id"]


def apply(client, workspace, revision, label, operations, succeeds=True):
    return client.call("apply_change_set", apply_request(workspace, revision, label, operations), succeeds=succeeds)


def record(package_name, id, name, fields, parents=()):
    qualified = f"{package_name}.{name}"
    return [
        {"op": "put_structure", "id": id, "name": qualified, "parents": list(parents),
         "fields": fields, "copy_policy": "copyable"},
        {"op": "bind_structure", "name": qualified, "structure": local(id), "expected_structure": None},
    ]


def snapshot(client, change):
    report = client.call("verify_workspace", scope(change))["report"]
    assert report["ok"], report
    built = client.call("commit_workspace", scope(change))
    assert client.call("import_package", {"path": built["package_path"]})["snapshot_id"] == built["snapshot_id"]
    return built["snapshot_id"]


def build(client, identity, optimize, **options):
    return client.call("build_package", {"snapshot_id": identity, "target": TARGET,
                                        "optimize": optimize, **options})


def region(client):
    builtin = publish(client.call, host_threads=True)
    workspace = package(client, REGION)
    left = {"op": "field", "role": "source", "state": "current", "path": ["balance"]}
    right = {**left, "role": "destination"}
    total = {"op": "binary", "operator": "add", "left": left, "right": right}
    changed = apply(client, workspace, 0, "declare", [
        VERSION, PLAIN,
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        *record(REGION, "account", "Account", [{"name": "balance", "type": "I64"}]),
        *record(REGION, "ledger", "Ledger", [
            {"name": side, "type": {"struct_impl_hash": local("account")}} for side in ("left", "right")
        ] + [{"name": "journal", "type": "I64"}]),
        {"op": "put_state_contract", "id": "domain", "kind": "domain",
         "state_signature": {"compatibility": "runtime", "roles": [
             {"name": side, "shape": {"struct_impl_hash": local("account")}}
             for side in ("source", "destination")]},
         "rules": [{"kind": "invariant", "check_boundary": "transaction_commit",
                    "predicate": {"op": "binary", "operator": "eq",
                                  "left": total, "right": {"op": "int", "value": 13}}}]},
    ])
    source = json.loads((HERE / "publication.body.json").read_text())["canonicalBody"]
    for key in ("ledger", "domain"):
        source = source.replace(f"@{key}@", changed["identities"][key])
    negative = source.replace("draft.journal = 1i64;", "builtin::atomic_store_i64(&phase, 9i64, Release); draft.journal = 1i64;", 1)
    def entry(body):
        return {**function("main", "() -> ExitStatus", body),
                "provided_contract": changed["identities"]["plain"]}

    error = apply(client, workspace, changed["revision"], "in-edit-barrier", [entry(negative)], succeeds=False)
    assert "shared managed update requires a shared region borrow" in error["message"], error
    interface, binder = binding("main")
    interface["public_contract"] = changed["identities"]["plain"]
    changed = apply(client, workspace, changed["revision"], "publish", [entry(source), interface, binder])
    identity = snapshot(client, changed)
    rows = []
    for optimize in PROTOCOL["optimization"]:
        output = build(client, identity, optimize)
        artifact = Path(output["artifact"])
        try:
            observed = command(str(artifact), timeout=10, check=False)
            assert observed.returncode == 0, vars(observed)
            rows.append({"optimize": optimize, "artifact_sha256": digest(artifact), "exit": observed.returncode})
        finally:
            artifact.unlink()
    return {"snapshot": identity, "implementation": changed["identities"]["main"],
            "in_edit_phase_refusal": error, "runs": rows}


def mid_edit(root):
    source = ROOT / "draft/src/server/native_region_runtime.rs"
    harness = HERE / "mid_edit.rs"
    rows = []
    for optimize in PROTOCOL["optimization"]:
        exe = root / "mid-edit"
        command(os.environ.get("RUSTC", "rustc"), "--edition=2021", "-C",
                f"opt-level={3 if optimize else 0}", str(harness), "-o", str(exe))
        try:
            observed = [json.loads(line) for line in command(str(exe), timeout=10).stdout.splitlines()]
            expected = [
                {"accepted": True, "during": [9, 4, 0], "competing_writer_entered": False,
                 "competing_writer_accepted": False, "after": [6, 7, 1], "retry": None},
                {"accepted": False, "during": [9, 4, 0], "competing_writer_entered": False,
                 "competing_writer_accepted": False, "after": [9, 4, 0], "retry": [6, 7, 1]},
            ]
            assert observed == expected, observed
            rows.append({"optimize": optimize, "artifact_sha256": digest(exe), "observed": observed})
        finally:
            exe.unlink()
    return {"runtime_source_sha256": digest(source), "runs": rows}


def refusal(client, name, operations, label):
    workspace = package(client, name)
    params = apply_request(workspace, 0, label, operations)
    response = client.client.call_tool("apply_change_set", params)
    if response.get("isError"):
        error, = [json.loads(piece["text"]) for piece in response["content"]]
        return {"phase": "apply_change_set", "error": error}
    changed = response["structuredContent"]
    identity = snapshot(client, changed)
    error = client.call("build_package", {"snapshot_id": identity, "target": TARGET,
                                         "artifact_kind": "c_shared"}, succeeds=False)
    message = error["message"]
    compiler_diagnostics = re.findall(r"^error(?:\[E\d+\])?: (.+)$", message, re.MULTILINE)
    relevant_types = re.findall(r"expected reference `([^`]+)`\s+found reference `([^`]+)`", message)
    return {"phase": "build_package", "error": {"code": error["code"],
            "message": "\n".join(compiler_diagnostics) if compiler_diagnostics else message,
            "reference_types": relevant_types,
            "callable_types": [line.strip() for line in message.splitlines()
                               if "extern \"C\" fn(" in line]}}


def inheritance(client):
    def fixture(name, selector):
        parent_fields = [{"name": "amount", "type": "I64"}]
        base_borrow = json.dumps({"borrow": "shared", "type": f"Structure<{name}.Base>"}, separators=(",", ":"))
        read = function("read", f"(base: {base_borrow}) -> I64", "{ base.amount * 3i64 + 2i64 }")
        body = f"""{{
            let owner = record::{name}::Child {{
                parent: record::{name}::Base {{ amount: amount }},
                shadow: record::{name}::Other {{ amount: amount }},
            }};
            {name}::read({selector})
        }}"""
        return [
            VERSION, PLAIN,
            *record(name, "base", "Base", parent_fields),
            *record(name, "other", "Other", parent_fields),
            *record(name, "child", "Child", [{"name": "shadow", "type": {"struct_impl_hash": local("other")}}],
                    [{"name": "parent", "struct_impl_hash": local("base")}]),
            read, *binding("read"),
            function("project", "(amount: I64) -> I64", body), *binding("project", exported=True),
        ]

    name = "explicit_base"
    workspace = package(client, name)
    changed = apply(client, workspace, 0, "project-parent", fixture(name, "&owner.parent"))
    identity = snapshot(client, changed)
    runs = []
    for optimize in PROTOCOL["optimization"]:
        output = build(client, identity, optimize, artifact_kind="c_shared")
        library = Path(output["artifact"])
        try:
            probe = ctypes.CDLL(str(library)).llmlang_c_project
            probe.argtypes = [ctypes.c_int64]
            probe.restype = ctypes.c_int64
            value = probe(7)
            assert value == 3 * 7 + 2, value
            runs.append({"optimize": optimize, "artifact_sha256": digest(library), "observed": value})
        finally:
            library.unlink()

    refused = {}
    for label, selector in (("implicit-child", "&owner"), ("same-layout-other", "&owner.shadow")):
        name = "incompatible_" + label.replace("-", "_")
        execution = refusal(client, name, fixture(name, selector), label)
        diagnostic = execution["error"]["message"]
        types, = execution["error"]["reference_types"]
        assert "mismatched types" in diagnostic and types[0] != types[1], execution
        refused[label] = execution
    return {"snapshot": identity, "implementation": changed["identities"]["project"],
            "runs": runs, "refused": refused}


def dispatch(client, root):
    def fixture(callback_type):
        return [VERSION, PLAIN, function("route", f"(callback: {callback_type}, left: I32, right: I32) -> I32",
                                       """{
                match unsafe { c_invoke(callback, left, right) } {
                    Some(result) => result,
                    None => -99i32,
                }
            }"""), *binding("route", exported=True)]

    workspace = package(client, "explicit_callback")
    changed = apply(client, workspace, 0, "route", fixture("CFunction<I32,I32,I32>"))
    identity = snapshot(client, changed)
    runs = []
    for optimize in PROTOCOL["optimization"]:
        output = build(client, identity, optimize, artifact_kind="c_shared")
        library = Path(output["artifact"])
        probe = root / "foreign-caller"
        try:
            command("cc", "-std=c17", "-Wall", "-Wextra", "-Werror", str(HERE / "caller.c"),
                    str(library), f"-Wl,-rpath,{library.parent}", "-o", str(probe))
            observed = [int(line) for line in command(str(probe)).stdout.splitlines()]
            assert observed == [38 + 5, 38 - 5, -99], observed
            runs.append({"optimize": optimize, "artifact_sha256": digest(library),
                         "probe_sha256": digest(probe), "observed": observed})
        finally:
            library.unlink()
            probe.unlink(missing_ok=True)
    refused = refusal(client, "incompatible_callback", fixture("CFunction<I32,I32>"),
                      "incompatible-callback")
    message = refused["error"]["message"].lower()
    assert "argument" in message or "arity" in message or (
        "mismatched types" in message and refused["error"]["callable_types"]
    ), refused
    return {"snapshot": identity, "implementation": changed["identities"]["route"],
            "runs": runs, "refused": refused}


def main():
    binary = os.environ["LLMLANG_SERVER_RESEARCH"]
    result = {"server_sha256": digest(binary), "target": TARGET,
              "rustc": command(os.environ.get("RUSTC", "rustc"), "--version").stdout.strip(),
              "cc": command("cc", "--version").stdout.splitlines()[0]}
    with tempfile.TemporaryDirectory(prefix="provider-composition-") as scratch:
        root = Path(scratch)
        try:
            with server(binary, root / "mcp") as client:
                result["ordinary_region"] = region(client)
                result["inheritance"] = inheritance(client)
                result["dispatch"] = dispatch(client, root)
            result["runtime_mid_edit"] = mid_edit(root)
        finally:
            shutdown_suite_daemons()
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
