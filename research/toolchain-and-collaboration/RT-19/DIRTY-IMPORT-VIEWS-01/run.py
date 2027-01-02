"""Compare authorized package imports against distinct HEAD, index and checkout views."""

import argparse
import asyncio
from hashlib import sha256
import importlib.metadata
import json
import os
from pathlib import Path
import platform
import runpy
import secrets
import shutil
import signal
import stat
import subprocess
from tempfile import TemporaryDirectory
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = json.loads((HERE / "bodies.json").read_bytes())
PHASES = {"head": "old", "index": "fresh", "worktree": "dirty"}
PACKAGES = ("dependency", "consumer")
STORES = ("json", "sqlite")
FRONTENDS = ("http", "mcp-stdio")


def raw_git(repo, *arguments, stdin=None):
    return subprocess.check_output(["git", "-C", str(repo), *arguments], input=stdin,
                                   env=os.environ | {"GIT_OPTIONAL_LOCKS": "0"})


def digest(data):
    return sha256(data).hexdigest()


def object_digest(value):
    return digest(json.dumps(value, sort_keys=True).encode())


def compare_pins(server):
    assert digest(server.read_bytes()) == PROTOCOL["server_sha256"]
    assert importlib.metadata.version("mcp") == PROTOCOL["mcp_version"]
    code = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    assert not raw_git(ROOT, "diff", "--name-only", PROTOCOL["server_source"], PROTOCOL["baseline"], "--", *code)
    for path, oid in PROTOCOL["git_objects"].items():
        assert raw_git(ROOT, "rev-parse", f"{PROTOCOL['baseline']}:{path}").decode().strip() == oid
        assert raw_git(ROOT, "hash-object", str(ROOT / path)).decode().strip() == oid


def kind_and_mode(path):
    mode = path.lstat().st_mode
    assert stat.S_ISREG(mode), path.name
    return f"{stat.S_IMODE(mode):04o}"


def refs(repo):
    return {
        "head": raw_git(repo, "rev-parse", "HEAD").decode().strip(),
        "head_tree": raw_git(repo, "rev-parse", "HEAD^{tree}").decode().strip(),
        "index_tree": raw_git(repo, "write-tree").decode().strip(),
    }


def tree_files(repo, commit):
    records = {}
    for row in raw_git(repo, "ls-tree", "-rz", commit).split(b"\x00"):
        if row:
            header, name = row.decode().split("\t", 1)
            git_mode, kind, oid = header.split()
            assert kind == "blob"
            records[name] = {"mode": git_mode, "oid": oid}
    return records


def index_files(repo):
    records = {}
    for row in raw_git(repo, "ls-files", "--stage", "-z").split(b"\x00"):
        if row:
            header, name = row.decode().split("\t", 1)
            git_mode, oid, stage = header.split()
            assert stage == "0"
            records[name] = {"mode": git_mode, "oid": oid}
    return records


def worktree_files(repo):
    records = {}
    for package in PACKAGES:
        for path in sorted((repo / package).rglob("*")):
            if path.is_dir():
                continue
            data = path.read_bytes()
            mode = kind_and_mode(path)
            oid = raw_git(repo, "hash-object", "--no-filters", "--stdin", stdin=data).decode().strip()
            records[path.relative_to(repo).as_posix()] = {
                "oid": oid, "mode": "100755" if int(mode, 8) & stat.S_IXUSR else "100644",
                "posix_mode": mode, "sha256": digest(data),
            }
    return records


def view(repo, commit, publication, name, phase):
    def read(table):
        relative = f"{name}/{table}.json"
        if phase == "head":
            data = raw_git(repo, "show", f"HEAD:{relative}")
        elif phase == "index":
            data = raw_git(repo, "show", f":{relative}")
        else:
            data = (repo / relative).read_bytes()
            assert data == raw_git(repo, "show", f"{commit}:{relative}")
        return json.loads(data)

    functions = {row["implHash"]: row["canonicalBody"] for row in read("functions")}
    result = {
        "snapshot": read("package")["snapshot_id"],
        "dependencies": read("manifest")["dependencies"],
        "helper": functions[publication["ids"]["add"]],
        "main": functions[publication["ids"]["main"]],
    }
    assert result["snapshot"] == publication["snapshot"]
    return result


def git_projection(repo):
    return refs(repo) | {
        "head_files": tree_files(repo, "HEAD"),
        "index_files": index_files(repo),
        "worktree_files": worktree_files(repo),
        "status": raw_git(repo, "status", "--porcelain=v1", "--untracked-files=all").decode().splitlines(),
    }


async def read_workspaces(tracked, client, edited, sibling, new_ids, imported, bodies):
    return {
        "edited": await tracked.workspace(client, edited, new_ids, bodies["local_edit"]["canonicalBody"],
                                          1, "3.0.0"),
        "sibling": await tracked.workspace(client, sibling, imported["consumer"]["spg"]["ids"],
                                           bodies["consumer_old"]["canonicalBody"], 0, "1.0.0"),
    }


def projection(state, identities):
    return {
        "snapshot_ids": sorted(state["snapshots"]),
        "workspaces": {role: object_digest(state["workspaces"][identity])
                       for role, identity in identities.items()},
    }


async def observe_import(tracked, client, repo, publications, expected, bodies):
    received = {}
    for name in PACKAGES:
        publication = publications[name]
        reply = await client.call("import_package", {"path": str(repo / name)})
        assert reply["snapshot_id"] == publication["snapshot"] and reply["version"] == "3.1.0"
        source = await tracked.observe(client, "snapshot", reply["snapshot_id"], publication["ids"],
                                       bodies[f"{name}_dirty"]["canonicalBody"], expected[name]["dependencies"])
        reconstructed = {"snapshot": reply["snapshot_id"], "dependencies": source["manifest"]["dependencies"],
                         "helper": source["helper"], "main": source["main"]}
        assert reconstructed == expected[name]
        received[name] = {"receipt": reply, "spg": source}
    return received


async def run_cell(tracked, server, directory, prepared, commits, releases, bodies, backend, route):
    repo = directory / "tracked"
    shutil.copytree(prepared, repo)
    state = directory / "state"
    prior = tracked.prior
    token = secrets.token_urlsafe(32)
    resumed_token = secrets.token_urlsafe(32)
    clean = tracked.git_files(repo)

    def catalog():
        return prior.read_catalog(state, backend, "state")

    def pending():
        return prior.read_catalog(state, backend, "pending")

    with prior.daemon(server, state, backend, token) as (process, address):
        initial_mode = kind_and_mode(state / "endpoint")
        async with tracked.endpoint(route, address, token) as client:
            imported, edited, sibling, new_ids, request = await tracked.phase_before(
                client, repo, releases, bodies)
            initial = await read_workspaces(tracked, client, edited, sibling, new_ids, imported, bodies)
        stored = catalog()
        identities = {"edited": edited["workspace_id"], "sibling": sibling["workspace_id"]}
        stored_before = projection(stored, identities)
        old_receipt = stored["workspaces"][edited["workspace_id"]]["requests"][request["idempotency_key"]]
        assert old_receipt["result"]["revision"] == 1
        assert pending() is None and tracked.git_files(repo) == clean
        process.kill()
        exit_status = process.wait(timeout=10)
        assert exit_status == -signal.SIGKILL

    tracked.GIT(repo, "read-tree", commits["fresh"])
    tracked.GIT(repo, "restore", f"--source={commits['dirty']}", "--worktree", "--", *PACKAGES)
    dirty = git_projection(repo)
    assert dirty["head"] == commits["old"]
    assert dirty["head_files"] == tree_files(repo, commits["old"])
    assert dirty["index_files"] == tree_files(repo, commits["fresh"])
    assert {name: {"mode": row["mode"], "oid": row["oid"]}
            for name, row in dirty["worktree_files"].items()} == tree_files(repo, commits["dirty"])
    assert len({dirty["head_tree"], dirty["index_tree"],
                tracked.GIT(repo, "rev-parse", f"{commits['dirty']}^{{tree}}")}) == 3
    views = {
        key: {name: view(repo, commits[phase], releases[phase][name], name, key) for name in PACKAGES}
        for key, phase in PHASES.items()
    }
    for name in PACKAGES:
        assert len({values[name]["snapshot"] for values in views.values()}) == 3
        assert len({values[name]["helper"] for values in views.values()}) == 3

    with prior.daemon(server, state, backend, resumed_token) as (_, address):
        final_mode = kind_and_mode(state / "endpoint")
        assert final_mode == initial_mode == "0600"
        assert catalog() == stored and pending() is None
        async with tracked.endpoint(route, address, resumed_token) as client:
            assert await read_workspaces(tracked, client, edited, sibling, new_ids, imported, bodies) == initial
            retry = await client.call("apply_change_set", request)
            assert retry == old_receipt["result"]
            stale = await client.call("apply_change_set", {**request, "idempotency_key": "distinct-stale"},
                                      succeeds=False)
            assert stale["code"] == "StaleRevision"
            assert catalog() == stored and git_projection(repo) == dirty

            hidden = directory / "temporarily-absent-consumer"
            (repo / "consumer").rename(hidden)
            try:
                missing_before = git_projection(repo)
                refused = await client.call("import_package", {"path": str(repo / "consumer")}, succeeds=False)
                missing_after = git_projection(repo)
                assert missing_before == missing_after and catalog() == stored and pending() is None
                removed = sorted(set(dirty["worktree_files"]) - set(missing_after["worktree_files"]))
                assert removed and all(path.startswith("consumer/") for path in removed)
                assert not (repo / "consumer").exists()
            finally:
                hidden.rename(repo / "consumer")

            assert git_projection(repo) == dirty
            new = await observe_import(tracked, client, repo, releases["dirty"], views["worktree"], bodies)
            retained = await read_workspaces(tracked, client, edited, sibling, new_ids, imported, bodies)
            assert retained == initial

        stored_after = projection(catalog(), identities)
        final = git_projection(repo)
        assert final == dirty and pending() is None

    assert stored_before["workspaces"] == stored_after["workspaces"]
    assert set(stored_before["snapshot_ids"]) == {row["snapshot"] for row in views["head"].values()}
    assert set(stored_after["snapshot_ids"]) == {
        row["snapshot"] for phase in ("head", "worktree") for row in views[phase].values()
    }
    return {
        "views": views, "git": dirty,
        "explicit": new, "initial_workspaces": initial, "retained_workspaces": retained,
        "unchanged_git_projection_after_requests": final == dirty,
        "exit_status": exit_status, "endpoint_modes": [initial_mode, final_mode],
        "before_snapshot_ids": stored_before["snapshot_ids"], "after_snapshot_ids": stored_after["snapshot_ids"],
        "catalog_workspace_sha256": [stored_before["workspaces"], stored_after["workspaces"]],
        "git_projection_sha256": [object_digest(dirty), object_digest(final)],
        "stale_code": stale["code"], "retry_revision": retry["revision"],
        "missing": {"code": refused["code"], "removed": removed, "no_new_catalog_state": True,
                    "head": missing_after["head"], "index_tree": missing_after["index_tree"]},
    }


async def experiment(tracked, server, root, fixture):
    bodies = tracked.BODIES[str(fixture)] | BODIES[str(fixture)]
    tracked.VERSIONS["dirty"] = "3.1.0"
    token = secrets.token_urlsafe(32)
    releases = {}
    with tracked.prior.daemon(server, root / "publisher", "sqlite", token) as (_, address):
        async with tracked.endpoint("http", address, token) as client:
            for phase, version in tracked.VERSIONS.items():
                releases[phase] = {
                    "dependency": await tracked.publish(client, "dependency", phase, bodies[f"dependency_{phase}"]),
                    "consumer": await tracked.publish(client, "consumer", phase, bodies[f"consumer_{phase}"], version),
                }
    prepared = root / "tracked-seed"
    commits = tracked.create_git(prepared, releases)
    cells = {}
    shared = None
    for backend in STORES:
        for route in FRONTENDS:
            label = f"{backend}/{route}"
            directory = root / label.replace("/", "-")
            directory.mkdir()
            row = await run_cell(tracked, server, directory, prepared, commits, releases, bodies, backend, route)
            git = row.pop("git")
            views = row.pop("views")
            common = {"git": git, "views": views}
            if shared is None:
                shared = common
            assert shared == common
            cells[label] = row
    assert len(cells) == 4
    return {"fixture": fixture, "shared": shared, "cells": cells}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--fixture", required=True, type=int, choices=(37, 91))
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    server = args.server.resolve()
    compare_pins(server)
    tracked = SimpleNamespace(**runpy.run_path(str(HERE.parent / "TRACKED-IMPORT-RESTART-01" / "run.py")))
    with TemporaryDirectory(prefix="llmlang-rt19-dirty-views-") as directory:
        result = asyncio.run(experiment(tracked, server, Path(directory), args.fixture))
    version = raw_git(ROOT, "--version").decode().strip()
    result["versions"] = {"python": platform.python_version(), "git": version, "mcp": PROTOCOL["mcp_version"]}
    result["pins"] = {"server": PROTOCOL["server_sha256"], "baseline": PROTOCOL["baseline"]}
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
