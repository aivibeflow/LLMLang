"""Compare remembered and explicitly refreshed snapshots under external Git checkout."""

import argparse
import asyncio
from contextlib import asynccontextmanager
from hashlib import sha256
import importlib.metadata
import importlib.util
import json
import os
from pathlib import Path
import platform
import secrets
import shutil
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
SOURCE = HERE.parent / "PERSISTENT-MCP-WORKSPACE-RECOVERY-01" / "run.py"
SPEC = importlib.util.spec_from_file_location("prior_rt19", SOURCE)
prior = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(prior)
from mcp_e2e import apply_request, first_operations, scope, second_operations


VERSIONS = {"old": "1.0.0", "fresh": "2.0.0"}
ENDPOINT_MODE = "0600"
GIT = prior.git
BRIDGE = ROOT / "draft/build/server/mcp_client.py"


class Endpoint:
    def __init__(self, session, sdk=False):
        self.session = session
        self.sdk = sdk

    async def call(self, name, params, *, succeeds=True):
        if not self.sdk:
            return self.session.call(name, params, succeeds=succeeds)
        reply = await self.session.call_tool(name, params)
        assert bool(reply.isError) == (not succeeds), reply
        text = json.loads(reply.content[0].text)
        assert reply.structuredContent in (None, text), reply
        return text

    async def object(self, uri):
        if self.sdk:
            reply = await self.session.read_resource(uri)
            assert str(reply.contents[0].uri) == uri, reply
            return json.loads(reply.contents[0].text)
        return prior.read_object(self.session, uri)


@asynccontextmanager
async def endpoint(route, address, token):
    if route == "http":
        with prior.client("bundled", address, token) as session:
            assert session.request("ping") == {}
            yield Endpoint(session)
        return
    transport = StdioServerParameters(
        command=sys.executable,
        args=["-B", str(BRIDGE), "--stdio", "--url", address],
        env={**os.environ, "LLMLANG_MCP_TOKEN": token},
    )
    async with stdio_client(transport) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            initialized = await session.initialize()
            assert initialized.protocolVersion == "2025-11-25", initialized
            tools = await session.list_tools()
            required = {"import_package", "open_workspace", "inspect_spg", "apply_change_set"}
            assert required <= {tool.name for tool in tools.tools}
            yield Endpoint(session, sdk=True)


def uri(kind, identity, table, key):
    return f"llmlang://{kind}/{identity}/object/{table}/{key}"


async def publish(client, name, phase, body, dependency=None):
    workspace = await client.call("create_package", {
        "name": name, "language_version": "0.1.0.0.0",
    })
    operations = first_operations(result=body["value"], promised=body["value"])
    operations[0]["version"] = VERSIONS[phase]
    if dependency is not None:
        operations.append({
            "op": "pin_dependency", "name": "dependency", "version": dependency,
            "expected_version": None,
        })
    edit = await client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], f"author-{phase}", operations))
    checked = await client.call("verify_workspace", scope(edit))
    assert checked["report"]["ok"], checked
    publication = await client.call("commit_workspace", scope(edit))
    return {
        "path": Path(publication["package_path"]),
        "snapshot": publication["snapshot_id"],
        "ids": {role: edit["identities"][role] for role in ("main", "add", "contract")},
    }


def git_files(repo):
    files = {}
    for row in GIT(repo, "ls-tree", "-r", "HEAD").splitlines():
        descriptor, path = row.split("\t", 1)
        mode, kind, oid = descriptor.split()
        assert kind == "blob" and mode in ("100644", "100755"), row
        file = repo / path
        file_bytes = file.read_bytes()
        verify_bytes = subprocess.check_output(["git", "-C", str(repo), "show", f"HEAD:{path}"])
        expected_oid = subprocess.check_output(
            ["git", "-C", str(repo), "hash-object", "--no-filters", "--stdin"], input=file_bytes,
        ).decode().strip()
        permissions = f"{stat.S_IMODE(file.stat().st_mode):04o}"
        assert file_bytes == verify_bytes and expected_oid == oid
        assert bool(int(permissions, 8) & stat.S_IXUSR) == (mode == "100755"), (path, permissions, mode)
        files[path] = {"mode": permissions, "git_mode": mode, "oid": oid, "sha256": sha256(file_bytes).hexdigest()}
    return {
        "head": GIT(repo, "rev-parse", "HEAD"),
        "tree": GIT(repo, "write-tree"),
        "status": GIT(repo, "status", "--porcelain", "--untracked-files=all"),
        "files": files,
    }


def git_semantics(repo, name, publication):
    """Read independently from the exact Git blobs that the CLI tracked."""
    def read(table):
        return json.loads(subprocess.check_output(
            ["git", "-C", str(repo), "show", f"HEAD:{name}/{table}.json"]))
    functions = read("functions")
    rows = {row["implHash"]: row for row in functions}
    return {
        "snapshot": read("package")["snapshot_id"],
        "dependencies": read("manifest")["dependencies"],
        "helper": rows[publication["ids"]["add"]]["canonicalBody"],
        "main": rows[publication["ids"]["main"]]["canonicalBody"],
    }


def create_git(repo, releases):
    repo.mkdir()
    GIT(repo, "init", "-q", "-b", "fixture")
    GIT(repo, "config", "core.autocrlf", "false")
    GIT(repo, "config", "core.filemode", "true")
    commits = {}
    for phase, packages in releases.items():
        for name, publication in packages.items():
            shutil.copytree(publication["path"], repo / name, dirs_exist_ok=True)
        GIT(repo, "add", "--", "consumer", "dependency")
        GIT(repo, "commit", "-qm", f"Published {phase} packages")
        commits[phase] = GIT(repo, "rev-parse", "HEAD")
    GIT(repo, "checkout", "--detach", "-q", commits["old"])
    return commits


async def observe(client, kind, identity, ids, expected_body, dependency):
    scope_arg = {"snapshot_id" if kind == "snapshot" else "workspace_id": identity}
    spg = await client.call("inspect_spg", scope_arg)
    helper = await client.object(uri(kind, identity, "functions", ids["add"]))
    main = await client.object(uri(kind, identity, "functions", ids["main"]))
    assert helper["row"]["canonical_body"] == expected_body
    assert spg["manifest"]["dependencies"] == dependency
    assert set(ids.values()) <= set().union(*spg["tables"].values())
    return {
        "version": spg["version"], "manifest": spg["manifest"], "ids": ids,
        "helper": helper["row"]["canonical_body"], "main": main["row"]["canonical_body"],
        "helper_content_hash": helper["content_hash"], "main_content_hash": main["content_hash"],
        "graph_sha256": sha256(json.dumps(spg["call_graph"], sort_keys=True).encode()).hexdigest(),
    }


async def snapshots(client, repo, packages, phase, bodies):
    observations = {}
    for name, publication in packages.items():
        result = await client.call("import_package", {"path": str(repo / name)})
        snapshot = publication["snapshot"]
        assert result["snapshot_id"] == snapshot and result["version"] == VERSIONS[phase]
        dependencies = {"dependency": VERSIONS[phase]} if name == "consumer" else {}
        observation = await observe(client, "snapshot", snapshot, publication["ids"],
                                    bodies[f"{name}_{phase}"]["canonicalBody"], dependencies)
        git_source = git_semantics(repo, name, publication)
        assert git_source == {
            "snapshot": snapshot, "dependencies": dependencies,
            "helper": observation["helper"], "main": observation["main"],
        }
        observations[name] = {"git_source": git_source, "spg": observation}
    return observations


async def workspace(client, state, ids, body, revision, version):
    identity = state["workspace_id"]
    view = await client.call("inspect_workspace", {"workspace_id": identity})
    assert view["base_snapshot"] == state["base_snapshot"] and view["revision"] == revision
    assert view["entry_point"] == ids["main"] and view["version"] == version
    return {
        "base": view["base_snapshot"], "revision": view["revision"],
        "spg": await observe(client, "workspace", identity, ids, body, {"dependency": "1.0.0"}),
    }


async def phase_before(client, repo, releases, bodies):
    imported = await snapshots(client, repo, releases["old"], "old", bodies)
    consumer = releases["old"]["consumer"]
    base = consumer["snapshot"]
    edited = await client.call("open_workspace", {"snapshot_id": base})
    sibling = await client.call("open_workspace", {"snapshot_id": base})
    assert edited["workspace_id"] != sibling["workspace_id"]
    old = imported["consumer"]["spg"]
    operations = second_operations(old["ids"], {
        "add": old["helper_content_hash"], "main": old["main_content_hash"],
    })
    operations[0]["version"] = "3.0.0"
    operations[1]["rules"][0]["predicate"] = f'result == {bodies["local_edit"]["value"]}'
    operations[2]["canonical_body"] = [["return", ["i64", bodies["local_edit"]["value"]]]]
    request = apply_request(edited["workspace_id"], 0, "authorized-local-edit", operations)
    result = await client.call("apply_change_set", request)
    new_ids = {key: result["identities"][f"{key}_v2"] for key in old["ids"]}
    return imported, edited, sibling, new_ids, request


async def phase_after(client, repo, releases, bodies, imported, edited, sibling, new_ids, request):
    old_checks = {}
    for name, publication in releases["old"].items():
        before = imported[name]["spg"]
        old_checks[name] = await observe(
            client, "snapshot", publication["snapshot"], before["ids"], before["helper"],
            before["manifest"]["dependencies"])
        assert old_checks[name] == before
    refusal = await client.call("apply_change_set",
                                {**request, "idempotency_key": "new-stale-request"}, succeeds=False)
    assert refusal["code"] == "StaleRevision", refusal
    refreshed = await snapshots(client, repo, releases["fresh"], "fresh", bodies)
    inventory = (await client.call("inspect_spg", {}))["packages"]
    expected = {(name, VERSIONS[phase], publication["snapshot"])
                for phase, packages in releases.items() for name, publication in packages.items()}
    assert {(row["name"], row["version"], row["snapshot_id"]) for row in inventory} == expected
    retained = {
        "edited": await workspace(client, edited, new_ids, bodies["local_edit"]["canonicalBody"], 1, "3.0.0"),
        "sibling": await workspace(client, sibling, imported["consumer"]["spg"]["ids"],
                                   bodies["consumer_old"]["canonicalBody"], 0, "1.0.0"),
    }
    return old_checks, refreshed, retained, refusal, inventory


async def run(server, number, root):
    bodies = BODIES[str(number)]
    token = secrets.token_urlsafe(32)
    releases = {}
    with prior.daemon(server, root / "publisher", "sqlite", token) as (_, address):
        async with endpoint("http", address, token) as client:
            for phase, version in VERSIONS.items():
                releases[phase] = {
                    "dependency": await publish(client, "dependency", phase, bodies[f"dependency_{phase}"]),
                    "consumer": await publish(client, "consumer", phase, bodies[f"consumer_{phase}"], version),
                }
    results = {}
    for route in ("http", "mcp-stdio"):
        directory = root / route
        directory.mkdir()
        repo = directory / "tracked"
        commits = create_git(repo, releases)
        before = git_files(repo)
        assert before["head"] == commits["old"] and before["status"] == ""
        state = directory / "state"
        with prior.daemon(server, state, "sqlite", token) as (_, address):
            before_mode = f'{stat.S_IMODE((state / "endpoint").stat().st_mode):04o}'
            async with endpoint(route, address, token) as client:
                imported, edited, sibling, new_ids, request = await phase_before(client, repo, releases, bodies)
                initial = {
                    "edited": await workspace(client, edited, new_ids, bodies["local_edit"]["canonicalBody"], 1, "3.0.0"),
                    "sibling": await workspace(client, sibling, imported["consumer"]["spg"]["ids"],
                                               bodies["consumer_old"]["canonicalBody"], 0, "1.0.0"),
                }
        assert git_files(repo) == before
        persisted_before = prior.read_catalog(state, "sqlite", "state")
        GIT(repo, "checkout", "--detach", "-q", commits["fresh"])
        external = git_files(repo)
        assert external["head"] == commits["fresh"] and external["status"] == ""
        assert external["tree"] != before["tree"]
        with prior.daemon(server, state, "sqlite", token) as (_, address):
            after_mode = f'{stat.S_IMODE((state / "endpoint").stat().st_mode):04o}'
            assert before_mode == after_mode == ENDPOINT_MODE
            assert prior.read_catalog(state, "sqlite", "state") == persisted_before
            async with endpoint(route, address, token) as client:
                old, new, retained, refusal, inventory = await phase_after(
                    client, repo, releases, bodies, imported, edited, sibling, new_ids, request)
            assert retained == initial
        assert git_files(repo) == external
        persisted_after = prior.read_catalog(state, "sqlite", "state")
        assert persisted_before["workspaces"] == persisted_after["workspaces"]
        assert len(persisted_before["snapshots"]) == 2 and len(persisted_after["snapshots"]) == 4
        results[route] = {
            "checkout_old": before, "checkout_fresh": external,
            "imported": imported, "old_after_restart": old, "refreshed": new,
            "workspaces_before": initial, "workspaces_after": retained,
            "stale": refusal, "catalog_entries": inventory,
            "old_endpoint_mode": before_mode, "new_endpoint_mode": after_mode,
        }
    assert results["http"] == results["mcp-stdio"]
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--fixture", required=True, type=int, choices=(37, 91))
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    server = args.server.resolve()
    assert prior.digest(server) == PROTOCOL["server_sha256"]
    assert importlib.metadata.version("mcp") == PROTOCOL["mcp_sdk"]
    with TemporaryDirectory(prefix="rt19-tracked-import-") as temp:
        result = asyncio.run(run(server, args.fixture, Path(temp)))
    args.output.write_text(json.dumps({
        "fixture": args.fixture, "baseline": PROTOCOL["baseline"],
        "binary": prior.digest(server), "python": platform.python_version(),
        "mcp_sdk": PROTOCOL["mcp_sdk"], "git": GIT(ROOT, "--version"), "routes": result,
    }, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
