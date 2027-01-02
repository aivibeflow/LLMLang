"""Pair ordinary Toolchain HTTP clients against a competing dirty Git checkout."""

import argparse
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import secrets
import shutil
import signal
import stat
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = "153976c60f209f761da543f3a8b7e3e3760287f9"
SERVER = "70823ae56b6038707a768520efd091b3ef590924517001aed16266ee63f169d8"
PRIOR = ROOT / "research/toolchain-and-collaboration/RT-19/PERSISTENT-MCP-WORKSPACE-RECOVERY-01/run.py"
OLD, NEW = "1.0.0", "2.0.0"
KEY = "paired-edit"
GIT_ENV = os.environ | {
    "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1", "GIT_OPTIONAL_LOCKS": "0",
    "GIT_AUTHOR_NAME": "RT-19 fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
    "GIT_COMMITTER_NAME": "RT-19 fixture", "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
    "GIT_AUTHOR_DATE": "2000-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2000-01-01T00:00:00Z",
}
ATTEMPTS = []


def git(path, *args):
    return subprocess.run(["git", "-c", "core.hooksPath=/dev/null", "-C", path, *args], env=GIT_ENV,
                          capture_output=True, check=True, timeout=30).stdout


def object_hash(data):
    return sha256(data).hexdigest()


def dump(path):
    return json.loads(path.read_bytes())


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def write_result(path, value):
    path.write_bytes(gzip.compress(json.dumps(value, sort_keys=True, indent=2).encode() + b"\n", mtime=0))


def package(path):
    return {
        "files": {file.relative_to(path).as_posix(): object_hash(file.read_bytes())
                  for file in sorted(path.rglob("*")) if file.is_file()},
        "tables": {name: (path / name).read_text() for name in (
            "package.json", "functions.json", "manifest.json", "verification_obligations.json",
        )},
    }


def git_state(repo):
    return {
        "head": git(repo, "rev-parse", "HEAD").decode().strip(),
        "tree": git(repo, "rev-parse", "HEAD^{tree}").decode().strip(),
        "index": git(repo, "write-tree").decode().strip(),
        "status": git(repo, "status", "--porcelain=v1", "--untracked-files=all").decode().splitlines(),
        "tracked_fixture": {key: git(repo, "show", f"HEAD:fixture/{key}").decode()
                            for key in ("package.json", "manifest.json", "functions.json")},
        "index_rows": git(repo, "ls-files", "-s").decode().splitlines(),
        "fixture": package(repo / "fixture"),
        "dependency": package(repo / "dependency"),
    }


def rpc(client, step, tool, args):
    response = client.request("tools/call", name=tool, arguments=args)
    value = json.loads(response["content"][0]["text"])
    if "structuredContent" in response:
        assert response["structuredContent"] == value
    row = {"step": step, "tool": tool, "arguments": args, "error": response.get("isError", False),
           "response": value}
    ATTEMPTS.append(row)
    return value


def bootstrap(prior, server, seed, backend):
    state, repo = seed / "state", seed / "git"
    repo.mkdir(parents=True)
    git(repo, "init", "-q", "-b", "main", "--object-format=sha1")
    token = secrets.token_hex(32)
    with prior["daemon"](server, state, backend, token) as (_, url):
        with prior["client"]("bundled", url, token) as client:
            published, identities = {}, None
            for name, number in (("dependency", 11), ("fixture", 42)):
                workspace = client.call("create_package", {"name": name, "language_version": "0.1.0.0.0"})
                operations = prior["first_operations"](result=number, promised=number)
                if name == "fixture":
                    operations.append({"op": "pin_dependency", "name": "dependency", "version": OLD,
                                       "expected_version": None})
                authored = client.call("apply_change_set", prior["apply_request"](
                    workspace["workspace_id"], workspace["revision"], "seed", operations))
                published[name] = client.call("commit_workspace", prior["scope"](authored))
                if name == "fixture":
                    identities = authored["identities"]
            snapshot = published["fixture"]["snapshot_id"]
            hashes = {name: prior["read_object"](client, f"llmlang://snapshot/{snapshot}/object/functions/{identities[name]}")[
                "content_hash"] for name in ("add", "main")}
            edits = {}
            for role in ("a", "b"):
                workspace = client.call("open_workspace", {"snapshot_id": snapshot})
                ops = prior["second_operations"](identities, hashes)
                if role == "b":
                    ops[1]["rules"][0]["predicate"] = "result == 44"
                    ops[2]["canonical_body"] = [["return", ["i64", 44]]]
                edits[role] = prior["apply_request"](workspace["workspace_id"], workspace["revision"], KEY, ops)
    for name, published_package in published.items():
        shutil.copytree(published_package["package_path"], repo / name)
    git(repo, "add", ".")
    git(repo, "commit", "-q", "--no-gpg-sign", "-m", "Select exact predecessor")
    external_state = seed / "outside-state"
    shutil.copytree(state, external_state)
    with prior["daemon"](server, external_state, backend, token) as (_, url):
        with prior["client"]("bundled", url, token) as client:
            authored = client.call("apply_change_set", edits["b"])
            verified = client.call("verify_workspace", prior["scope"](authored))
            assert verified["report"]["report"]["status"] == "VERIFIED"
            export = client.call("commit_workspace", prior["scope"](authored))
    return {"edits": edits, "baseline_pins": identities, "publications": published,
            "external": export, "external_authoring": authored, "external_verified": "VERIFIED"}


def catalog(prior, directory, backend, inputs):
    state = prior["read_catalog"](directory, backend, "state")
    snapshots = {key: {"name": row["name"], "selection": row["selection"],
                       "dependencies": row["manifest"]["dependencies"]}
                 for key, row in state["snapshots"].items()}
    workspaces = {role: state["workspaces"][edit["workspace_id"]]
                  for role, edit in inputs["edits"].items()}
    projected = {role: {"revision": item["revision"], "base_snapshot": item["base_snapshot"],
                        "committed": item.get("committed"), "receipts": item["requests"],
                        "program_digest": object_hash(encode(item["program"])),
                        "dependencies": item["program"]["manifest"]["dependencies"]}
                 for role, item in workspaces.items()}
    return {"snapshots": snapshots, "workspaces": projected,
            "pending": prior["read_catalog"](directory, backend, "pending")}


def scope(edit):
    return {"workspace_id": edit["workspace_id"], "expected_revision": edit["expected_revision"] + 1}


def spg(client, ref):
    arguments = {"table": "functions"} | ref
    return rpc(client, "read_spg", "inspect_spg", arguments)


def inspect(client, edits):
    return {role: {
        "view": rpc(client, "inspect", "inspect_workspace", {"workspace_id": edit["workspace_id"]}),
        "spg": spg(client, {"workspace_id": edit["workspace_id"]}),
    } for role, edit in edits.items()}


def auth_status(prior, url, token=None):
    headers = {"Content-Type": "application/json", "Accept": "application/json"}
    if token is not None:
        headers["Authorization"] = f"Bearer {token}"
    status, _, _ = prior["http_post"](url, headers, {"jsonrpc": "2.0", "id": 1, "method": "tools/list"})
    return status


def run_cell(prior, server, root, seed, inputs, backend, client_name, order):
    first_row = len(ATTEMPTS)
    state, repo = root / "state", root / "git"
    shutil.copytree(seed / "state", state)
    shutil.copytree(seed / "git", repo)
    initial_git = git_state(repo)
    token, new_token = secrets.token_hex(32), secrets.token_hex(32)
    edits = inputs["edits"]
    stale = edits["a"] | {"idempotency_key": "fresh-stale"}
    changed = edits["a"] | {"expected_revision": 1}
    with prior["daemon"](server, state, backend, token) as (process, url):
        permissions = {"mode_before": stat.S_IMODE((state / "endpoint").stat().st_mode),
                       "anonymous_before": auth_status(prior, url)}
        with prior["client"](client_name, url, token) as client:
            tools = client.request("tools/list")["tools"]
            accepted = {role: rpc(client, f"apply_{role}", "apply_change_set", edit) for role, edit in edits.items()}
            rpc(client, "stale_before", "apply_change_set", stale)
            rpc(client, "changed_before", "apply_change_set", changed)
            open_before = inspect(client, edits)
        before = catalog(prior, state, backend, inputs)
        process.kill()
        process_exit = process.wait(timeout=10)
    shutil.rmtree(repo / "fixture")
    shutil.copytree(inputs["external"]["package_path"], repo / "fixture")
    dirty_git = git_state(repo)
    final_dir = state / f"packages/fixture/{NEW}"
    with prior["daemon"](server, state, backend, new_token) as (_, url):
        permissions |= {"mode_after": stat.S_IMODE((state / "endpoint").stat().st_mode),
                        "anonymous_after": auth_status(prior, url),
                        "retired_after": auth_status(prior, url, token)}
        restarted = catalog(prior, state, backend, inputs)
        with prior["client"](client_name, url, new_token) as client:
            open_after = inspect(client, edits)
            replayed = {role: rpc(client, f"replay_{role}", "apply_change_set", edit) for role, edit in edits.items()}
            rpc(client, "stale_after", "apply_change_set", stale)
            rpc(client, "changed_after", "apply_change_set", changed)
            actions = {
                "external_import": ("import_package", {"path": str(repo / "fixture")}),
                "commit_a": ("commit_workspace", scope(edits["a"])),
                "commit_b": ("commit_workspace", scope(edits["b"])),
            }
            sequence = ("external_import", "commit_a", "commit_b") if order == "import_first" else (
                "commit_a", "external_import", "commit_b")
            replies = {step: rpc(client, step, *actions[step]) for step in sequence}
            selected = replies[sequence[0]]["snapshot_id"]
            old_spg = spg(client, {"snapshot_id": inputs["publications"]["fixture"]["snapshot_id"]})
            selected_spg = spg(client, {"snapshot_id": selected})
            open_final = inspect(client, edits)
            role = "b" if order == "import_first" else "a"
            final_retry = rpc(client, "final_retry", "apply_change_set", edits[role])
    return {
        "permissions": permissions, "initial_git": initial_git, "dirty_git": dirty_git,
        "final_git": git_state(repo), "process_exit": process_exit,
        "tools": {tool["name"]: tool["inputSchema"] for tool in tools},
        "before": before, "restarted": restarted, "final_catalog": catalog(prior, state, backend, inputs),
        "accepted": accepted, "replayed": replayed, "open_before": open_before, "open_after": open_after,
        "open_final": open_final, "final_retry": final_retry, "old_spg": old_spg,
        "selected_spg": selected_spg, "selected": selected, "export": package(final_dir) if final_dir.exists() else None,
        "retained_export": package(state / f"packages/fixture/{OLD}"),
        "attempts": ATTEMPTS[first_row:],
    }


def run(server, scratch, output):
    prior = runpy.run_path(str(PRIOR))
    digest = object_hash(server.read_bytes())
    assert digest == SERVER
    paths = ("draft/src/server", "draft/src/library", "draft/build/server", str(PRIOR.relative_to(ROOT)))
    assert not git(ROOT, "diff", BASE, "--", *paths)
    result = {"source": BASE, "seed": os.environ.get("PYTHONHASHSEED"), "server_sha256": digest,
              "python": sys.version.split()[0], "git": git(ROOT, "--version").decode().strip(), "backends": {}}
    try:
        for backend in ("json", "sqlite"):
            seed = scratch / backend / "seed"
            inputs = bootstrap(prior, server, seed, backend)
            cells = {}
            result["backends"][backend] = {"input": inputs, "cells": cells}
            for order in ("import_first", "commit_first"):
                cells[order] = {}
                for client in ("bundled", "independent"):
                    cells[order][client] = run_cell(prior, server, seed.parent / f"{order}-{client}",
                                                    seed, inputs, backend, client, order)
                    write_result(output, result)
    except Exception as error:
        result["failure"] = {"type": type(error).__name__, "message": str(error), "attempts": ATTEMPTS}
        write_result(output, result)
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--scratch", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="version-arbitration-", dir=args.scratch) as work:
        run(args.server.resolve(), Path(work), args.output.resolve())


if __name__ == "__main__":
    main()
