"""Exercise matched publication cuts on the maintained MCP and local Git routes."""

import argparse
import base64
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import http.client
import json
import os
from pathlib import Path
import runpy
import secrets
import shutil
import signal
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = "153976c60f209f761da543f3a8b7e3e3760287f9"
PRIOR = ROOT / "research/toolchain-and-collaboration/RT-19/PERSISTENT-MCP-WORKSPACE-RECOVERY-01"
BRANCH = "refs/heads/main"
SOURCES = ("draft/build/server/Cargo.lock", "draft/build/server/tests/mcp_e2e.py",
           "draft/build/server/mcp_client.py", "draft/build/server/tests/mcp_test_daemon.py",
           str((PRIOR / "run.py").relative_to(ROOT)), str((PRIOR / "checkpoint.c").relative_to(ROOT)))
TRANSCRIPT = []


def command(args, *, cwd=ROOT, allow_error=False, env=None, timeout=30):
    result = subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=timeout)
    if result.returncode:
        TRANSCRIPT.append({"command": list(map(str, args)), "exit": result.returncode,
                           "stdout": result.stdout.decode(errors="replace"),
                           "stderr": result.stderr.decode(errors="replace")})
        if not allow_error:
            result.check_returncode()
    return result


def git(repo, *args, allow_error=False):
    env = os.environ | {
        "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull, "GIT_OPTIONAL_LOCKS": "0",
        "GIT_AUTHOR_NAME": "Publication Fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
        "GIT_COMMITTER_NAME": "Publication Fixture", "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
        "GIT_AUTHOR_DATE": "2000-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2000-01-01T00:00:00Z",
    }
    return command(["git", "-c", "core.hooksPath=/dev/null", *args], cwd=repo,
                   env=env, allow_error=allow_error)


def text(repo, *args):
    return git(repo, *args).stdout.decode().strip()


def digest(data):
    return sha256(data).hexdigest()


def fingerprint(path):
    return digest(path.read_bytes())


def encode(data):
    return base64.b64encode(data).decode("ascii")


def inventory(folder):
    return {str(path.relative_to(folder)): fingerprint(path)
            for path in sorted(folder.rglob("*")) if path.is_file()}


def git_view(repo):
    return {"commit": text(repo, "rev-parse", BRANCH),
            "tree": text(repo, "rev-parse", f"{BRANCH}^{{tree}}"),
            "index": text(repo, "write-tree"),
            "status": text(repo, "status", "--porcelain=v1", "--untracked-files=all"),
            "worktree": inventory(repo / "payload")}


def commit(repo, label):
    git(repo, "add", "--all", "payload")
    git(repo, "commit", "--quiet", "--no-gpg-sign", "-m", label)


def git_objects(repo):
    view = git_view(repo)
    commit_data = git(repo, "cat-file", "commit", view["commit"]).stdout
    tree_data = {}

    def read_tree(oid):
        tree_data[oid] = encode(git(repo, "cat-file", "tree", oid).stdout)
        for entry in git(repo, "ls-tree", "-z", oid).stdout.split(b"\0"):
            if entry.startswith(b"040000 tree "):
                read_tree(entry.split(b"\t", 1)[0].split()[2].decode())

    read_tree(view["tree"])
    files = {}
    file_rows = git(repo, "ls-tree", "-r", "-z", view["tree"]).stdout
    for row in filter(None, file_rows.split(b"\0")):
        header, path = row.decode().split("\t", 1)
        mode, kind, oid = header.split()
        assert (mode, kind) == ("100644", "blob")
        data = git(repo, "cat-file", "blob", oid).stdout
        assert data == (repo / path).read_bytes()
        entry = {"oid": oid, "sha256": digest(data)}
        if path.rsplit("/", 1)[-1] in {
            "package.json", "manifest.json", "functions.json", "verification_obligations.json",
        }:
            entry["bytes_b64"] = encode(data)
        files[path] = entry
    return {"view": view, "commit_bytes_b64": encode(commit_data), "trees_b64": tree_data, "files": files}


def request(session, tool, arguments, *, succeeds=True):
    result = session.call(tool, arguments, succeeds=succeeds)
    TRANSCRIPT.append({"tool": tool, "arguments": arguments, "reply": result})
    return result


def prepare(prior, server, sandbox, backend):
    state, repo = sandbox / "state", sandbox / "repo"
    repo.mkdir(parents=True)
    git(repo, "init", "--quiet", "--initial-branch=main", "--object-format=sha1")
    token = secrets.token_hex(32)
    with prior["daemon"](server, state, backend, token) as (_, url):
        with prior["client"]("independent", url, token) as session:
            baseline, dependency, old, old_edges, stale, branches = prior["initialize"](session, state)
            winner_request, winner, pins = branches[0]
            _, sibling, sibling_pins = branches[1]
            checked = request(session, "verify_workspace", prior["scope"](winner))
            assert checked["report"]["report"]["status"] == "VERIFIED"
            assert {tuple(row) for row in prior["checked_report"](session, winner, pins)} >= {
                (pins["main"], pins["add"], pins["contract"])}
            tools = session.request("tools/list")["tools"]
    for name in ("dependency", "fixture"):
        shutil.copytree(state / f"packages/{name}/1.0.0", repo / f"payload/{name}")
    commit(repo, "Select original package")
    return {"baseline": baseline["snapshot_id"], "dependency": dependency,
            "original_pins": old, "original_edges": old_edges, "author_stale": stale,
            "edit_request": winner_request, "candidate": prior["scope"](winner), "candidate_pins": pins,
            "sibling": prior["scope"](sibling), "sibling_pins": sibling_pins,
            "verification_status": checked["report"]["report"]["status"],
            "tool_names": sorted(tool["name"] for tool in tools),
            "schemas": {tool["name"]: tool["inputSchema"] for tool in tools
                        if tool["name"] in ("commit_workspace", "import_package")}}


def cut(prior, server, state, backend, library, token, point, scope):
    trace = state.parent / "checkpoint.jsonl"
    final = state / "packages/fixture/2.0.0"
    with prior["daemon"](server, state, backend, token, library=library, trace=trace, point=point) as (proc, url):
        with prior["client"]("independent", url, token) as session, ThreadPoolExecutor(max_workers=1) as pool:
            communication = pool.submit(session.call, "commit_workspace", scope)
            try:
                prior["wait_for_checkpoint"](proc, trace, point)
                pending = prior["read_catalog"](state, backend, "pending")
                catalog = prior["read_catalog"](state, backend, "state")
                staged = state / "pending-package"
                observation = {"workspace": catalog["workspaces"][scope["workspace_id"]]["committed"],
                               "catalog": sorted(catalog["snapshots"]), "pending": pending["snapshot_id"],
                               "staged": staged.is_dir(), "exported": final.is_dir(),
                               "inventory": inventory(final if final.is_dir() else staged)}
                observation["trace"] = json.loads(trace.read_text().splitlines()[-1])
            finally:
                proc.kill()
                observation_exit = proc.wait(timeout=8)
            try:
                communication.result(timeout=10)
            except (http.client.RemoteDisconnected, ConnectionResetError) as error:
                observation["transport"] = type(error).__name__
            else:
                raise AssertionError("Publication returned a response across process loss")
    observation["process_exit"] = observation_exit
    assert observation_exit == -signal.SIGKILL
    return observation


def cold(prior, server, root, repo, backend, pins):
    root.mkdir()
    clone = root / "clone"
    git(root, "clone", "--quiet", "--no-local", "--", str(repo), str(clone))
    selected = git_objects(clone)
    token = secrets.token_hex(32)
    with prior["daemon"](server, root / "catalog", backend, token) as (_, url):
        with prior["client"]("independent", url, token) as session:
            dependency, fixture = [
                request(session, "import_package", {"path": str(clone / f"payload/{name}")})
                for name in ("dependency", "fixture")
            ]
            resources = {role: prior["read_object"](
                session, f"llmlang://snapshot/{fixture['snapshot_id']}/object/functions/{pins[role]}")
                for role in ("main", "add")}
    return {"git": selected, "dependency": dependency, "fixture": fixture, "functions": resources}


def replay_arm(prior, server, library, prepared, root, backend, input_data, arm, point):
    start = len(TRANSCRIPT)
    shutil.copytree(prepared, root)
    state, repo = root / "state", root / "repo"
    token = secrets.token_hex(32)
    scope, sibling_scope = input_data["candidate"], input_data["sibling"]
    before = git_view(repo)
    with prior["daemon"](server, state, backend, token) as (_, url):
        with prior["client"]("independent", url, token) as session:
            unsupported = request(session, "commit_workspace",
                                  scope | {"expected_git_parent": before["commit"]}, succeeds=False)
            unknown_args = {"name": "synchronized_commit", "arguments": {}}
            status, _, body = session.post("tools/call", unknown_args, 9999)
            unknown_tool = {"status": status, "reply": json.loads(body)}
            TRANSCRIPT.append({"tool": "synchronized_commit", **unknown_tool})
            open_before = request(session, "inspect_workspace", {"workspace_id": scope["workspace_id"]})
    paused = cut(prior, server, state, backend, library, token, point, scope)
    at_cut = git_view(repo)
    with prior["daemon"](server, state, backend, token) as (_, url):
        reopened = git_view(repo)
        catalog = prior["read_catalog"](state, backend, "state")
        pending = prior["read_catalog"](state, backend, "pending")
        final = state / "packages/fixture/2.0.0"
        exported = final.is_dir()
        found = arm == "after_export"
        with prior["client"]("independent", url, token) as session:
            lookup = request(session, "inspect_spg", {"snapshot_id": paused["pending"], "table": "functions"},
                             succeeds=found)
            reopened_workspace = request(session, "inspect_workspace", {"workspace_id": scope["workspace_id"]})
            sibling = request(session, "inspect_workspace", {"workspace_id": sibling_scope["workspace_id"]})
            replayed_edit = request(session, "apply_change_set", input_data["edit_request"])
            retry = request(session, "commit_workspace", scope, succeeds=not found)
        recovered = {"catalog": sorted(catalog["snapshots"]), "pending": pending,
                     "exported": exported, "lookup": lookup, "workspace": reopened_workspace,
                     "sibling": sibling, "replayed_edit": replayed_edit, "retry": retry}
    predecessor = cold(prior, server, root / "cold-before", repo, backend, input_data["original_pins"])
    target_files = inventory(final)
    shutil.rmtree(repo / "payload/fixture")
    shutil.copytree(final, repo / "payload/fixture")
    commit(repo, "Select recovered target package")
    target = cold(prior, server, root / "cold-after", repo, backend, input_data["candidate_pins"])
    stale = git(repo, "update-ref", BRANCH, before["commit"], before["commit"], allow_error=True)
    after_stale = git_view(repo)
    return {"arm": arm, "scope": scope, "before": before, "at_cut": at_cut, "reopened": reopened,
            "unsupported": unsupported, "unknown_tool": unknown_tool, "open_before": open_before,
            "pause": paused, "recovered": recovered, "predecessor": predecessor, "target": target,
            "recovered_inventory": target_files, "stale_ref_exit": stale.returncode,
            "stale_ref_stderr": stale.stderr.decode(), "after_stale": after_stale,
            "transcript": TRANSCRIPT[start:]}


def run(server, scratch, output):
    prior = runpy.run_path(str(PRIOR / "run.py"))
    pins = {}
    for relative in SOURCES:
        expected = git(ROOT, "show", f"{BASE}:{relative}").stdout
        assert (ROOT / relative).read_bytes() == expected, relative
        pins[relative] = digest(expected)
    for subtree in ("draft/src/server", "draft/src/library", "draft/build/server"):
        assert not git(ROOT, "diff", BASE, "--", subtree).stdout
    library = scratch / "checkpoint.so"
    command(["cc", "-shared", "-fPIC", "-o", library, PRIOR / "checkpoint.c", "-ldl"])
    result = {"baseline": BASE, "input_sha256": pins, "tools": {
        "server_sha256": fingerprint(server), "checkpoint_sha256": fingerprint(library),
        "git": text(ROOT, "--version"), "python": sys.version.split()[0],
        "rustc": command(["rustc", "--version"]).stdout.decode().strip(),
        "dotnet": command(["dotnet", "--version"]).stdout.decode().strip(),
        "boogie": command(["boogie", "/version"]).stdout.decode().strip(),
        "z3": command(["z3", "--version"]).stdout.decode().strip(),
    }, "seed": os.environ.get("PYTHONHASHSEED"), "pairs": {}}
    try:
        for backend in ("json", "sqlite"):
            prepared = scratch / backend / "prepared"
            input_data = prepare(prior, server, prepared, backend)
            arms = {}
            result["pairs"][backend] = {"input": input_data, "arms": arms}
            for arm, point in (("after_pending", prior["AFTER_PENDING"]), ("after_export", prior["AFTER_EXPORT"])):
                arms[arm] = replay_arm(prior, server, library, prepared, prepared.parent / arm,
                                       backend, input_data, arm, point)
                output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
    except Exception as error:
        result["failure"] = {"exception": type(error).__name__, "message": str(error), "transcript": TRANSCRIPT}
        output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--scratch", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="git-spg-cuts-", dir=args.scratch) as directory:
        run(args.server.resolve(), Path(directory), args.output.resolve())


if __name__ == "__main__":
    main()
