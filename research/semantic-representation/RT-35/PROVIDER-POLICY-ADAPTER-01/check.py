"""Exercise candidate-consuming research clients through the ordinary Toolchain."""

import argparse
import importlib.util
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
RT = Path("research/semantic-representation/RT-35")
PRIOR = RT / "PROVIDER-REVISION-BINDING-01/check.py"
TARGET = tuple(PROTOCOL["target"])


def git(checkout, *args):
    return subprocess.check_output(["git", "-C", checkout, *args])


def load_inputs(checkout):
    """Reuse the pinned request fixture and load the maintained MCP client."""
    path = checkout / PRIOR
    assert path.read_bytes() == git(checkout, "show", f"{PROTOCOL['baseline']}:{PRIOR}")
    spec = importlib.util.spec_from_file_location("provider_fixture", path)
    fixture = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(fixture)
    fixture_inputs = (*fixture.BUILD_INPUTS, *fixture.TOOLS)
    assert not git(checkout, "diff", "--name-only", PROTOCOL["server_source"],
                   PROTOCOL["baseline"], "--", *fixture_inputs)
    assert not git(checkout, "diff", "--name-only", PROTOCOL["baseline"], "--", *fixture_inputs)
    sys.path.insert(0, str(checkout / fixture.TESTS))
    return fixture


def version(next_version, previous):
    return {"op": "set_version", "version": next_version, "expected_version": previous}


def constant(function):
    body = re.fullmatch(r"\{ return (\d+)i32; \}", function["canonicalBody"])
    assert body
    return int(body[1])


def observe(client, fixture, inspect, scope, interface, bound, expected_version):
    """Compute an exhaustive independent table oracle and check ordinary discovery."""
    result = client.call("inspect_spg", inspect)
    assert result["version"] == expected_version
    tables = result["tables"]
    public_contract = tables["interfaces"][interface]["publicContractHash"]
    rows = {}
    for row in tables["bindings"].values():
        assert row["interfaceHash"] == interface
        key = row["arch"], row["os"]
        assert key not in rows
        provider = tables["functions"][row["implHash"]]
        rows[key] = {"axes": key, "provider": row["implHash"], "value": constant(provider),
                     "contract": provider["providedContractHash"]}

    arch, os_name = TARGET
    tiers = [{(arch, os_name)}, {("", os_name), (arch, "")}, {("", "")}]
    candidates = [sorted(set(rows) & tier) for tier in tiers]
    maximal = next((keys for keys in candidates if keys), [])
    winners = [rows[key] for key in maximal]
    discovered = fixture.query(client, scope)
    selections = [(row["impl_hash"], row["contract_hash"], row["binding_version"]) for row in discovered]
    assert selections == ([(winners[0]["provider"], public_contract, expected_version)]
                          if len(winners) == 1 else [])
    disposition = "missing"
    if len(winners) == 1:
        disposition = "compatible" if winners[0]["value"] >= bound else "incompatible"
    elif winners:
        disposition = "ambiguous"
    return {"interface": interface, "public_contract": public_contract, "bound": bound,
            "rows": [rows[key] for key in sorted(rows)], "winners": winners,
            "status": disposition, "ordinary_discovery": discovered}


def candidate_only(cached, rows, minimum):
    """Use only cached candidate identity and its applicable current rows."""
    provider = cached["impl_hash"]
    eligible = any(
        row["provider"] == provider and row["value"] >= minimum
        and all(column in ("", required) for column, required in zip(row["axes"], TARGET))
        for row in rows
    )
    return provider if eligible else None


def refinement(release, selected_impl, public_contract):
    """Require the committed, verified obligation to join the exact choice and contract."""
    package = Path(release["package_path"])
    runs = json.loads((package / "verification_runs.json").read_text())
    verified = {row["obligationHash"] for row in runs if row["status"] == "VERIFIED"}
    obligations = json.loads((package / "verification_obligations.json").read_text())
    selected = sorted(row["obligationHash"] for row in obligations
                      if row["obligationHash"] in verified and row["kind"] == "public_refinement"
                      and row["callerImplHash"] == selected_impl
                      and row["publicContractHash"] == public_contract)
    assert selected
    return selected


def replay(client, editor, fixture):
    """Exercise the nine preregistered case-policy cells on two ordinary clients."""
    from mcp_e2e import apply_request, scope

    def apply(actor, workspace, name, ops, *, succeeds=True):
        return actor.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], name, ops), succeeds=succeeds)

    def open_draft(snapshot):
        return client.call("open_workspace", {"snapshot_id": snapshot["snapshot_id"]})

    def draft_view(workspace, interface, bound, version_name):
        return observe(client, fixture, {"workspace_id": workspace["workspace_id"]},
                       scope(workspace), interface, bound, version_name)

    def snapshot_view(snapshot, interface, bound, version_name):
        address = {"snapshot_id": snapshot["snapshot_id"]}
        return observe(client, fixture, address, address, interface, bound, version_name)

    def assert_revision(workspace):
        actual = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert actual["revision"] == workspace["revision"] and actual["state"] == "open"

    listing = {row["name"]: row for row in client.request("tools/list")["tools"]}
    assert {"apply_change_set", "find_functions_by_parameter_types", "commit_workspace"} <= listing.keys()
    operations = [version("1", None)]
    for label, provider in PROTOCOL["providers"].items():
        contract = label + "_contract"
        operations += [fixture.contract(contract, f"result == {provider['value']}"),
                       {"op": "put_function", "id": label, "signature": "() -> I32",
                        "canonical_body": provider["canonicalBody"],
                        "provided_contract": fixture.local(contract)}]
    operations += fixture.interface("api_old", 40, export=True)
    for label, axis in (("arch", fixture.AXIS[1]), ("fallback", fixture.AXIS[3])):
        operations.append(fixture.bind(fixture.local("api_old"), fixture.local(label), axis))
    initial = client.call("create_package", {"name": fixture.NAME, "language_version": "2.5.8.1.1"})
    initial = apply(client, initial, "initial", operations)
    old = initial["identities"]
    base_release = client.call("commit_workspace", scope(initial))
    base_view = snapshot_view(base_release, old["api_old"], 40, "1")
    cached, = base_view["ordinary_discovery"]
    assert cached["impl_hash"] == old["arch"]
    snapshots = {"1": base_release["snapshot_id"]}
    observations = []
    for name, case in PROTOCOL["cases"].items():
        for policy in PROTOCOL["policy_matrix"]:
            label = f"{name}-{policy}"
            stale_draft = open_draft(base_release)
            before, = fixture.query(client, scope(stale_draft))
            assert before == cached
            new = fixture.local("api_edited")
            edits = [version(label, "1"), *fixture.interface("api_edited", case["bound"], export=True),
                     fixture.bind(new, old["new_fallback"], fixture.AXIS[3], old["fallback"]),
                     fixture.bind(new, old["arch"], fixture.AXIS[1], old["arch"])]
            if case["add_linux_row"]:
                edits.append(fixture.bind(new, old["os"], fixture.AXIS[2]))
            changed = apply(editor, stale_draft, "second-client-contract-edit", edits)
            api = changed["identities"]["api_edited"]
            active = draft_view(changed, api, case["bound"], label)
            assert active["public_contract"] == changed["identities"]["api_edited_contract"]
            assert active["status"] == {"unique": "compatible", "tie": "ambiguous",
                                        "incompatible": "incompatible"}[name]
            stale = apply(client, stale_draft, "old-choice-old-revision", [
                fixture.bind(old["api_old"], cached["impl_hash"], TARGET),
            ], succeeds=False)
            assert stale["code"] == "StaleRevision"
            assert stale["message"] == f"current revision is {changed['revision']}"
            assert draft_view(changed, api, case["bound"], label) == active

            destination, interface, bound = changed, api, case["bound"]
            selected = None
            if policy == "retained-snapshot":
                selected = cached["impl_hash"]
                destination, interface, bound = open_draft(base_release), old["api_old"], 40
                label += "-new-version"
                destination = apply(client, destination, "new-retained-version", [version(label, "1")])
            elif policy == "candidate-only":
                selected = candidate_only(cached, active["rows"], case["bound"])
            elif active["status"] == "compatible":
                ready, = active["ordinary_discovery"]
                selected = ready["impl_hash"]

            entry = {"case": name, "policy": policy, "active_before": active,
                     "stale_authoring": stale, "observed_active_revisions": [
                         stale_draft["revision"], changed["revision"]], "selected": selected}
            if selected is None:
                assert_revision(changed)
                assert draft_view(changed, api, case["bound"], label) == active
                entry["result"] = "held"
            else:
                operation = fixture.bind(interface, selected, TARGET)
                authored = apply(client, destination, "policy-exact-bind", [operation])
                committed = client.call("commit_workspace", scope(authored))
                final = snapshot_view(committed, interface, bound, label)
                assert final["status"] == "compatible"
                assert final["winners"][0]["provider"] == selected and final["winners"][0]["axes"] == TARGET
                assert final["public_contract"] == (base_view["public_contract"] if policy == "retained-snapshot"
                                                    else active["public_contract"])
                if policy == "retained-snapshot":
                    assert draft_view(changed, api, case["bound"], f"{name}-{policy}") == active
                entry.update(result="published", action=operation, published=final,
                             publication_revision=authored["revision"],
                             verified_refinements=refinement(committed, selected, final["public_contract"]))
                snapshots[label] = committed["snapshot_id"]

            if name == "incompatible" and policy == "candidate-only":
                deliberately_staged = apply(client, changed, "deliberate-incompatible-control", [
                    fixture.bind(api, cached["impl_hash"], TARGET),
                ])
                rejection = client.call("commit_workspace", scope(deliberately_staged), succeeds=False)
                assert rejection["code"] == "VerificationFailed"
                failures = [row for row in rejection["verification"]["failures"]
                            if row["kind"] == "provider-guarantee"]
                assert failures and all(row["function"]["impl_hash"] == cached["impl_hash"]
                                        and row["contract"]["contract_hash"] == active["public_contract"]
                                        for row in failures)
                assert_revision(deliberately_staged)
                entry["deliberate_incompatible_authoring"] = {
                    "code": rejection["code"], "message": rejection["message"],
                    "failures": [{"implementation": row["function"]["impl_hash"],
                                  "contract": row["contract"]["contract_hash"],
                                  "evidence": row["evidence"]} for row in failures],
                }

            assert snapshot_view(base_release, old["api_old"], 40, "1") == base_view
            observations.append(entry)

    assert [(cell["case"], cell["policy"]) for cell in observations] == [
        (case, policy) for case in PROTOCOL["cases"] for policy in PROTOCOL["policy_matrix"]]
    assert len(set(snapshots.values())) == len(snapshots) == 7
    return {"tool_names": sorted(listing),
            "ordinary_input_schemas": {tool: listing[tool]["inputSchema"] for tool in (
                "apply_change_set", "find_functions_by_parameter_types", "commit_workspace")},
            "cached_discovery": cached, "original": base_view, "cells": observations}, snapshots


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for parameter in ("checkout", "server", "scratch"):
        parser.add_argument(parameter, type=lambda text: Path(text).resolve(strict=True))
    parser.add_argument("--snapshots", required=True, type=Path)
    args = parser.parse_args()
    fixture = load_inputs(args.checkout)
    assert fixture.sha(args.server) == PROTOCOL["server_sha256"]
    from mcp_e2e import server, shutdown_suite_daemons
    with tempfile.TemporaryDirectory(prefix="provider-policy-", dir=args.scratch) as directory:
        os.environ["TMPDIR"] = directory
        catalog = Path(directory) / "catalog"
        try:
            with server(args.server, catalog) as client, server(args.server, catalog) as editor:
                receipt, snapshots = replay(client, editor, fixture)
        finally:
            shutdown_suite_daemons()
    args.snapshots.write_text(json.dumps(snapshots, indent=2, sort_keys=True) + "\n")
    print(json.dumps({
        "baseline": PROTOCOL["baseline"], "server_source": PROTOCOL["server_source"],
        "server_sha256": fixture.sha(args.server), "platform": platform.machine(),
        "python": platform.python_version(), "verifiers": {name: fixture.sha(Path(os.environ[name]))
                                                           for name in ("BOOGIE", "Z3")},
        "source_tools": {name: fixture.sha(args.checkout / name) for name in (*fixture.TOOLS, str(PRIOR))},
        "protocol_sha256": fixture.sha(HERE / "protocol.json"), "checker_sha256": fixture.sha(HERE / "check.py"),
        **receipt,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
