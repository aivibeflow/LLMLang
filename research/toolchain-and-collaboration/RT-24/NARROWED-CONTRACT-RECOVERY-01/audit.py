"""Independently reconstruct the shared Git, contract and recovery projections."""

import argparse
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import runpy

HERE = Path(__file__).resolve().parent
FIXTURE = json.loads((HERE / "fixture.json").read_bytes())
BASE = "cff071db40ba73fabcec20ce30dcfef644dc615f"
VERIFY_GIT = runpy.run_path(str(HERE.parent / "GIT-SPG-PUBLICATION-CUTS-01/audit.py"))["verify_git"]
PLAN = {
    "apply_change_set/stage state": (0, False, "absent", False),
    "apply_change_set/persist state": (1, False, "absent", False),
    "commit_workspace/write package tables": (1, False, "tables", False),
    "commit_workspace/write package metadata": (1, False, "metadata", False),
    "commit_workspace/write pending journal": (1, True, "metadata", False),
    "commit_workspace/publish package": (1, True, "final", False),
    "commit_workspace/persist state": (1, True, "final", True),
}
IMPORTS = {"import_package/stage state": False, "import_package/persist state": True}


def stopped_at(point, observation):
    assert observation["exit"] == -9
    assert observation["transport"] in {"RemoteDisconnected", "ConnectionResetError"}
    assert observation["trace"]["step"] == point and observation["trace"]["status"] == "passed"


def edge_tuple(edge):
    return tuple(edge[key] for key in ("caller_impl_hash", "callee_impl_hash", "required_contract_hash"))


def check_program(token, parent, version):
    files = VERIFY_GIT(token, parent)
    provider, caller = "payload/provider/", "payload/caller/"
    provider_meta, caller_meta = (files[prefix + "package.json"] for prefix in (provider, caller))
    assert provider_meta["name"] == FIXTURE["provider"] and caller_meta["name"] == FIXTURE["caller"]
    assert provider_meta["selection"]["version"] == caller_meta["selection"]["version"] == version
    assert files[caller + "manifest.json"]["dependencies"] == {FIXTURE["provider"]: version}
    provider_binding, = files[provider + "bindings.json"]
    caller_binding, = files[caller + "bindings.json"]

    def interface(prefix, binding):
        matches = [row for row in files[prefix + "interfaces.json"]
                   if row["interfaceHash"] == binding["interfaceHash"]]
        selected, = matches
        contract = selected["publicContractHash"]
        rules = {row["contractHash"]: row["predicate"]["expression"]
                 for row in files[prefix + "contract_rules.json"] if row["kind"] == "ensures"}
        return selected["interfaceHash"], contract, rules[contract]

    p_interface, required, p_rule = interface(provider, provider_binding)
    c_interface, provided, c_rule = interface(caller, caller_binding)
    assert p_rule == FIXTURE["oldPublic" if version == "1" else "newPublic"]
    assert c_rule == FIXTURE["oldCallerPublic" if version == "1" else "newPublic"]
    callee, = files[provider + "functions.json"]
    selected, = files[caller + "functions.json"]
    assert callee["canonicalBody"] == FIXTURE["providerBody"]["canonicalBody"]
    assert callee["implHash"] == provider_binding["implHash"]
    assert selected["providedContractHash"] == provided
    call = FIXTURE["callerBody"]["canonicalBody"].replace("{callee}", callee["implHash"]).replace(
        "{required}", required)
    assert selected["implHash"] == caller_binding["implHash"] and selected["canonicalBody"] == call
    edges = {(row["callerImplHash"], row["calleeImplHash"], row["callerRequiredContractHash"])
             for row in files[caller + "verification_obligations.json"]
             if row["kind"] == "call_compatibility"}
    selected_edge = selected["implHash"], callee["implHash"], required
    assert edges == {selected_edge}
    return {"edge": selected_edge, "caller_public": c_interface, "provider_public": p_interface,
            "provider_snapshot": provider_meta["snapshot_id"], "caller_snapshot": caller_meta["snapshot_id"],
            "caller_body": call}


def check_receipt(request, workspace, response):
    assert workspace["revision"] == request["expected_revision"] + 1
    receipt, = workspace["receipts"].values()
    payload = json.dumps([request["expected_revision"], request["operations"]], sort_keys=True,
                         ensure_ascii=False, separators=(",", ":")).encode()
    assert receipt["digest"] == sha256(payload).hexdigest()
    assert receipt["operations"] == request["operations"] and receipt["result"] == response


def classify(point, arm, parent, request, old, provider_target):
    revision, has_journal, visibility, state_saved = PLAN[point]
    before_view = parent
    assert arm["before"] == arm["git_at_stop"] == arm["resumed"]["git"] == arm["git_before_external_commit"] == before_view
    at_cut = arm["stopped"]
    stopped_at(point, at_cut)
    physical = at_cut["files"]
    assert bool(physical["staged"]) == (visibility in {"tables", "metadata"})
    assert bool(physical["final"]) == (visibility == "final")
    if physical["staged"]:
        assert ("package.json" in physical["staged"]) == (visibility == "metadata")
    catalog = at_cut["catalog"]
    assert bool(catalog["pending"]) == has_journal
    expected_scope = {"workspace_id": request["workspace_id"], "expected_revision": 1}
    assert arm["request"] == (request if point.startswith("apply_change_set/") else expected_scope)
    pending = catalog["pending"]
    before_workspace = catalog["workspace"]
    resumed = arm["resumed"]
    reopened = resumed["catalog"]["workspace"]
    assert resumed["catalog"]["pending"] is None and resumed["files"]["staged"] is None
    assert before_workspace["revision"] == reopened["revision"] == revision
    assert before_workspace["committed"] == (pending if state_saved else None)
    assert (pending in catalog["snapshots"]) == state_saved
    assert set(resumed["catalog"]["snapshots"]) == set(catalog["snapshots"]) | (
        {pending} if visibility == "final" else set())
    assert old["provider_snapshot"] in catalog["snapshots"] and old["caller_snapshot"] in catalog["snapshots"]
    assert provider_target in catalog["snapshots"]
    if revision:
        assert before_workspace["receipts"] == reopened["receipts"]
        check_receipt(request, reopened, arm["applied"])
    else:
        assert before_workspace["receipts"] == reopened["receipts"] == {}

    finished = visibility == "final"
    retry = arm["commit_retry"]
    if finished:
        assert reopened["committed"] == pending == arm["target"]
        assert retry["code"] == "Conflict" and "already committed" in retry["message"]
        assert resumed["files"]["final"] == physical["final"] == arm["recovered_inventory"]
    else:
        assert resumed["files"]["final"] is None and reopened["committed"] is None
        assert retry["snapshot_id"] == arm["target"]
    calls = arm["verified"]["calls"]
    assert arm["verified"]["status"] == "VERIFIED"
    call, = calls
    cold = arm["cold"]
    new = check_program(cold["git"], parent["commit"], "2")
    assert new["edge"] == edge_tuple(call)
    assert new["edge"][0] != old["edge"][0] and new["edge"][1] == old["edge"][1] and new["edge"][2] != old["edge"][2]
    assert new["caller_public"] != old["caller_public"] and new["provider_public"] != old["provider_public"]
    assert cold["provider"]["snapshot_id"] == new["provider_snapshot"] == provider_target
    assert cold["caller"]["snapshot_id"] == new["caller_snapshot"] == arm["target"]
    assert cold["caller"]["verification_status"] == "unchecked"
    spg, = cold["spg"]["call_graph"]["edges"]
    assert (spg["caller"], spg["callee"], spg["required_contract_hash"]) == new["edge"]
    assert cold["spg"]["tables"]["functions"][spg["caller"]]["canonicalBody"] == new["caller_body"]
    assert arm["recovered_inventory"] == {
        path.removeprefix("payload/caller/"): row["sha256"]
        for path, row in cold["git"]["files"].items() if path.startswith("payload/caller/")
    }
    return {"revision": revision, "pending_at_cut": pending, "published_at_cut": finished,
            "catalog_committed_at_cut": state_saved, "target": arm["target"], "child_git": cold["git"]["view"]["commit"],
            "apply_retry": ("exact stored receipt" if revision else "accepted revision one"),
            "commit_retry": "Conflict" if finished else "published"}, new


def analyze(ledger):
    assert ledger["baseline"] == BASE and ledger["seed"] == "37" and "failure" not in ledger
    assert set(ledger["native"]) == set(PLAN) and set(ledger["import"]) == set(IMPORTS)
    shared = ledger["history"]
    assert set(shared["tools"]["commit_workspace"]["properties"]) == {
        "workspace_id", "expected_revision", "run_process_cases"}
    assert set(shared["tools"]["import_package"]["properties"]) == {"path"}
    assert not any(name.startswith(("worktree", "repository", "mapping", "operation")) for name in shared["tools"])
    parent = shared["predecessor"]["view"]
    old = check_program(shared["predecessor"], None, "1")
    assert old["edge"] == edge_tuple(shared["old_edge"][0])
    assert old["caller_snapshot"] == shared["old_caller"]["snapshot_id"]
    assert old["provider_snapshot"] == shared["providers"]["1"]["publication"]["snapshot_id"]
    provider_target = shared["providers"]["2"]["publication"]["snapshot_id"]
    negative = ledger["controls"]
    assert negative["before"] == negative["after"] and negative["after"]["workspace"]["revision"] == 0
    assert negative["repin_only"] == {"code": "ValidationFailed", "message": "unresolved call contract"}
    assert negative["unsupported"]["code"] == "InvalidArguments"
    assert "expected_git_parent" in negative["unsupported"]["message"]

    native = {}
    common_edge, common_reply, new_provider_files = None, None, None
    for point, arm in ledger["native"].items():
        observation, new = classify(point, arm, parent, shared["request"], old, provider_target)
        provider_files = {path: data for path, data in arm["cold"]["git"]["files"].items()
                          if path.startswith("payload/provider/")}
        if common_edge is None:
            common_edge, common_reply, new_provider_files = new["edge"], arm["applied"], provider_files
        assert common_edge == new["edge"] and common_reply == arm["applied"] and new_provider_files == provider_files
        native[point] = observation
    nominated = ledger["native"][FIXTURE["commitArmForImportCuts"]]["cold"]
    assert nominated["crossed"]["provider"]["snapshot_id"] == old["provider_snapshot"]
    refused = nominated["crossed"]["refusal"]
    assert refused["code"] == "MissingDependency"
    assert FIXTURE["provider"] in refused["message"] and "2" in refused["message"]
    expected_git = nominated["git"]
    target = nominated["caller"]["snapshot_id"]

    imports = {}
    for point, present in IMPORTS.items():
        arm = ledger["import"][point]
        stopped_at(point, arm["stopped"])
        assert arm["request"]["path"].endswith("/repo/payload/caller")
        assert arm["git"] == expected_git and arm["git_after"] == expected_git["view"]
        assert arm["provider"]["snapshot_id"] == provider_target
        assert arm["stopped"]["catalog"] == arm["resumed"]
        assert arm["resumed"]["pending"] is None and arm["stopped"]["files"] == {"staged": None, "final": None}
        assert set(arm["resumed"]["snapshots"]) == {provider_target} | ({target} if present else set())
        assert set(arm["after"]["snapshots"]) == {target, provider_target}
        assert arm["imported"]["snapshot_id"] == target
        assert arm["imported"]["verification_status"] == "unchecked"
        if present:
            assert arm["lookup"] == nominated["spg"]
        else:
            assert arm["lookup"]["code"] == "MissingReference"
        imports[point] = {"target_present_at_restart": present, "identical_import_subject": target}

    return {"observed_cuts": len(native) + len(imports), "native": native, "import": imports,
            "common_parent": parent["commit"], "selected_import_child": expected_git["view"]["commit"],
            "old_edge": old["edge"], "new_edge": common_edge, "coordinated_cuts": 0,
            "repin_only": negative["repin_only"]["code"], "wrong_provider": refused,
            "missing_route": negative["unsupported"]["code"]}


def controls(ledger):
    def omit(data):
        del data["native"]["commit_workspace/write package tables"]

    def mutate(data):
        data["native"]["commit_workspace/publish package"]["stopped"]["catalog"]["workspace"]["committed"] = "x"

    def wrong_parent(data):
        data["import"]["import_package/persist state"]["git"]["view"]["commit"] = "0" * 40

    def wrong_snapshot(data):
        data["import"]["import_package/stage state"]["imported"]["snapshot_id"] = "0" * 64

    for edit in (omit, mutate, wrong_parent, wrong_snapshot):
        altered = deepcopy(ledger)
        edit(altered)
        try:
            analyze(altered)
        except AssertionError:
            continue
        raise AssertionError(f"Accepted altered evidence from {edit.__name__}")
    return 4


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    ledger = json.loads(gzip.decompress(args.raw.read_bytes()))
    result = analyze(ledger) | {"altered_evidence_refusals": controls(ledger)}
    print(json.dumps(result, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
