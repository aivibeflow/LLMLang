"""Measure each missing action of a pinned ordinary caller revision."""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import runpy
import secrets
import shutil
import subprocess
from tempfile import TemporaryDirectory
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
ACTION_IDS = PROTOCOL["action_order"]
SCENARIOS = ["complete", *ACTION_IDS]


def git(root, *args):
    return subprocess.check_output(["git", "-C", root, *args])


def digest(data):
    return hashlib.sha256(data).hexdigest()


def stable(value):
    return digest(json.dumps(value, sort_keys=True).encode())


def uncategorized_call(client, tool, arguments):
    reply = client.client.call_tool(tool, arguments)
    data = reply.get("structuredContent")
    if data is None:
        data = json.loads(reply["content"][0]["text"])
    return not reply.get("isError", False), data


def check_inputs(server):
    with server.open("rb") as stream:
        assert hashlib.file_digest(stream, "sha256").hexdigest() == PROTOCOL["server_sha256"]
    assert not git(ROOT, "diff", "--name-only", PROTOCOL["server_source"], PROTOCOL["baseline"], "--",
                   "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    for path, oid in PROTOCOL["sources"].items():
        assert git(ROOT, "rev-parse", f"{PROTOCOL['baseline']}:{path}").decode().strip() == oid
        assert git(ROOT, "hash-object", str(ROOT / path)).decode().strip() == oid


def unchanged(reference, repo, before, catalog, state_before):
    assert reference.git_state(repo) == before
    assert catalog() == state_before


def select(client, reference, workspace, snapshot=False):
    key = "snapshot_id" if snapshot else "workspace_id"
    identifier = workspace[key]
    view = client.call("inspect_spg", {key: identifier})
    if snapshot:
        opened = client.call("open_workspace", {"snapshot_id": identifier})
        assert opened["base_snapshot"] == identifier and opened["revision"] == 0
        current = opened
    else:
        current = client.call("inspect_workspace", {key: identifier})
    entry = current["entry_point"]
    edges = view["call_graph"]["edges"]
    selected = [edge for edge in edges if edge["caller"] == entry]
    assert len(selected) == 1
    edge = selected[0]

    def body(function):
        kind = "snapshot" if snapshot else "workspace"
        uri = f"llmlang://{kind}/{identifier}/object/functions/{function}"
        return reference.prior.read_object(client, uri)["row"]["canonical_body"]

    return {
        "entry": entry, "version": current["version"], "edges": edges, "selected_edge": edge,
        "entry_body": body(entry), "provider_body": body(edge["callee"]), "exports": current["exports"],
    }


def publish_to_git(reference, repo, package_path, snapshot, selected):
    state = reference.tracked_package(repo, Path(package_path))

    def table(name):
        raw = git(repo, "show", f"HEAD:{reference.PACKAGE}/{name}.json")
        return json.loads(raw)

    package = table("package")
    functions = {row["implHash"]: row for row in table("functions")}
    interfaces = table("interfaces")
    bindings = table("bindings")
    assert package["snapshot_id"] == snapshot
    assert package["selection"]["entry_point"] == selected["entry"]
    for identifier, body in ((selected["entry"], selected["entry_body"]),
                             (selected["selected_edge"]["callee"], selected["provider_body"])):
        assert functions[identifier]["canonicalBody"] == body
    interface_names = {row["interfaceHash"]: row["name"] for row in interfaces}
    physical_exports = [{
        "name": interface_names[row["interfaceHash"]], "interface_hash": row["interfaceHash"],
        "impl_hash": row["implHash"], "arch": row["arch"], "os": row["os"],
    } for row in bindings]
    assert sorted(map(stable, physical_exports)) == sorted(map(stable, selected["exports"]))
    interfaces_by_id = {row["interfaceHash"]: row for row in interfaces}
    routes = {}
    for edge in selected["edges"]:
        caller, callee = edge["caller"], edge["callee"]
        contract = edge["required_contract_hash"]
        assert functions[caller]["providedContractHash"] == functions[callee]["providedContractHash"] == contract
        routes[caller] = {"edge": edge, "caller_body": functions[caller]["canonicalBody"],
                          "provider_body": functions[callee]["canonicalBody"]}
    for row in physical_exports:
        exposed = routes[row["impl_hash"]]["edge"]
        assert interfaces_by_id[row["interface_hash"]]["publicContractHash"] == exposed["required_contract_hash"]
    contracts = {row["edge"]["required_contract_hash"] for row in routes.values()}
    rules = [row for row in table("contract_rules") if row["contractHash"] in contracts]
    return {
        "head": state["head"], "tree": state["index_tree"], "files": state["files"],
        "snapshot": snapshot, "selected_entry": package["selection"]["entry_point"],
        "entry_body": functions[selected["entry"]]["canonicalBody"],
        "provider_body": functions[selected["selected_edge"]["callee"]]["canonicalBody"],
        "interfaces": interfaces, "bindings": bindings, "exact_routes": routes, "rules": rules,
    }


def scenario(reference, server, case, root, authored, base, base_ids, base_source, source_repo):
    prior = reference.prior
    state = root / "state"
    repo = root / "git"
    shutil.copytree(source_repo, repo)
    git_before = reference.git_state(repo)
    token = secrets.token_urlsafe(32)

    def catalog():
        return prior.read_catalog(state, "sqlite", "state")

    with prior.daemon(server, state, "sqlite", token) as (_, endpoint):
        with prior.client("bundled", endpoint, token) as client:
            imported = client.call("import_package", {"path": str(repo / reference.PACKAGE)})
            assert imported["snapshot_id"] == base["snapshot_id"]
            workspace = client.call("open_workspace", {"snapshot_id": base["snapshot_id"]})
            initial = select(client, reference, workspace)
            state_before = catalog()
            artifacts_before = prior.package_inventory(state / "packages")
            assert not artifacts_before
            assert current_id_set(state_before) == {base["snapshot_id"]}
            ops = reference.second_operations(
                base_ids, {"add": base_source["provider_content"], "main": base_source["caller_content"]})
            value = authored["candidate_a_provider"]["value"]
            ops[1]["rules"][0]["predicate"] = f"result == {value}"
            ops[2]["canonical_body"] = [["return", ["i64", value]]]
            performed = [key for key in ACTION_IDS if key != case]
            selected_ops = [op for key, op in zip(ACTION_IDS, ops, strict=True) if key in performed]
            request = reference.apply_request(workspace["workspace_id"], 0, "ordinary-caller-migration", selected_ops)
            applied, changed = uncategorized_call(client, "apply_change_set", request)
            result = {"operations": performed, "base": initial, "initial_catalog_sha256": stable(state_before),
                      "initial_exported_members": len(artifacts_before)}
            if not applied:
                unchanged(reference, repo, git_before, catalog, state_before)
                assert select(client, reference, workspace) == initial and prior.read_catalog(state, "sqlite", "pending") is None
                artifacts_after = prior.package_inventory(state / "packages")
                assert artifacts_after == artifacts_before
                return result | {"apply": {"code": changed["code"], "message": changed["message"],
                                           "catalog_sha256": stable(catalog()),
                                           "exported_members": len(artifacts_after)}}

            selected = select(client, reference, changed)
            assert changed["revision"] == 1 and changed["base_snapshot"] == base["snapshot_id"]
            assert reference.git_state(repo) == git_before
            stale = reference.stale_control(client, workspace, state)
            assert reference.git_state(repo) == git_before and prior.package_inventory(state / "packages") == artifacts_before
            verified = client.call("verify_workspace", reference.scope(changed))
            report = verified["report"]["report"]
            relevant_calls = report["calls"]
            expected = reference.report_edge(selected["selected_edge"])
            assert any(expected.items() <= row.items() for row in relevant_calls)
            staged = catalog()
            probe, publication = uncategorized_call(client, "commit_workspace", reference.scope(changed))
            result |= {"apply": {"revision": changed["revision"], "identities": changed["identities"]},
                       "selected": selected, "stale_code": stale["code"],
                       "verification": {"status": report["status"], "calls": relevant_calls,
                                        "report_ok": verified["report"]["ok"]}}
            assert reference.git_state(repo) == git_before

            if not probe:
                assert current_id_set(catalog()) == current_id_set(staged)
                assert prior.read_catalog(state, "sqlite", "pending") is None
                artifacts_after = prior.package_inventory(state / "packages")
                assert artifacts_after == artifacts_before
                return result | {"commit": {"code": publication["code"], "message": publication["message"],
                                             "catalog_before_sha256": stable(staged), "catalog_after_sha256": stable(catalog()),
                                             "exported_members": len(artifacts_after)}}

            snapshot = publication["snapshot_id"]
            assert snapshot != base["snapshot_id"] and current_id_set(catalog()) == {snapshot, base["snapshot_id"]}
            committed_report = catalog()["workspaces"][workspace["workspace_id"]]["reports"]["1"]
            status = committed_report["report"]["report"]["status"]
            assert committed_report["report"]["ok"] is True and status == report["status"]
            replayed = select(client, reference, publication, snapshot=True)
            assert replayed["entry"] == selected["entry"] and replayed["edges"] == selected["edges"]
            assert replayed["exports"] == selected["exports"]
            assert replayed["provider_body"] == selected["provider_body"] and replayed["entry_body"] == selected["entry_body"]
            output = publish_to_git(reference, repo, publication["package_path"], snapshot, selected)
            artifacts_after = prior.package_inventory(state / "packages")
            assert len(artifacts_after) == len(output["files"])
            assert output["head"] != git_before["head"] and git(repo, "rev-parse", "HEAD^").decode().strip() == git_before["head"]
            return result | {"commit": {"snapshot": snapshot, "status": status,
                                         "revision": publication["revision"],
                                         "exported_members": len(artifacts_after)}, "git": output}


def current_id_set(state):
    return set(state["snapshots"])


def experiment(reference, server, directory, number):
    prior = reference.prior
    authored = reference.BODIES[str(number)]
    source_repo = directory / "reference-git"
    source_repo.mkdir()
    reference.GIT(source_repo, "init", "-q", "-b", "fixture")
    reference.GIT(source_repo, "config", "core.autocrlf", "false")
    token = secrets.token_urlsafe(32)
    with prior.daemon(server, directory / "publisher", "sqlite", token) as (_, endpoint):
        with prior.client("bundled", endpoint, token) as client:
            initial = client.call("create_package", {"name": reference.PACKAGE, "language_version": "0.1.0.0.0"})
            value = authored["base_provider"]["value"]
            edited = reference.edit(client, initial, "base", reference.first_operations(value, value))
            base_ids = {role: edited["identities"][role] for role in ("main", "add", "contract")}
            proof = reference.verify(client, edited, reference.chosen_edge(base_ids))
            base = reference.publication(client, edited)
            base_source = reference.source(client, "snapshot", base["snapshot_id"], base_ids,
                                           authored["base_provider"]["canonicalBody"])
            base_git = reference.tracked_package(source_repo, Path(base["package_path"]))
    result = {}
    for label in SCENARIOS:
        with TemporaryDirectory(prefix=f"{label}-", dir=directory) as scratch:
            result[label] = scenario(reference, server, label, Path(scratch), authored, base,
                                     base_ids, base_source, source_repo)
    assert "snapshot" in result["complete"]["commit"]
    return {
        "fixture": number, "baseline": PROTOCOL["baseline"], "server_sha256": PROTOCOL["server_sha256"],
        "base": {"snapshot": base["snapshot_id"], "git_head": base_git["head"], "ids": base_ids,
                 "source": base_source, "verification_status": proof["status"]},
        "cases": result, "tools": {"python": platform.python_version(), "git": git(ROOT, "--version").decode().strip()},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--fixture", type=int, choices=PROTOCOL["two_body_cohorts"], required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    server = args.server.resolve()
    check_inputs(server)
    reference = SimpleNamespace(**runpy.run_path(str(HERE.parent / "ORDINARY-CALLER-REVISION-COMMIT-01" / "run.py")))
    with TemporaryDirectory(prefix="rt20-caller-omission-") as scratch:
        result = experiment(reference, server, Path(scratch), args.fixture)
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
