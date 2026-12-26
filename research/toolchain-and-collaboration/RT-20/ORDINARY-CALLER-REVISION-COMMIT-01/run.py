"""Exercise the maintained revision gate on actual typed caller candidates."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import platform
import secrets
from shutil import copytree
import subprocess
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = json.loads((HERE / "bodies.json").read_text())
SOURCE = ROOT / "research/toolchain-and-collaboration/RT-19/PERSISTENT-MCP-WORKSPACE-RECOVERY-01/run.py"
SPEC = importlib.util.spec_from_file_location("prior_rt19", SOURCE)
prior = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(prior)
from mcp_e2e import apply_request, call_expression, first_operations, implementation, local, scope, second_operations


GIT = prior.git
PACKAGE = "ordinary_caller_revision"


def digest(data):
    return sha256(data).hexdigest()


def git_state(repo):
    return {
        "head": GIT(repo, "rev-parse", "HEAD"),
        "refs": GIT(repo, "show-ref"),
        "index_tree": GIT(repo, "write-tree"),
        "status": GIT(repo, "status", "--porcelain", "--untracked-files=all"),
        "files": {str(path.relative_to(repo)): prior.digest(path)
                  for path in sorted((repo / PACKAGE).rglob("*")) if path.is_file()},
    }


def tracked_package(repo, export):
    local = repo / PACKAGE
    copytree(export, local, dirs_exist_ok=True)
    GIT(repo, "add", "--", PACKAGE)
    GIT(repo, "commit", "-qm", f"Record ordinary SPG package {export.name}")
    state = git_state(repo)
    assert state["status"] == ""
    tracked = GIT(repo, "ls-tree", "-r", "--name-only", "HEAD").splitlines()
    assert sorted(tracked) == sorted(state["files"])
    for path in tracked:
        content = subprocess.check_output(["git", "-C", str(repo), "show", f"HEAD:{path}"])
        assert digest(content) == state["files"][path] == prior.digest(export / Path(path).relative_to(PACKAGE))
    state["manifest_sha256"] = prior.digest(export / "manifest.json")
    return state


def typed_calls(client, stage, *, snapshot=False):
    identifier = stage["snapshot_id"] if snapshot else stage["workspace_id"]
    key = "snapshot_id" if snapshot else "workspace_id"
    return client.call("inspect_spg", {key: identifier})["call_graph"]["edges"]


def chosen_edge(ids):
    return {
        "caller": ids["main"], "callee": ids["add"],
        "required_contract_hash": ids["contract"],
    }


def source(client, kind, subject, ids, provider_body):
    def read(record):
        return prior.read_object(client, f"llmlang://{kind}/{subject}/object/functions/{ids[record]}")
    provider, caller = read("add"), read("main")
    edge = chosen_edge(ids)
    expected_caller = (BODIES["caller"]["canonicalBody"]
                       .replace("{callee_impl_hash}", ids["add"])
                       .replace("{required_contract_hash}", ids["contract"]))
    assert [provider["row"]["canonical_body"], caller["row"]["canonical_body"]] == [provider_body, expected_caller]
    return {
        "edge": edge, "provider_body": provider_body, "caller_body": expected_caller,
        "provider_content": provider["content_hash"], "caller_content": caller["content_hash"],
    }


def report_edge(edge):
    return {"caller_impl_hash": edge["caller"], "callee_impl_hash": edge["callee"],
            "required_contract_hash": edge["required_contract_hash"]}


def verify(client, stage, edge):
    response = client.call("verify_workspace", scope(stage))
    assert response["workspace_id"] == stage["workspace_id"] and response["revision"] == stage["revision"]
    report = response["report"]
    assert report["ok"] and report["report"]["status"] == "VERIFIED"
    exact = report_edge(edge)
    assert any(exact.items() <= row.items() for row in report["report"]["calls"])
    return {"workspace": response["workspace_id"], "revision": response["revision"],
            "status": report["report"]["status"], "exact_call": exact}


def edit(client, workspace, key, ops):
    result = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], key, ops))
    assert result["revision"] == workspace["revision"] + 1
    return result


def new_candidate(client, workspace, key, old_ids, old_source, body):
    ops = second_operations(old_ids, {"add": old_source["provider_content"], "main": old_source["caller_content"]})
    ops[1]["rules"][0]["predicate"] = f'result == {body["value"]}'
    ops[2]["canonical_body"] = [["return", ["i64", body["value"]]]]
    result = edit(client, workspace, key, ops)
    ids = {role: result["identities"][role + "_v2"] for role in ("main", "add", "contract")}
    return result, ids


def stale_control(client, candidate, state):
    checked_before = prior.read_catalog(state, "sqlite", "state")
    refusal = client.call("commit_workspace", scope(candidate), succeeds=False)
    assert refusal["code"] == "StaleRevision", refusal
    assert prior.read_catalog(state, "sqlite", "state") == checked_before
    return refusal


def publication(client, stage):
    result = client.call("commit_workspace", scope(stage))
    assert result["revision"] == stage["revision"]
    return result


def run(server, root, number):
    bodies = BODIES[str(number)]
    directory = root / "state"
    repo = root / "git"
    repo.mkdir()
    GIT(repo, "init", "-q", "-b", "fixture")
    GIT(repo, "config", "core.autocrlf", "false")
    token = secrets.token_urlsafe(32)
    with prior.daemon(server, directory, "sqlite", token) as (_, endpoint):
        with prior.client("bundled", endpoint, token) as client:
            return compare(client, directory, repo, bodies)


def compare(client, state, repo, bodies):
    published_root = state / "packages"
    tools = {tool["name"]: sorted(tool["inputSchema"].get("properties", {}))
             for tool in client.request("tools/list")["tools"]
             if tool["name"] in ("apply_change_set", "verify_workspace", "commit_workspace")}
    assert tools == {
        "apply_change_set": ["expected_revision", "idempotency_key", "operations", "workspace_id"],
        "commit_workspace": ["expected_revision", "run_process_cases", "workspace_id"],
        "verify_workspace": ["expected_revision", "run_process_cases", "workspace_id"],
    }
    base = client.call("create_package", {"name": PACKAGE, "language_version": "0.1.0.0.0"})
    value = bodies["base_provider"]["value"]
    base = edit(client, base, "base", first_operations(result=value, promised=value))
    old_ids = {key: base["identities"][key] for key in ("main", "add", "contract")}
    base_proof = verify(client, base, chosen_edge(old_ids))
    base_publication = publication(client, base)
    base_export = Path(base_publication["package_path"])
    base_git = tracked_package(repo, base_export)
    base_artifacts = prior.package_inventory(published_root)
    old_source = source(client, "snapshot", base_publication["snapshot_id"], old_ids,
                        bodies["base_provider"]["canonicalBody"])
    assert old_source["edge"] in typed_calls(client, base_publication, snapshot=True)
    active = client.call("open_workspace", {"snapshot_id": base_publication["snapshot_id"]})
    sibling = client.call("open_workspace", {"snapshot_id": base_publication["snapshot_id"]})

    before_plan = prior.read_catalog(state, "sqlite", "state")
    plan_raw = apply_request(active["workspace_id"], active["revision"], "plan-field-control", [
        {"op": "set_version", "version": "2.0.0", "expected_version": "1.0.0"},
    ])
    plan = client.call("apply_change_set", {**plan_raw, "change_impact_plan": {"actions": []}}, succeeds=False)
    assert plan["code"] == "InvalidArguments" and "change_impact_plan" in plan["message"], plan
    assert prior.read_catalog(state, "sqlite", "state") == before_plan
    def match_published_base():
        assert prior.package_inventory(published_root) == base_artifacts
        current = git_state(repo)
        assert current == {key: value for key, value in base_git.items() if key != "manifest_sha256"}
    match_published_base()

    candidate, ids = new_candidate(client, active, "candidate-a", old_ids, old_source,
                                   bodies["candidate_a_provider"])
    candidate_source = source(client, "workspace", candidate["workspace_id"], ids,
                              bodies["candidate_a_provider"]["canonicalBody"])
    assert candidate_source["edge"] in typed_calls(client, candidate)
    first_proof = verify(client, candidate, candidate_source["edge"])
    substituted = edit(client, candidate, "substitute-retained-provider", [
        implementation("retargeted", call_expression(old_ids["add"], ids["contract"]), ids["contract"]),
        {"op": "bind", "interface": candidate["identities"]["public_v2"],
         "implementation": local("retargeted"), "expected_implementation": ids["main"]},
        {"op": "set_entry_point", "implementation": local("retargeted"), "expected_implementation": ids["main"]},
    ])
    bad = {"add": old_ids["add"], "contract": ids["contract"],
           "main": substituted["identities"]["retargeted"]}
    bad_edge = chosen_edge(bad)
    assert bad_edge != candidate_source["edge"] and bad_edge in typed_calls(client, substituted)
    invalid_source = source(client, "workspace", substituted["workspace_id"], bad,
                            bodies["base_provider"]["canonicalBody"])
    stale = stale_control(client, candidate, state)
    match_published_base()
    current = client.call("commit_workspace", scope(substituted), succeeds=False)
    assert current["code"] == "VerificationFailed", current
    result = current["verification"]
    assert result["workspace_id"] == substituted["workspace_id"] and result["revision"] == substituted["revision"]
    assert result["report"]["ok"] is False
    failures = result["failures"]
    failed = [row for row in failures if row["kind"] == "provider-guarantee"]
    assert len(failed) == 1, failures
    failure = failed[0]
    assert any(report_edge(bad_edge).items() <= item.items() for item in result["report"]["report"]["calls"])
    assert failure["function"]["impl_hash"] == bad_edge["callee"]
    assert failure["contract"]["contract_hash"] == bad_edge["required_contract_hash"]
    assert failure["comparison_contract"]["contract_hash"] == old_ids["contract"]
    assert failure["evidence"]["observed_outcome"]["value"] == bodies["base_provider"]["value"]
    catalog = prior.read_catalog(state, "sqlite", "state")
    persisted = catalog["workspaces"][substituted["workspace_id"]]["reports"]
    report_scopes = {revision: payload["report"]["report"]["status"] for revision, payload in persisted.items()}
    assert report_scopes == {"1": "VERIFIED", "2": "REJECTED"}, report_scopes
    observed = client.call("inspect_workspace", {"workspace_id": substituted["workspace_id"]})
    assert observed["revision"] == 2 and observed["state"] == "open" and observed["entry_point"] == bad["main"]
    match_published_base()

    accepted, final_ids = new_candidate(client, sibling, "candidate-c", old_ids, old_source,
                                        bodies["sibling_c_provider"])
    final_source = source(client, "workspace", accepted["workspace_id"], final_ids,
                          bodies["sibling_c_provider"]["canonicalBody"])
    final_proof = verify(client, accepted, final_source["edge"])
    assert accepted["revision"] == candidate["revision"] == 1 and final_proof["workspace"] != first_proof["workspace"]
    final_release = publication(client, accepted)
    snapshot = final_release["snapshot_id"]
    final_export = Path(final_release["package_path"])
    assert snapshot != base_publication["snapshot_id"]
    assert final_source == source(client, "snapshot", snapshot, final_ids, bodies["sibling_c_provider"]["canonicalBody"])
    assert final_source["edge"] in typed_calls(client, final_release, snapshot=True)
    reopened = client.call("open_workspace", {"snapshot_id": snapshot})
    assert reopened["revision"] == 0 and reopened["base_snapshot"] == snapshot
    assert reopened["entry_point"] == final_ids["main"]
    assert final_source["edge"] in typed_calls(client, reopened)
    assert git_state(repo)["head"] == base_git["head"]
    final_git = tracked_package(repo, final_export)
    assert final_git["head"] != base_git["head"] and GIT(repo, "rev-parse", "HEAD^") == base_git["head"]
    file_rows = json.loads(subprocess.check_output(["git", "-C", str(repo), "show", f"HEAD:{PACKAGE}/functions.json"]))
    exported = {row["implHash"]: row["canonicalBody"] for row in file_rows}
    assert exported[final_ids["add"]] == final_source["provider_body"]
    assert exported[final_ids["main"]] == final_source["caller_body"]
    return {
        "schema": tools, "base": {"verification": base_proof, "source": old_source,
                                    "snapshot": base_publication["snapshot_id"], "git": base_git},
        "plan_field_refusal": plan, "prior_candidate": {"verification": first_proof, "source": candidate_source},
        "substituted_candidate": {"revision": substituted["revision"], "source": invalid_source,
                                   "stale_refusal": stale, "current_refusal": current,
                                   "persisted_report_scopes": report_scopes},
        "unchanged_after_refusals": {"repository": base_git["head"], "package_members": len(base_artifacts)},
        "accepted_sibling": {"verification": final_proof, "source": final_source,
                              "snapshot": snapshot, "git": final_git, "git_functions": exported,
                              "reopened_revision": reopened["revision"], "reopened_base": reopened["base_snapshot"]},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--fixture", required=True, type=int, choices=(37, 91))
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    server = args.server.resolve()
    assert prior.digest(server) == PROTOCOL["server_sha256"]
    with TemporaryDirectory(prefix="rt20-ordinary-revision-") as temporary:
        result = run(server, Path(temporary), args.fixture)
    args.output.write_text(json.dumps({
        "baseline": PROTOCOL["baseline"], "binary": PROTOCOL["server_sha256"],
        "fixture": args.fixture, "python": platform.python_version(),
        "git_version": GIT(ROOT, "--version"), "results": result,
    }, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
