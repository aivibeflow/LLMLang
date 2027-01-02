"""Replay ordinary interrupted operations on one narrowed caller history."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import gzip
from hashlib import sha256
import http.client
import json
import os
from pathlib import Path
import runpy
import secrets
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
FIXTURE = json.loads((HERE / "fixture.json").read_bytes())
BASELINE = "cff071db40ba73fabcec20ce30dcfef644dc615f"
PREPARED = "153976c60f209f761da543f3a8b7e3e3760287f9"
SERVER_SHA = "70823ae56b6038707a768520efd091b3ef590924517001aed16266ee63f169d8"
RESEARCH = HERE.parents[1]
R12 = HERE.parent / "GIT-SPG-PUBLICATION-CUTS-01"
RT19 = RESEARCH / "RT-19/PERSISTENT-MCP-WORKSPACE-RECOVERY-01"
SCALAR = RESEARCH / "RT-11/CONSUMED-CONTRACT-NATIVE-ACTION-01/check.py"
STORE = "sqlite"
APPLY = ("stage state", "persist state")
COMMIT = ("write package tables", "write package metadata", "write pending journal",
          "publish package", "persist state")
IMPORT = ("stage state", "persist state")
RECORDS = ("bindings.json", "interfaces.json", "contract_rules.json", "contracts.json")
RPC = []
GIT, MCP, SOURCE = {}, {}, {}


def git(repo, *args):
    env = os.environ | {"GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
                        "GIT_AUTHOR_NAME": "RT-24 fixture", "GIT_AUTHOR_EMAIL": "fixture@example.invalid",
                        "GIT_COMMITTER_NAME": "RT-24 fixture", "GIT_COMMITTER_EMAIL": "fixture@example.invalid",
                        "GIT_AUTHOR_DATE": "2000-01-01T00:00:00Z", "GIT_COMMITTER_DATE": "2000-01-01T00:00:00Z"}
    command = ["git", "-c", "core.hooksPath=/dev/null", "-C", str(repo), *args]
    return subprocess.check_output(command, env=env, timeout=30)


def obj_view(repo):
    result = GIT["git_objects"](repo)
    for path, record in result["files"].items():
        if path.rsplit("/", 1)[-1] in RECORDS:
            record["bytes_b64"] = GIT["encode"](git(repo, "cat-file", "blob", record["oid"]))
    return result


def record(client, tool, args, *, succeeds=True):
    response = client.call(tool, args, succeeds=succeeds)
    RPC.append({"tool": tool, "arguments": args, "error": not succeeds, "response": response})
    return response


def daemon(server, state):
    token = secrets.token_hex(32)
    return MCP["daemon"](server, state, STORE, token), token


def author(server, seed):
    state, repo = seed / "state", seed / "repo"
    repo.mkdir(parents=True)
    git(repo, "init", "-q", "-b", "main", "--object-format=sha1")
    fixture_provider, fixture_caller = FIXTURE["provider"], FIXTURE["caller"]
    local, version, contract, function = (SOURCE[key] for key in ("local", "version", "contract", "function"))
    edit, scope, new = (SOURCE[key] for key in ("change", "scope", "new"))
    launch, token = daemon(server, state)
    with launch as (_, url), MCP["client"]("independent", url, token) as client:
        providers = {}
        for release, promise in (("1", "oldPublic"), ("2", "newPublic")):
            workspace = edit(client, new(client, fixture_provider), f"provider-{release}", [
                version(release),
                contract("provided", FIXTURE["provided"]), contract("public", FIXTURE[promise]),
                function("supply", FIXTURE["providerBody"]["canonicalBody"], local("provided")),
                *SOURCE["export"]("supply", fixture_provider, local("public")),
            ])
            published = client.call("commit_workspace", scope(workspace))
            providers[release] = {"publication": published, "identities": workspace["identities"]}
        old, new_provider = (providers[n]["identities"] for n in ("1", "2"))

        def body(provider):
            return FIXTURE["callerBody"]["canonicalBody"].replace("{callee}", provider["supply"]).replace(
                "{required}", provider["public"])

        def dependency(value, previous=None):
            return {"op": "pin_dependency", "name": fixture_provider, "version": value, "expected_version": previous}

        old_ws = edit(client, new(client, fixture_caller), "old-caller", [
            version("1"), dependency("1"), contract("goal", FIXTURE["oldCallerPublic"]),
            function("entry", body(old), local("goal")), *SOURCE["export"]("entry", fixture_caller, local("goal")),
        ])
        old_id = old_ws["identities"]["entry"]
        old_report = client.call("verify_workspace", scope(old_ws))
        assert old_report["report"]["report"]["status"] == "VERIFIED"
        caller = client.call("commit_workspace", scope(old_ws))
        workspace = client.call("open_workspace", {"snapshot_id": caller["snapshot_id"]})
        uri = f'llmlang://workspace/{workspace["workspace_id"]}/object/functions/{old_id}'
        previous = SOURCE["read_object"](client, uri)
        repin = [version("2", "1"), dependency("2", "1")]
        operations = repin + [
            {"op": "unbind", "name": f"{fixture_caller}.api", "expected_implementation": old_id},
            contract("goal", FIXTURE["newPublic"]),
            function("entry", body(new_provider), local("goal")),
            *SOURCE["export"]("entry", fixture_caller, local("goal")),
            {"op": "remove_object", "table": "functions", "identity": old_id,
             "expected_hash": previous["content_hash"]},
        ]
        apply = SOURCE["apply_request"]
        request = apply(workspace["workspace_id"], workspace["revision"], "narrowed-caller", operations)
        control = apply(workspace["workspace_id"], workspace["revision"], "repin-only", repin)
        tools = {tool["name"]: tool["inputSchema"] for tool in client.request("tools/list")["tools"]}
    shutil.copytree(providers["1"]["publication"]["package_path"], repo / "payload/provider")
    shutil.copytree(caller["package_path"], repo / "payload/caller")
    GIT["commit"](repo, "Select prior public contract")
    return {"providers": providers, "old_caller": caller, "old_identities": old_ws["identities"],
            "old_edge": old_report["report"]["report"]["calls"], "request": request, "control": control,
            "predecessor": obj_view(repo), "tools": tools}


def catalog(state, workspace=None):
    current = MCP["read_catalog"](state, STORE, "state")
    pending = MCP["read_catalog"](state, STORE, "pending")
    row = current["workspaces"].get(workspace)
    return {"snapshots": sorted(current["snapshots"]),
            "pending": None if pending is None else pending["snapshot_id"],
            "workspace": None if row is None else {"revision": row["revision"],
                                                  "committed": row.get("committed"),
                                                  "receipts": row["requests"]}}


def package_state(state):
    staged = state / "pending-package"
    final = state / f'packages/{FIXTURE["caller"]}/2'
    return {"staged": GIT["inventory"](staged) if staged.exists() else None,
            "final": GIT["inventory"](final) if final.exists() else None}


def stop_at(server, state, workspace, library, point, args):
    trace = state.parent / "checkpoint.jsonl"
    token = secrets.token_hex(32)
    with MCP["daemon"](server, state, STORE, token, library=library, trace=trace, point=point) as (process, url):
        with MCP["client"]("independent", url, token) as client, ThreadPoolExecutor(max_workers=1) as pool:
            communication = pool.submit(client.call, point.split("/", 1)[0], args)
            try:
                MCP["wait_for_checkpoint"](process, trace, point)
                stopped = {"catalog": catalog(state, workspace), "files": package_state(state),
                           "trace": json.loads(trace.read_text().splitlines()[-1])}
            finally:
                process.kill()
                exit_code = process.wait(timeout=10)
            try:
                communication.result(timeout=10)
            except (http.client.RemoteDisconnected, ConnectionResetError) as error:
                stopped["transport"] = type(error).__name__
            else:
                raise AssertionError(f"{point} returned a reply")
    return stopped | {"exit": exit_code}


def cold_import(server, repo, case, old_provider_path=None):
    destination = case / "cold"
    destination.mkdir()
    clone = destination / "clone"
    git(destination, "clone", "-q", "--no-local", "--", str(repo), str(clone))
    view = obj_view(clone)
    launch, token = daemon(server, destination / "store")
    with launch as (_, url), MCP["client"]("independent", url, token) as client:
        if old_provider_path is not None:
            old = record(client, "import_package", {"path": old_provider_path})
            refused = record(client, "import_package", {"path": str(clone / "payload/caller")}, succeeds=False)
        else:
            old = refused = None
        provider = record(client, "import_package", {"path": str(clone / "payload/provider")})
        caller = record(client, "import_package", {"path": str(clone / "payload/caller")})
        spg = record(client, "inspect_spg", {"snapshot_id": caller["snapshot_id"], "table": "functions"})
    return {"git": view, "provider": provider, "caller": caller, "spg": spg,
            "crossed": {"provider": old, "refusal": refused} if old else None}


def verify_edit(client, request, applied):
    scope = {"workspace_id": request["workspace_id"], "expected_revision": applied["revision"]}
    return record(client, "verify_workspace", scope)["report"]["report"]


def run_publication(server, library, seed, case, history, point):
    initial = len(RPC)
    state, repo = case / "state", case / "repo"
    shutil.copytree(seed / "state", state)
    shutil.copytree(seed / "repo", repo)
    request = history["request"]
    workspace = request["workspace_id"]
    scope = {"workspace_id": workspace, "expected_revision": request["expected_revision"] + 1}
    before = GIT["git_view"](repo)
    method, phase = point.split("/", 1)
    if method == "commit_workspace":
        launch, token = daemon(server, state)
        with launch as (_, url), MCP["client"]("independent", url, token) as client:
            applied = record(client, "apply_change_set", request)
            verified = verify_edit(client, request, applied)
    actual_args = request if method == "apply_change_set" else scope
    stopped = stop_at(server, state, workspace, library, point, actual_args)
    after_stop = GIT["git_view"](repo)
    launch, token = daemon(server, state)
    with launch as (_, url), MCP["client"]("independent", url, token) as client:
        resumed = {"catalog": catalog(state, workspace), "files": package_state(state),
                   "git": GIT["git_view"](repo)}
        applied_retry = record(client, "apply_change_set", request)
        if method == "apply_change_set":
            verified = verify_edit(client, request, applied_retry)
        else:
            assert applied_retry == applied
        completed = method == "commit_workspace" and phase in ("publish package", "persist state")
        retry = record(client, "commit_workspace", scope, succeeds=not completed)
        target = resumed["catalog"]["workspace"]["committed"] if completed else retry["snapshot_id"]
    recovered = package_state(state)["final"]
    pre_git = GIT["git_view"](repo)
    for role, source in {
        "provider": Path(history["providers"]["2"]["publication"]["package_path"]),
        "caller": state / f'packages/{FIXTURE["caller"]}/2',
    }.items():
        package = repo / f"payload/{role}"
        shutil.rmtree(package)
        shutil.copytree(source, package)
    GIT["commit"](repo, "Select narrowed caller and provider")
    old_provider = history["providers"]["1"]["publication"]["package_path"] if point == FIXTURE[
        "commitArmForImportCuts"] else None
    cold = cold_import(server, repo, case, old_provider)
    return {"rpc": RPC[initial:], "before": before, "stopped": stopped, "git_at_stop": after_stop,
            "resumed": resumed, "applied": applied_retry, "verified": verified, "commit_retry": retry,
            "request": actual_args, "target": target, "recovered_inventory": recovered,
            "git_before_external_commit": pre_git, "cold": cold}


def control_repin(server, seed, case, history):
    shutil.copytree(seed / "state", case)
    workspace = history["request"]["workspace_id"]
    launch, token = daemon(server, case)
    with launch as (_, url), MCP["client"]("independent", url, token) as client:
        before = catalog(case, workspace)
        refused = record(client, "apply_change_set", history["control"], succeeds=False)
        unsupported = record(client, "commit_workspace", {"workspace_id": workspace, "expected_revision": 0,
                             "expected_git_parent": history["predecessor"]["view"]["commit"]}, succeeds=False)
        return {"before": before, "after": catalog(case, workspace),
                "repin_only": refused, "unsupported": unsupported}


def run_import(server, library, root, nominated, target, result):
    root.mkdir()
    repo = root / "repo"
    git(root, "clone", "-q", "--no-local", "--", str(nominated), str(repo))
    chosen = obj_view(repo)
    seed = root / "provider-state"
    launch, token = daemon(server, seed)
    with launch as (_, url), MCP["client"]("independent", url, token) as client:
        provider = record(client, "import_package", {"path": str(repo / "payload/provider")})
    for phase in IMPORT:
        start = len(RPC)
        state = root / phase.replace(" ", "-") / "state"
        shutil.copytree(seed, state)
        request = {"path": str(repo / "payload/caller")}
        point = "import_package/" + phase
        stopped = stop_at(server, state, None, library, point, request)
        launch, token = daemon(server, state)
        with launch as (_, url), MCP["client"]("independent", url, token) as client:
            resumed = catalog(state)
            present = phase == "persist state"
            lookup = record(client, "inspect_spg", {"snapshot_id": target, "table": "functions"}, succeeds=present)
            imported = record(client, "import_package", request)
            after = catalog(state)
        result[point] = {"request": request, "stopped": stopped, "resumed": resumed, "lookup": lookup,
                         "imported": imported, "after": after, "rpc": RPC[start:],
                         "git": chosen, "git_after": GIT["git_view"](repo), "provider": provider}


def run(server, area, raw):
    library = area / "checkpoint.so"
    subprocess.run(["cc", "-shared", "-fPIC", "-o", library, RT19 / "checkpoint.c", "-ldl"], check=True, timeout=30)
    exact = sha256(server.read_bytes()).hexdigest()
    assert exact == SERVER_SHA
    pins = {}
    for path in ("draft/src/server", "draft/src/library", "draft/build/server", str(SCALAR.relative_to(ROOT)),
                 str(R12.relative_to(ROOT)), str(RT19.relative_to(ROOT))):
        pins[path] = git(ROOT, "rev-parse", f"{BASELINE}:{path}").decode().strip()
        assert not git(ROOT, "diff", BASELINE, "--", path)
        if path.startswith("draft/"):
            assert git(ROOT, "rev-parse", f"{PREPARED}:{path}").decode().strip() == pins[path]
    GIT.update(runpy.run_path(str(R12 / "replay.py")))
    MCP.update(runpy.run_path(str(RT19 / "run.py")))
    SOURCE.update(runpy.run_path(str(SCALAR)))
    receipt = {"baseline": BASELINE, "seed": os.environ.get("PYTHONHASHSEED"), "server_sha256": exact,
               "checkpoint_sha256": sha256(library.read_bytes()).hexdigest(), "trees": pins,
               "native": {}, "import": {}}
    def save():
        raw.write_bytes(gzip.compress(json.dumps(receipt, sort_keys=True, indent=2).encode() + b"\n", mtime=0))

    seed = area / "origin"
    try:
        receipt["history"] = history = author(server, seed)
        receipt["controls"] = control_repin(server, seed, area / "controls", history)
        for method, steps in (("apply_change_set", APPLY), ("commit_workspace", COMMIT)):
            for step in steps:
                point = f"{method}/{step}"
                case = area / point.replace("/", "-").replace(" ", "-")
                receipt["native"][point] = run_publication(server, library, seed, case, history, point)
                if point == FIXTURE["commitArmForImportCuts"]:
                    selected_repo = case / "repo"
                save()
        target = receipt["native"][FIXTURE["commitArmForImportCuts"]]["target"]
        run_import(server, library, area / "import", selected_repo, target, receipt["import"])
        save()
    except Exception as error:
        receipt["failure"] = {"type": type(error).__name__, "message": str(error), "attempts": RPC}
        save()
        raise


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--scratch", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="narrowed-recovery-", dir=args.scratch) as directory:
        run(args.server.resolve(), Path(directory), args.output.resolve())


if __name__ == "__main__":
    main()
