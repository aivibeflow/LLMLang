"""Observe ordinary discovery and explicit application dependency pins."""
import argparse
import ctypes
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
PLAN = json.loads((HERE / "protocol.json").read_bytes())
PROVIDER = PLAN["provider"]
TARGET = PLAN["target"]
DISCOVERY = "find_functions_by_parameter_types"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from associated_operations_target import function, publish_as, version
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def digest(path):
    with Path(path).open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def wire(client, receipt, label, method, arguments, *, success=True):
    reply = client.client.call_tool(method, arguments)
    receipt["calls"].append({"label": label, "method": method, "arguments": arguments, "reply": reply})
    if reply.get("isError", False) == success:
        raise ValueError(f"{label}: unexpected MCP disposition at {method}")
    if "structuredContent" in reply:
        return reply["structuredContent"]
    return json.loads(reply["content"][0]["text"])


def edit(client, receipt, label, workspace, ops, *, success=True):
    request = apply_request(workspace["workspace_id"], workspace["revision"], label, ops)
    return wire(client, receipt, label, "apply_change_set", request, success=success)


def new(client, receipt, label, name):
    return wire(client, receipt, label, "create_package", {"name": name, "language_version": PLAN["edition"]})


def contract(name, predicate):
    return {"op": "put_contract", "id": name, "rules": [{"kind": "ensures", "predicate": predicate}]}


def interface(id, name, required):
    return {"op": "put_interface", "id": id, "name": f"{PROVIDER}.{name}", "public_contract": local(required)}


def bind(interface_id, implementation, axes, previous=None):
    return {"op": "bind", "interface": interface_id, "implementation": implementation,
            "arch": axes[0], "os": axes[1], "expected_implementation": previous}


def inspect(client, receipt, label, subject):
    ids = {key: subject[key] for key in ("snapshot_id",) if subject.get(key)}
    if not ids:
        ids = {"workspace_id": subject["workspace_id"]}
    return wire(client, receipt, label, "inspect_spg", ids)


def publish(client, receipt, label, workspace):
    wire(client, receipt, label + "_verify", "verify_workspace", scope(workspace))
    saved = wire(client, receipt, label + "_commit", "commit_workspace", scope(workspace))
    inspect(client, receipt, label + "_graph", saved)
    return saved


def provider_initial(client, receipt):
    created = new(client, receipt, "provider_create", PROVIDER)
    ops = [version("1")]
    for name, item in PLAN["providers"].items():
        ops += [contract(name + "_provided", item["ensures"]),
                function(name, PLAN["signature"], item["canonicalBody"], local(name + "_provided"))]
    for name, predicate in PLAN["public"]["1"].items():
        ops += [contract(name + "_public", predicate), interface(name, name, name + "_public")]
        ops += [bind(local(name), local(implementation), (arch, os))
                for arch, os, implementation in PLAN["rows"]["1"][name]]
    work = edit(client, receipt, "provider_v1_author", created, ops)
    return publish(client, receipt, "provider_v1", work), work["identities"]


def provider_successor(client, receipt, label, base, ids):
    old = base["version"]
    workspace = wire(client, receipt, label + "_open", "open_workspace", {"snapshot_id": base["snapshot_id"]})
    ops = [version(label, old)]
    if label == "2":
        ops += [contract("score_public_v2", PLAN["public"]["2"]["score"]),
                interface("score_v2", "score", "score_public_v2")]
        ops += [bind(local("score_v2"), ids[name], (arch, os), ids[name])
                for arch, os, name in PLAN["rows"]["2"]["score"]]
    else:
        arch, os, name = PLAN["rows"]["3"]["score"][-1]
        ops.append(bind(ids["score_v2"], ids[name], (arch, os)))
    saved = edit(client, receipt, "provider_v" + label + "_author", workspace, ops)
    ids.update(saved["identities"])
    return publish(client, receipt, "provider_v" + label, saved)


def pin(version_name, previous=None):
    return {"op": "pin_dependency", "name": PROVIDER, "version": version_name, "expected_version": previous}


def discover(client, receipt, label, work, *, parameter="I32", success=True, **options):
    query = {"scope": scope(work), "parameters": [{"type": {"descriptor": parameter}, "passing": "value"}],
             "target": TARGET, **options}
    return wire(client, receipt, label, DISCOVERY, query, success=success)


def application(client, receipt, label, work):
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    body = PLAN["dependency_call"]["canonicalBody"]
    export = {"op": "put_export", "interface": local("measure_api"),
              "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_measure"}}
    work = edit(client, receipt, label + "_author", work, [
        version("1"), plain, function("measure", "() -> I32", body), *publish_as("measure"), export])
    snap = publish(client, receipt, label, work)
    request = {"snapshot_id": snap["snapshot_id"], "target": TARGET, "optimize": False, "artifact_kind": "c_shared"}
    built = wire(client, receipt, label + "_build", "build_package", request)
    path = Path(built["artifact"])
    # Independent caller invokes the generated exported wrapper.
    probe = ctypes.CDLL(str(path)).llmlang_c_measure
    probe.argtypes = []
    probe.restype = ctypes.c_int32
    receipt["native"][label] = {"snapshot_id": snap["snapshot_id"], "path": str(path),
                                "sha256": digest(path), "return": probe()}


def trials(client, writer, receipt):
    receipt["tools_list"] = client.request("tools/list")["tools"]
    first, ids = provider_initial(writer, receipt)
    work = new(client, receipt, "app_create", "arithmetic_active")
    discover(client, receipt, "unpinned", work)
    pinned = edit(client, receipt, "pin_v1", work, [pin("1")])
    inspect(client, receipt, "before_provider_edit", pinned)
    discover(client, receipt, "discover_v1", pinned)
    first_page = discover(client, receipt, "first_page", pinned, limit=1)
    cursor = first_page["next_cursor"]
    discover(client, receipt, "second_page", pinned, cursor=cursor)
    second = provider_successor(writer, receipt, "2", first, ids)
    inspect(client, receipt, "after_provider_edit", pinned)
    discover(client, receipt, "retained_discovery", pinned)
    discover(client, receipt, "retained_page", pinned, cursor=cursor)
    retained = new(client, receipt, "retained_app_create", "arithmetic_retained")
    retained = edit(client, receipt, "retained_app_pin", retained, [pin("1")])
    application(client, receipt, "retained_app", retained)
    active = edit(client, receipt, "pin_v2", pinned, [pin("2", "1")])
    inspect(client, receipt, "v2_before_refusals", active)
    discover(client, receipt, "discover_v2", active)
    discover(client, receipt, "stale_scope", pinned, success=False)
    discover(client, receipt, "stale_cursor", active, cursor=cursor, success=False)
    edit(client, receipt, "stale_pin", pinned, [pin("2", "1")], success=False)
    edit(client, receipt, "wrong_prior_pin", active, [pin("2", "1")], success=False)
    discover(client, receipt, "absent_signature", active, parameter="Bool")
    inspect(client, receipt, "v2_after_refusals", active)
    application(client, receipt, "active_app", active)
    provider_successor(writer, receipt, "3", second, ids)
    tied = new(client, receipt, "tie_app_create", "arithmetic_tie")
    tied = edit(client, receipt, "pin_v3", tied, [pin("3")])
    inspect(client, receipt, "tie_app_graph", tied)
    discover(client, receipt, "ambiguous_score", tied)
    inspect(client, receipt, "retained_provider_v1", first)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    executable = args.server.resolve(strict=True)
    subprocess.run(["git", "diff", "--exit-code", PLAN["baseline"], "--", "draft"],
                   cwd=ROOT, check=True, capture_output=True)
    receipt = {"baseline": PLAN["baseline"], "platform": platform.platform(),
               "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
               "server_sha256": digest(executable), "calls": [], "native": {},
               "tools": {name: subprocess.check_output([name, "--version"], text=True).splitlines()[0]
                         for name in ("rustc", "cargo", "z3")},
               "input_sha256": {name: digest(HERE / name) for name in ("protocol.json", "check.py")}}
    try:
        with TemporaryDirectory(prefix="rt35-exact-dependency-", dir=ROOT.parent) as path:
            with server(executable, Path(path), timeout=90) as client:
                with server(executable, Path(path), timeout=90) as writer:
                    trials(client, writer, receipt)
    except BaseException as error:
        receipt["interruption"] = repr(error)
        raise
    finally:
        try:
            shutdown_suite_daemons()
        finally:
            with args.output.open("wb") as output:
                with gzip.GzipFile(fileobj=output, mode="wb", filename="", mtime=0) as archive:
                    archive.write(json.dumps(receipt, sort_keys=True, indent=2).encode() + b"\n")


if __name__ == "__main__":
    main()
