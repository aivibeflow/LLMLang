"""Replay recovery through the ordinary loopback Toolchain daemon."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing, contextmanager
from hashlib import sha256
import http.client
import json
import os
from pathlib import Path
import platform
import secrets
import signal
import sqlite3
import stat
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from urllib.parse import urlsplit


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import (
    TestSession,
    apply_request,
    connect_http,
    first_operations,
    read_object,
    scope,
    second_operations,
)

BASELINE = "ab2087a6f6c99d8c67ec77f472aad56d7433a023"
BUILD = "fdf47ad8a698af20c11f6d75985d2b29e3d74c6a"
BINARY = "b2a8f359f7068d6e40f9dfc88b22ef29172a359f77ef2d81d8a2bcb435c32fb4"
AFTER_PENDING = "commit_workspace/write pending journal"
AFTER_EXPORT = "commit_workspace/publish package"
NEW_VERSION = "2.0.0"


def digest(path):
    with path.open("rb") as handle:
        result = sha256()
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            result.update(chunk)
    return result.hexdigest()


def http_post(url, headers, message):
    endpoint = urlsplit(url)
    with closing(http.client.HTTPConnection(endpoint.hostname, endpoint.port, timeout=90)) as conn:
        conn.request("POST", endpoint.path, json.dumps(message).encode(), headers=headers)
        reply = conn.getresponse()
        return reply.status, reply.headers, reply.read()


class IndependentMCP:
    """Independently encode MCP over HTTP without the bundled transport."""

    def __init__(self, url, token):
        self.url = url
        self.headers = {
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json",
            "Accept": "application/json, text/event-stream",
        }
        self.sequence = 0
        result = self.request("initialize", protocolVersion="2025-11-25", capabilities={},
                              clientInfo={"name": "independent-recovery", "version": "1"})
        self.headers["MCP-Protocol-Version"] = result["protocolVersion"]
        status, _, _ = self.post("notifications/initialized", {}, None)
        assert status == 202

    def post(self, method, params, request_id):
        message = {"jsonrpc": "2.0", "method": method, "params": params}
        if request_id is not None:
            message["id"] = request_id
        return http_post(self.url, self.headers, message)

    def request(self, method, **params):
        self.sequence += 1
        status, headers, raw = self.post(method, params, self.sequence)
        assert status == 200, (method, status, raw)
        if method == "initialize":
            session = headers.get("Mcp-Session-Id")
            assert session
            self.headers["Mcp-Session-Id"] = session
        response = json.loads(raw)
        assert response["jsonrpc"] == "2.0" and response["id"] == self.sequence
        assert "error" not in response, response
        return response["result"]

    def call(self, name, arguments, *, succeeds=True):
        result = self.request("tools/call", name=name, arguments=arguments)
        assert result.get("isError", False) == (not succeeds), (name, result)
        parsed = json.loads(result["content"][0]["text"])
        if "structuredContent" in result:
            assert parsed == result["structuredContent"]
        return parsed


@contextmanager
def client(api, endpoint, token):
    if api == "independent":
        yield IndependentMCP(endpoint, token)
    else:
        with connect_http(endpoint, token=token, timeout=90) as provided:
            yield TestSession(provided)


def await_endpoint(proc, directory):
    path = directory / "endpoint"
    for _ in range(300):
        if proc.poll() is not None:
            raise RuntimeError(proc.stderr.read())
        try:
            details = json.loads(path.read_bytes())
            if details["pid"] == proc.pid:
                assert urlsplit(details["url"]).hostname == "127.0.0.1"
                assert stat.S_IMODE(path.stat().st_mode) == 0o600
                return details["url"]
        except FileNotFoundError:
            pass
        time.sleep(0.02)
    raise RuntimeError("Daemon did not publish an endpoint")


@contextmanager
def daemon(server, directory, backend, token, *, library=None, trace=None, point=None):
    env = os.environ.copy()
    for key in ("LLMLANG_TIMING_JOURNAL", "LLMLANG_RECOVERY_CHECKPOINT", "LD_PRELOAD"):
        env.pop(key, None)
    env["LLMLANG_MCP_TOKEN"] = token
    if library is not None:
        trace.touch()
        env.update({
            "LLMLANG_TIMING_JOURNAL": str(trace),
            "LD_PRELOAD": str(library),
            "LLMLANG_RECOVERY_CHECKPOINT": f'"step":"{point}"',
        })
    proc = subprocess.Popen(
        [str(server), "--daemon", "--listen", "127.0.0.1:0",
         "--state-store", backend, "--state-dir", str(directory)],
        cwd=ROOT, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True,
    )
    try:
        yield proc, await_endpoint(proc, directory)
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=6)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=6)
        proc.stderr.close()


def git(repo, *args):
    env = os.environ | {
        "GIT_CONFIG_NOSYSTEM": "1",
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_AUTHOR_NAME": "Recovery Fixture",
        "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
        "GIT_COMMITTER_NAME": "Recovery Fixture",
        "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
        "GIT_AUTHOR_DATE": "1774000000 +0000",
        "GIT_COMMITTER_DATE": "1774000000 +0000",
    }
    return subprocess.check_output(["git", "-C", str(repo), *args], env=env).decode().strip()


def git_state(repo):
    return {
        "head": git(repo, "rev-parse", "HEAD"),
        "index_blob": git(repo, "rev-parse", ":notes.txt"),
        "external_bytes": (repo / "notes.txt").read_text(),
        "status": git(repo, "status", "--porcelain"),
    }


def package_inventory(path):
    return {
        str(file.relative_to(path)): digest(file)
        for file in sorted(path.rglob("*")) if file.is_file()
    }


def read_catalog(directory, backend, key):
    if backend == "json":
        path = directory / ("pending.json" if key == "pending" else "state.json")
        return json.loads(path.read_bytes()) if path.exists() else None
    path = (directory / "state.sqlite3").as_uri() + "?mode=ro"
    with closing(sqlite3.connect(path, uri=True)) as db:
        row = db.execute("SELECT payload FROM server_state WHERE key = ?", (key,)).fetchone()
        return json.loads(row[0]) if row else None


def observe_edits(session, edit, version, number):
    suffix = "" if version == "1.0.0" else "_v2"
    keys = edit["identities"]
    expected = {name: keys[name + suffix] for name in ("main", "add", "contract")}
    workspace_id = edit["workspace_id"]
    status = session.call("inspect_workspace", {"workspace_id": workspace_id})
    assert status["revision"] == edit["revision"] and status["version"] == version
    assert status["entry_point"] == expected["main"]
    uri = f"llmlang://workspace/{workspace_id}/object/functions/{expected['add']}"
    resource = read_object(session, uri)
    raw_body = resource["row"]["canonical_body"]
    assert raw_body == f"{{ return {number}; }}", raw_body
    return expected | {"author_body": raw_body, "revision": status["revision"]}


def checked_report(session, edit, pins):
    result = session.call("verify_workspace", scope(edit))["report"]
    assert result["ok"] and result["report"]["status"] == "VERIFIED", result
    calls = result["report"]["calls"]
    exact_edges = {(row["caller_impl_hash"], row["callee_impl_hash"], row["required_contract_hash"])
                   for row in calls}
    expected = (pins["main"], pins["add"], pins["contract"])
    assert expected in exact_edges
    return sorted(exact_edges)


def deny(session, operation, args, expected):
    refusal = session.call(operation, args, succeeds=False)
    assert refusal["code"] == expected, (operation, refusal)
    return refusal["code"]


def initialize(session, directory):
    dependency = session.call("create_package", {"name": "dependency", "language_version": "0.1.0.0.0"})
    edit = session.call("apply_change_set", apply_request(
        dependency["workspace_id"], dependency["revision"], "seed-dependency",
        first_operations(result=11, promised=11),
    ))
    published_dependency = session.call("commit_workspace", scope(edit))

    workspace = session.call("create_package", {"name": "fixture", "language_version": "0.1.0.0.0"})
    operations = first_operations()
    operations.append({
        "op": "pin_dependency", "name": "dependency", "version": "1.0.0", "expected_version": None,
    })
    request = apply_request(workspace["workspace_id"], workspace["revision"], "seed-initial", operations)
    initial = session.call("apply_change_set", request)
    stale = deny(session, "apply_change_set", request | {"idempotency_key": "distinct-stale"},
                 "StaleRevision")
    assert session.call("apply_change_set", request) == initial
    pins = observe_edits(session, initial, "1.0.0", 42)
    initial_edges = checked_report(session, initial, pins)
    published = session.call("commit_workspace", scope(initial))
    package = Path(published["package_path"])
    assert package == directory / "packages/fixture/1.0.0"
    assert json.loads((package / "manifest.json").read_bytes())["dependencies"] == {"dependency": "1.0.0"}
    hashes = {}
    for key in ("add", "main"):
        resource = read_object(session, f"llmlang://snapshot/{published['snapshot_id']}/object/functions/{pins[key]}")
        hashes[key] = resource["content_hash"]

    branches = []
    for number in (43, 44):
        branch = session.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
        operations = second_operations(initial["identities"], hashes)
        if number == 44:
            operations[1]["rules"][0]["predicate"] = "result == 44"
            operations[2]["canonical_body"] = [["return", ["i64", 44]]]
        candidate_request = apply_request(branch["workspace_id"], branch["revision"], f"edit-{number}",
                                          operations)
        candidate = session.call("apply_change_set", candidate_request)
        candidate_pins = observe_edits(session, candidate, NEW_VERSION, number)
        branches.append((candidate_request, candidate, candidate_pins))
    assert branches[0][2]["main"] != branches[1][2]["main"]
    return published, published_dependency["snapshot_id"], pins, initial_edges, stale, branches


def wait_for_checkpoint(proc, trace, point):
    for _ in range(1000):
        result = os.waitid(os.P_PID, proc.pid, os.WSTOPPED | os.WEXITED | os.WNOHANG | os.WNOWAIT)
        if result:
            assert result.si_code == os.CLD_STOPPED and result.si_status == signal.SIGSTOP, result
            records = [json.loads(line) for line in trace.read_text().splitlines()]
            assert (records[-1]["step"], records[-1]["status"]) == (point, "passed"), records[-1]
            return
        time.sleep(0.02)
    raise RuntimeError("Timed out waiting for configured checkpoint")


def interrupted(server, directory, backend, api, token, library, point, winner, final):
    trace = directory.parent / ("publish.jsonl" if point == AFTER_EXPORT else "pending.jsonl")
    with daemon(server, directory, backend, token, library=library, trace=trace, point=point) as (proc, url):
        with client(api, url, token) as session, ThreadPoolExecutor(max_workers=1) as executor:
            future = executor.submit(session.call, "commit_workspace", scope(winner))
            try:
                wait_for_checkpoint(proc, trace, point)
                staged = directory / "pending-package"
                pending = read_catalog(directory, backend, "pending")
                state_before = read_catalog(directory, backend, "state")
                assert pending is not None
                target = pending["snapshot_id"]
                assert target not in state_before["snapshots"]
                assert (staged.is_dir(), final.is_dir()) == (point == AFTER_PENDING, point == AFTER_EXPORT)
                if final.is_dir():
                    assert json.loads((final / "package.json").read_bytes())["snapshot_id"] == target
                inventory = package_inventory(final if point == AFTER_EXPORT else staged)
            finally:
                proc.kill()
                assert proc.wait(timeout=8) == -signal.SIGKILL
            try:
                future.result(timeout=10)
            except (http.client.RemoteDisconnected, OSError, ValueError):
                lost_response = True
            else:
                raise AssertionError("Toolchain replied across the injected process exit")
    return {
        "checkpoint": point,
        "process_exit": -signal.SIGKILL,
        "pending_snapshot": target,
        "catalog_did_not_select_target": True,
        "reply_lost": lost_response,
        "package_already_visible": point == AFTER_EXPORT,
        "complete_staged_or_published_inventory": inventory,
    }


def check_published(package, identity, pins):
    metadata = json.loads((package / "package.json").read_bytes())
    assert metadata["snapshot_id"] == identity
    assert json.loads((package / "manifest.json").read_bytes())["dependencies"] == {"dependency": "1.0.0"}
    obligations = json.loads((package / "verification_obligations.json").read_bytes())
    calls = {(row["callerImplHash"], row["calleeImplHash"], row["calleeRequiredContractHash"]
              if "calleeRequiredContractHash" in row else row["callerRequiredContractHash"])
             for row in obligations if row["kind"] == "call_compatibility"}
    assert (pins["main"], pins["add"], pins["contract"]) in calls
    return sorted(calls)


def unauthorized_status(url):
    status, _, _ = http_post(url, {"Content-Type": "application/json", "Accept": "application/json"}, {
        "jsonrpc": "2.0", "id": 1, "method": "tools/list",
    })
    assert status == 401
    return status


def run_case(server, library, root, backend, api):
    state = root / "state"
    repo = root / "git"
    repo.mkdir()
    git(repo, "init", "-qb", "main", "--object-format=sha1")
    (repo / "notes.txt").write_text("accepted Git fixture\n")
    git(repo, "add", "notes.txt")
    git(repo, "commit", "-qm", "baseline")
    clean_git = git_state(repo)
    (repo / "notes.txt").write_text("independent external edit\n")
    external_git = git_state(repo)
    assert external_git == clean_git | {"external_bytes": "independent external edit\n", "status": "M notes.txt"}
    token = secrets.token_hex(32)
    final = state / "packages/fixture/2.0.0"
    with daemon(server, state, backend, token) as (_, url), client(api, url, token) as session:
        auth_before = unauthorized_status(url)
        published, dependency, old, old_edges, stale, branches = initialize(session, state)
        winner_request, winner, winning_pins = branches[0]
        _, loser, losing_pins = branches[1]
        baseline_folder = Path(published["package_path"])
        first_inventory = package_inventory(baseline_folder)
        first_edges = check_published(baseline_folder, published["snapshot_id"], old)
        final.mkdir()
        marker = final / "external.txt"
        marker.write_text("outside Toolchain\n")
        external_failure = deny(session, "commit_workspace", scope(winner), "Conflict")
        assert marker.read_text() == "outside Toolchain\n" and not (final / "package.json").exists()
        final.rename(root / "retained-external-package-directory")
        assert package_inventory(baseline_folder) == first_inventory
        before_winner = checked_report(session, winner, winning_pins)
        before_loser = checked_report(session, loser, losing_pins)
    assert git_state(repo) == external_git

    early = interrupted(server, state, backend, api, token, library, AFTER_PENDING, winner, final)
    with daemon(server, state, backend, token) as (_, url), client(api, url, token) as session:
        assert read_catalog(state, backend, "pending") is None
        assert not (state / "pending-package").exists() and not final.exists()
        assert observe_edits(session, winner, NEW_VERSION, 43) == winning_pins
        assert observe_edits(session, loser, NEW_VERSION, 44) == losing_pins
        assert session.call("apply_change_set", winner_request) == winner
        assert package_inventory(baseline_folder) == first_inventory

    late = interrupted(server, state, backend, api, token, library, AFTER_EXPORT, winner, final)
    candidate_id = late["pending_snapshot"]
    with daemon(server, state, backend, token) as (_, url), client(api, url, token) as session:
        assert read_catalog(state, backend, "pending") is None
        assert not (state / "pending-package").exists()
        auth_after = unauthorized_status(url)
        assert candidate_id in read_catalog(state, backend, "state")["snapshots"]
        assert package_inventory(final) == late["complete_staged_or_published_inventory"]
        assert package_inventory(baseline_folder) == first_inventory
        assert observe_edits(session, winner, NEW_VERSION, 43) == winning_pins
        assert observe_edits(session, loser, NEW_VERSION, 44) == losing_pins
        retry = deny(session, "commit_workspace", scope(winner), "Conflict")
        competing = deny(session, "commit_workspace", scope(loser), "Conflict")
        assert session.call("apply_change_set", winner_request) == winner
        assert session.call("open_workspace", {"snapshot_id": candidate_id})["base_snapshot"] == candidate_id
        assert session.call("open_workspace", {"snapshot_id": published["snapshot_id"]})["base_snapshot"] == published["snapshot_id"]
        candidate_edges = check_published(final, candidate_id, winning_pins)
        assert len(list((state / "packages/fixture").iterdir())) == 2
        assert (root / "retained-external-package-directory/external.txt").read_text() == "outside Toolchain\n"
        assert git_state(repo) == external_git

    return {
        "backend": backend, "client": api,
        "permissions": {"unauthenticated_http_before": auth_before,
                        "unauthenticated_http_after": auth_after, "endpoint_mode": "0600"},
        "stale_revision": stale, "exact_apply_reply_reused": True,
        "external_destination_conflict": external_failure,
        "competing_version_conflict": competing, "committed_retry_conflict": retry,
        "old_package_inventory": first_inventory,
        "old_snapshot": published["snapshot_id"], "dependency_snapshot": dependency,
        "new_snapshot": candidate_id, "old_pins": old, "winner_pins": winning_pins, "loser_pins": losing_pins,
        "old_proof_edges": old_edges, "winner_proof_edges": before_winner, "loser_proof_edges": before_loser,
        "old_package_edges": first_edges, "new_package_edges": candidate_edges,
        "early": early, "late": late, "git": external_git,
        "ordinary_external_file_preserved": True, "recovered_package_exact_bytes": True,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--case", choices=("json-bundled", "json-independent", "sqlite-bundled", "sqlite-independent"))
    args = parser.parse_args()
    assert digest(args.server) == BINARY
    paths = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    tree_ids = {path: git(ROOT, "rev-parse", f"{BASELINE}:{path}") for path in paths}
    assert tree_ids == {path: git(ROOT, "rev-parse", f"{BUILD}:{path}") for path in paths}
    records = []
    with TemporaryDirectory(prefix="llmlang-workspace-recovery-") as temp:
        scratch = Path(temp)
        library = scratch / "checkpoint.so"
        subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC",
                        "-o", str(library), str(HERE / "checkpoint.c"), "-ldl"], check=True)
        for backend in ("json", "sqlite"):
            for api in ("bundled", "independent"):
                if args.case is not None and f"{backend}-{api}" != args.case:
                    continue
                with TemporaryDirectory(prefix=f"{backend}-{api}-", dir=scratch) as directory:
                    records.append(run_case(args.server, library, Path(directory), backend, api))
    print(json.dumps({
        "baseline": BASELINE, "toolchain_build_source": BUILD, "server_sha256": BINARY,
        "matched_source_git_ids": tree_ids, "python": platform.python_version(),
        "host": f"{platform.system()} {platform.machine()}", "git": git(ROOT, "--version"),
        "cases": records,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
