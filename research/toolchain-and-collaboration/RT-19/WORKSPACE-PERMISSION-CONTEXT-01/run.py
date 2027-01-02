"""Test actual workspace permission contexts without inventing remote principals."""

import argparse
import asyncio
from hashlib import sha256
from http.cookies import SimpleCookie
import importlib.metadata
import importlib.util
import json
import os
from pathlib import Path
import secrets
from shutil import copytree
import stat
import subprocess
from tempfile import TemporaryDirectory

BASE = "ee8451e2919dfa917ed6f3fb5e605456544cc9e3"
ROOT = Path("research/toolchain-and-collaboration/RT-19")
TRACKED = ROOT / "TRACKED-IMPORT-RESTART-01"
ROUTES = ("http", "mcp-stdio")
STORES = ("json", "sqlite")
KEY = "authorized-local-edit"


def module(checkout):
    """Bind maintained authority source and fixtures to the exact current baseline."""
    paths = [TRACKED / name for name in ("run.py", "protocol.json", "bodies.json", "audit.json")]
    paths.extend(ROOT / name for name in (
        "PERSISTENT-MCP-WORKSPACE-RECOVERY-01/run.py", "PERSISTENT-MCP-WORKSPACE-RECOVERY-01/evidence.json",
        "APPLY-RECEIPT-RECOVERY-01/evidence.json",
    ))
    paths.extend(Path(name) for name in (
        "draft/src/server/http.rs", "draft/src/server/main.rs", "draft/src/server/lib.rs",
        "draft/src/server/state_storage.rs", "draft/build/server/mcp_client.py",
        "draft/build/server/tests/mcp_e2e.py", "draft/adr/015-toolchain-server-semantic-api.md",
    ))
    pins = {}
    for path in paths:
        data = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{path}"])
        assert data == (checkout / path).read_bytes(), path
        pins[str(path)] = sha256(data).hexdigest()
    spec = importlib.util.spec_from_file_location("tracked_workspace_authority", checkout / TRACKED / "run.py")
    prior = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(prior)
    server_source = prior.PROTOCOL["server_build_revision"]
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", server_source, BASE, "--",
                                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    assert importlib.metadata.version("mcp") == prior.PROTOCOL["mcp_sdk"]
    return prior, pins


def status(prior, address, body, *, bearer=None, cookie=None, observer=False):
    """Use the actual native loopback endpoints and redact credentials from evidence."""
    headers = {"Content-Type": "application/json", "Accept": "application/json"}
    if bearer:
        headers["Authorization"] = f"Bearer {bearer}"
    if cookie:
        headers["Cookie"] = cookie
    if observer:
        address = address.removesuffix("/mcp") + "/spg/api"
        headers["Sec-Fetch-Site"] = "same-origin"
    return prior.http_post(address, headers, body)


def observer(prior, address, query, own_view, bearer, exact_request):
    """Check the maintained SPG observation credential against an exact owner mutation."""
    auth_status, response_headers, data = status(prior, address, query, bearer=bearer, observer=True)
    assert auth_status == 200 and json.loads(data) == own_view
    jar = SimpleCookie()
    jar.load(response_headers["Set-Cookie"])
    item, = jar.values()
    assert item["path"] == "/spg/api" and item["samesite"] == "Strict"
    assert item["secure"] and item["httponly"]
    credential = f"{item.key}={item.value}"
    observed, _, read_data = status(prior, address, query, cookie=credential, observer=True)
    assert observed == 200 and json.loads(read_data) == own_view
    call = {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "apply_change_set", "arguments": exact_request}}
    write_attempt, _, _ = status(prior, address, call, cookie=credential)
    assert write_attempt == 401
    return credential, {"owner_observer_status": auth_status, "cookie_read_status": observed,
                        "cookie_mutation_status": write_attempt, "cookie_path": item["path"],
                        "cookie_secure": bool(item["secure"]), "cookie_http_only": bool(item["httponly"]),
                        "cookie_same_site": item["samesite"], "same_spg_view": True}, call


def store_digest(directory, backend):
    """Read the exact persistent store file without involving daemon credentials."""
    name = "state.json" if backend == "json" else "state.sqlite3"
    return sha256((directory / name).read_bytes()).hexdigest()


def mode(path):
    """Report filesystem metadata for a workbench path without reading endpoint secrets."""
    return f"{stat.S_IMODE(path.stat().st_mode):04o}"


def denied_start(server, directory, backend, token):
    """Exercise the ordinary owner-directory permission check of the native launcher."""
    assert mode(directory) == "0700" and not (directory / "endpoint").exists()
    before = store_digest(directory, backend)
    directory.chmod(0o750)
    try:
        assert mode(directory) == "0750"
        result = subprocess.run([server, "--daemon", "--listen", "127.0.0.1:0",
                                 "--state-store", backend, "--state-dir", directory],
                                env=os.environ | {"LLMLANG_MCP_TOKEN": token},
                                stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True, timeout=12)
        assert result.returncode == 1
        assert result.stderr.strip() == "llmlang-server: AccessDenied: state directory must be private to its owner"
        assert not (directory / "endpoint").exists()
        assert store_digest(directory, backend) == before
        return {"original_mode": "0700", "refused_mode": "0750", "exit": result.returncode, "endpoint": False,
                "expected_diagnostic": result.stderr.strip(), "store_file_digest_identical": True}
    finally:
        directory.chmod(0o700)


async def both(tracked, client, edited, sibling, new_ids, imported, bodies):
    """Read both independent old-base workspaces through the pinned maintained helper."""
    return {
        "edited": await tracked.workspace(client, edited, new_ids, bodies["local_edit"]["canonicalBody"], 1, "3.0.0"),
        "sibling": await tracked.workspace(client, sibling, imported["consumer"]["spg"]["ids"],
                                            bodies["consumer_old"]["canonicalBody"], 0, "1.0.0"),
    }


async def advertised_tools(client):
    """Read the normal authorized tool inventory through its selected frontend."""
    if client.sdk:
        listing = [tool.name for tool in (await client.session.list_tools()).tools]
    else:
        listing = [item["name"] for item in client.session.request("tools/list")["tools"]]
    assert {"inspect_spg", "apply_change_set", "commit_workspace", "import_package"} <= set(listing)
    return sorted(listing)


async def case(tracked, server, directory, shared, bodies, releases, commits, old_git, new_git, store, route):
    """Compare a private-state restart with an authorized old draft and an external Git move."""
    repo = directory / "tracked"
    copytree(shared, repo)
    state = directory / "state"
    first_token, second_token = secrets.token_urlsafe(32), secrets.token_urlsafe(32)
    assert tracked.git_files(repo) == old_git
    prior = tracked.prior
    with prior.daemon(server, state, store, first_token) as (_, address):
        first_endpoint_mode = mode(state / "endpoint")
        async with tracked.endpoint(route, address, first_token) as client:
            initial_tools = await advertised_tools(client)
            imported, edited, sibling, new_ids, request = await tracked.phase_before(client, repo, releases, bodies)
            initial = await both(tracked, client, edited, sibling, new_ids, imported, bodies)
            query = {"workspace_id": edited["workspace_id"]}
            first_cookie, before_observer, call = observer(
                prior, address, query, await client.call("inspect_spg", query), first_token, request)
    assert tracked.git_files(repo) == old_git
    saved = prior.read_catalog(state, store, "state")
    receipt = saved["workspaces"][edited["workspace_id"]]["requests"][KEY]
    assert receipt["principal_uid"] == state.stat().st_uid and receipt["result"]["revision"] == 1
    denied = denied_start(server, state, store, second_token)
    assert tracked.git_files(repo) == old_git and mode(state) == "0700"
    assert prior.read_catalog(state, store, "state") == saved

    tracked.GIT(repo, "checkout", "--detach", "-q", commits["fresh"])
    assert tracked.git_files(repo) == new_git
    with prior.daemon(server, state, store, second_token) as (_, address):
        assert first_endpoint_mode == mode(state / "endpoint") == "0600"
        assert status(prior, address, call, bearer=first_token)[0] == 401
        assert status(prior, address, query, cookie=first_cookie, observer=True)[0] == 401
        assert prior.read_catalog(state, store, "state") == saved
        async with tracked.endpoint(route, address, second_token) as client:
            assert await advertised_tools(client) == initial_tools
            assert await both(tracked, client, edited, sibling, new_ids, imported, bodies) == initial
            _, after_observer, _ = observer(
                prior, address, query, await client.call("inspect_spg", query), second_token, request)
            assert prior.read_catalog(state, store, "state") == saved
            replayed = await client.call("apply_change_set", request)
            assert replayed == receipt["result"]
            assert prior.read_catalog(state, store, "state") == saved
            old, refreshed, retained, refusal, inventory = await tracked.phase_after(
                client, repo, releases, bodies, imported, edited, sibling, new_ids, request)
            assert retained == initial
    assert tracked.git_files(repo) == new_git
    stored = prior.read_catalog(state, store, "state")
    assert stored["workspaces"] == saved["workspaces"]
    assert stored["workspaces"][edited["workspace_id"]]["requests"][KEY] == receipt
    assert len(stored["snapshots"]) == 4
    return {
        "advertised_tools": initial_tools,
        "initial_observer": before_observer, "reopened_observer": after_observer,
        "new_owner_replayed_same_receipt": replayed == receipt["result"], "receipt_matches_directory_owner": True,
        "no_catalog_change_under_denial_or_exact_retry": True,
        "revoked_bearer_status": 401, "retired_observer_status": 401,
        "state_directory_refusal": denied, "state_directory_restored": mode(state),
        "endpoint_modes": [first_endpoint_mode, "0600"],
        "old_spg_after_restart": old, "initial_workspaces": initial, "retained_workspaces": retained,
        "fresh": refreshed, "stale": refusal, "inventory": inventory,
        "git_old": old_git["head"], "git_fresh": new_git["head"],
    }


async def run(tracked, server, root):
    """Check both persistent engines through both supported frontends on one tracked fixture."""
    bodies = tracked.BODIES["37"]
    token = secrets.token_urlsafe(32)
    releases = {}
    with tracked.prior.daemon(server, root / "publisher", "sqlite", token) as (_, address):
        async with tracked.endpoint("http", address, token) as owner:
            for phase, version in tracked.VERSIONS.items():
                releases[phase] = {
                    "dependency": await tracked.publish(owner, "dependency", phase, bodies[f"dependency_{phase}"]),
                    "consumer": await tracked.publish(owner, "consumer", phase, bodies[f"consumer_{phase}"], version),
                }
    shared = root / "shared-git"
    commits = tracked.create_git(shared, releases)
    old = tracked.git_files(shared)
    tracked.GIT(shared, "checkout", "--detach", "-q", commits["fresh"])
    new = tracked.git_files(shared)
    tracked.GIT(shared, "checkout", "--detach", "-q", commits["old"])
    assert mode(root) == "0700"
    observed = {}
    for store in STORES:
        for route in ROUTES:
            with TemporaryDirectory(prefix=f"{store}-{route}-", dir=root) as path:
                observed[f"{store}/{route}"] = await case(tracked, server, Path(path), shared, bodies, releases,
                                                          commits, old, new, store, route)
    assert all(cell == observed["json/http"] for cell in observed.values())
    return observed, {"old": old, "fresh": new}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    tracked, pins = module(args.checkout.resolve())
    server = args.server.resolve()
    server_id = tracked.prior.digest(server)
    assert server_id == tracked.PROTOCOL["server_sha256"]
    with TemporaryDirectory(prefix="rt19-permission-review-") as temporary:
        rows, git = asyncio.run(run(tracked, server, Path(temporary)))
    print(json.dumps({"baseline": BASE, "exact_inputs": pins, "server_sha256": server_id,
                      "mcp_sdk": importlib.metadata.version("mcp"), "git": git, "routes": rows},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
