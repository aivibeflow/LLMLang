"""Record the preregistered settlement cases at the stock MCP entry points."""
import argparse
import gzip
from hashlib import file_digest
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = json.loads((HERE / "bodies.json").read_bytes())
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from associated_operations_target import borrow, function, publish_as, version
from c_import_target import EDITION, PLAIN, binding, declaration, make_archive
from mcp_e2e import RpcError, apply_request, local, scope, server, shutdown_suite_daemons
from atomic_builtins import publish

OWNER = "Structure<settlement.Owner>"
BUFFER = "record::settlement::Buffer { payload: 7i64 }"
LOAN = f"let separate = {BUFFER}; let loan = &separate;"
REPLACEMENTS = {"OWNER": OWNER, "SHARED": borrow("Structure<settlement.Buffer>", "shared"),
                "EXCLUSIVE": borrow(OWNER, "exclusive")}


def digest(path):
    with Path(path).open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def observe(client, row, method, arguments):
    try:
        result = client.client.call_tool(method, arguments)
    except RpcError as error:
        result = {"rpc_error": str(error), "isError": True}
    row.append({"method": method, "arguments": arguments, "result": result})
    if not result.get("isError", False):
        return result["structuredContent"]
    return None


def put(label, contract=None, *, name=None, **replacements):
    source = BODIES[label]
    signature, body = source["signature"], source["canonicalBody"]
    for key, value in (REPLACEMENTS | replacements).items():
        signature = signature.replace("@" + key + "@", value)
        body = body.replace("@" + key + "@", value)
    return function(name or label, signature, body, contract)


def edit(client, row, workspace, key, changes):
    return observe(client, row, "apply_change_set",
                   apply_request(workspace["workspace_id"], workspace["revision"], key, changes))


def close_edit(client, row, workspace):
    if workspace is not None:
        observe(client, row, "verify_workspace", scope(workspace))
        return observe(client, row, "commit_workspace", scope(workspace))
    return None


def setup(client, row, builtin, archive):
    workspace = observe(client, row, "create_package", {"name": "settlement", "language_version": EDITION})
    changes = [version("1"), PLAIN,
               {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None}]
    for name in ("acquire", "alive", "event", "ready", "attempt", "recover", "dump", "closed"):
        foreign = declaration(name, "settlement_" + name, archive)
        if name == "attempt":
            foreign["signature"] = "(fd: I32, retain: I32, borrowed: I32) -> I32"
            foreign["c_import"]["signature"]["parameters"] = ["int", "int", "int"]
        changes += [foreign, *binding(name, target=True)]
    changes += [
        {"op": "put_structure", "id": "owner", "name": "settlement.Owner", "parents": [],
         "fields": [{"name": "fd", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
        {"op": "bind_structure", "name": "settlement.Owner", "structure": local("owner"),
         "expected_structure": None},
        {"op": "put_structure", "id": "buffer", "name": "settlement.Buffer", "parents": [],
         "fields": [{"name": "payload", "type": "I64"}], "copy_policy": "copyable"},
        {"op": "bind_structure", "name": "settlement.Buffer", "structure": local("buffer"),
         "expected_structure": None},
        put("dispose"), *publish_as("dispose", "settlement.Owner.dispose"),
        put("release"), *publish_as("release")]
    authored = edit(client, row, workspace, "base", changes)
    initial = close_edit(client, row, authored)
    return initial, authored["identities"]["plain"] if authored else None


def arm(label, contract):
    if label == "typed_offload":
        names = ("typed_provider", "typed_offload")
        return [entry for name in names for entry in (put(name, contract), *publish_as(name, contract=contract))]
    if label == "cancel":
        helpers = [operation for name in ("sync_acquire", "sync_event", "sync_ready", "sync_closed")
                   for operation in (put(name, contract), *publish_as(name, contract=contract))]
        return [*helpers, put("worker", contract), *publish_as("worker", contract=contract),
                put("peer", contract), *publish_as("peer", contract=contract),
                put("cancel_main", contract, name="main"), *publish_as("main", contract=contract)]
    loan = f"let loan; {{ let separate = {BUFFER}; loan = &separate; }}" if label == "expired" else LOAN
    after = "let _second = settlement::release(owner, loan, 0i32);" if label == "moved" else ""
    return [put("consume", contract, name="main", LOAN=loan, AFTER=after,
                RETAIN=str(int(label == "retain"))), *publish_as("main", contract=contract)]


def run_arms(author, fresh, base, contract, evidence):
    for label in PROTOCOL["roster"]:
        row = {"case": label, "calls": []}
        evidence["trials"].append(row)
        calls = row["calls"]
        workspace = observe(author, calls, "open_workspace", {"snapshot_id": base["snapshot_id"]})
        if label == "budget":
            observe(author, calls, "verify_workspace", scope(workspace) | {"termination_budget": 1})
            observe(author, calls, "verify_workspace", scope(workspace))
            continue
        authored = edit(author, calls, workspace, label, [version(label, "1"), *arm(label, contract)])
        committed = close_edit(author, calls, authored)
        if committed is None:
            continue
        loaded = observe(fresh, calls, "import_package", {"path": committed["package_path"]})
        if loaded is None:
            continue
        artifact = observe(fresh, calls, "build_package", {"snapshot_id": loaded["snapshot_id"],
                                                           "target": "linux-x86_64", "optimize": False})
        if artifact is None:
            continue
        row["artifact_sha256"] = digest(artifact["artifact"])
        if label in ("consume", "retain", "cancel"):
            try:
                result = subprocess.run([artifact["artifact"]], text=True, capture_output=True, timeout=10)
                row["process"] = {"exit": result.returncode, "stdout": result.stdout, "stderr": result.stderr}
            except subprocess.TimeoutExpired as error:
                row["process"] = {"timeout": 10, "stdout": (error.stdout or b"").decode(),
                                  "stderr": (error.stderr or b"").decode()}


def run(executable, evidence):
    with TemporaryDirectory(prefix="typed-settlement-", dir=ROOT.parent) as folder:
        scratch = Path(folder)
        archive = make_archive(scratch, "typed_settlement", (HERE / "provider.c").read_text())
        evidence["archive_sha256"] = digest(archive)
        with server(executable, scratch / "author", timeout=90) as author:
            with server(executable, scratch / "imported", timeout=90) as fresh:
                builtin_calls = evidence["builtin_calls"]

                def setup_builtin(method, arguments):
                    result = observe(author, builtin_calls, method, arguments)
                    if result is None:
                        raise RuntimeError(f"builtin setup failed at {method}")
                    return result

                builtin = publish(setup_builtin, host_threads=True, blocking_offload=True)
                observe(fresh, evidence["setup"], "import_package", {"path": builtin["package_path"]})
                fresh.install_archives(archive)
                base, contract = setup(author, evidence["setup"], builtin, archive)
                if base is not None:
                    run_arms(author, fresh, base, contract, evidence)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    executable = args.server.resolve(strict=True)
    evidence = {"baseline": PROTOCOL["baseline"], "platform": platform.platform(), "trials": [],
                "setup": [], "builtin_calls": [], "server_sha256": digest(executable),
                "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
                "inputs_sha256": {name: digest(HERE / name) for name in
                                  ("protocol.json", "bodies.json", "provider.c", "check.py")},
                "tools": {name: subprocess.check_output([name, "--version"], text=True).splitlines()[0]
                          for name in ("rustc", "cargo", "cc", "ar", "z3")}}
    try:
        run(executable, evidence)
    except BaseException as error:
        evidence["interruption"] = repr(error)
        raise
    finally:
        try:
            shutdown_suite_daemons()
        finally:
            with args.output.open("wb") as output:
                with gzip.GzipFile(fileobj=output, mode="wb", filename="", mtime=0) as archive:
                    archive.write(json.dumps(evidence, indent=2, sort_keys=True).encode() + b"\n")


if __name__ == "__main__":
    main()
