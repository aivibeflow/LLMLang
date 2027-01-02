"""Replay retained and explicitly authored provider rebinds using ordinary MCP."""

import argparse
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PRIOR = HERE.parent / "PROVIDER-REVISION-BINDING-01" / "check.py"
sys.path.insert(0, str(PRIOR.parent))
import check as fixture


def replay(client, editor):
    """Compare both rebind paths with SPG-derived target and contract observations."""
    from mcp_e2e import apply_request, scope

    def apply(actor, workspace, label, operations, *, succeeds=True):
        """Send the existing revision-anchored authoring request."""
        return actor.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], label, operations),
            succeeds=succeeds)

    def view(inspect, discover, version, bound, api):
        """Rank every matching target row and independently read its literal body."""
        program = client.call("inspect_spg", inspect)
        assert program["version"] == version
        tables = program["tables"]
        interface = identities[api]
        public = tables["interfaces"][interface]["publicContractHash"]
        assert public == identities[api + "_contract"]
        target_arch, target_os = fixture.TARGET
        rows = []
        for row in tables["bindings"].values():
            assert row["interfaceHash"] == interface
            arch, os_name = row["arch"], row["os"]
            if arch not in ("", target_arch) or os_name not in ("", target_os):
                continue
            actual = tables["functions"][row["implHash"]]
            body = re.fullmatch(r"\{ return (\d+)i32; \}", actual["canonicalBody"])
            assert body
            value = int(body[1])
            rows.append({"axes": [arch, os_name], "priority": int(bool(arch)) + int(bool(os_name)),
                         "impl": row["implHash"], "provided_contract": actual["providedContractHash"],
                         "value": value, "refines_public": value >= bound})
        assert rows and len({tuple(row["axes"]) for row in rows}) == len(rows)
        priority = max(row["priority"] for row in rows)
        winners = [row for row in rows if row["priority"] == priority]
        matches = fixture.query(client, discover)
        observed = [(row["impl_hash"], row["contract_hash"], row["binding_version"]) for row in matches]
        if len(winners) > 1:
            assert observed == []
            disposition = "ambiguous"
        else:
            winner, = winners
            assert observed == [(winner["impl"], public, version)]
            disposition = "compatible" if winner["refines_public"] else "incompatible"
        return {"version": version, "interface": interface, "public_contract": public,
                "lower_bound": bound, "ranked_table": sorted(rows, key=lambda row: row["axes"]),
                "highest_priority": sorted(row["impl"] for row in winners),
                "discoverable": [row[0] for row in observed], "disposition": disposition}

    def snapshot_view(snapshot, version, bound, api):
        """Read a published snapshot through both raw inspection and discovery."""
        address = {"snapshot_id": snapshot["snapshot_id"]}
        assert snapshot["version"] == version
        return view(address, address, version, bound, api)

    def draft_view(workspace, version, bound, api):
        """Read the exact workspace revision using the independent row oracle."""
        return view({"workspace_id": workspace["workspace_id"]}, scope(workspace), version, bound, api)

    def open_view(workspace):
        """Check that a refused operation left the revision open and unchanged."""
        actual = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert actual["revision"] == workspace["revision"] and actual["state"] == "open"

    def version(new, previous):
        """Construct the ordinary version compare-and-set operation."""
        return {"op": "set_version", "version": new, "expected_version": previous}

    workspace = client.call("create_package", {"name": fixture.NAME, "language_version": "2.5.8.1.1"})
    operations = [version("1", None)]
    for label, data in PROTOCOL["providers"].items():
        contract = label + "_contract"
        operations.extend([fixture.contract(contract, f"result == {data['value']}"),
                           {"op": "put_function", "id": label, "signature": "() -> I32",
                            "canonical_body": data["canonicalBody"],
                            "provided_contract": fixture.local(contract)}])
    operations.extend(fixture.interface("api_old", 40, export=True))
    operations.extend([fixture.bind(fixture.local("api_old"), fixture.local(label), axis)
                       for label, axis in (("fallback", fixture.AXIS[3]), ("arch", fixture.AXIS[1]))])
    first = apply(client, workspace, "initial", operations)
    identities = first["identities"]
    retained = client.call("commit_workspace", scope(first))
    old = snapshot_view(retained, "1", 40, "api_old")
    assert old["discoverable"] == [identities["arch"]]

    initial = editor.call("open_workspace", {"snapshot_id": retained["snapshot_id"]})
    new = fixture.local("api_new")
    changed = apply(editor, initial, "edit-current", [
        version("2", "1"), *fixture.interface("api_new", 42, export=True),
        fixture.bind(new, identities["new_fallback"], fixture.AXIS[3], identities["fallback"]),
        fixture.bind(new, identities["arch"], fixture.AXIS[1], identities["arch"]),
        fixture.bind(new, identities["os"], fixture.AXIS[2]),
    ])
    identities.update(changed["identities"])
    current = editor.call("commit_workspace", scope(changed))
    tie = snapshot_view(current, "2", 42, "api_new")
    assert tie["disposition"] == "ambiguous"
    assert set(tie["highest_priority"]) == {identities["arch"], identities["os"]}
    assert tie["discoverable"] == []

    retained_draft = client.call("open_workspace", {"snapshot_id": retained["snapshot_id"]})
    assert retained_draft["base_snapshot"] == retained["snapshot_id"]
    assert draft_view(retained_draft, "1", 40, "api_old") == old
    pending = apply(client, retained_draft, "replace-retained-row", [
        fixture.bind(identities["api_old"], identities["exact"], fixture.AXIS[1], identities["arch"]),
    ])
    retained_edit = draft_view(pending, "1", 40, "api_old")
    assert retained_edit["discoverable"] == [identities["exact"]]
    reused = client.call("commit_workspace", scope(pending), succeeds=False)
    assert reused["code"] == "Conflict"
    assert reused["message"] == "binding version already identifies another snapshot for this package"
    open_view(pending)
    assert draft_view(pending, "1", 40, "api_old") == retained_edit
    assert snapshot_view(retained, "1", 40, "api_old") == old
    assert snapshot_view(current, "2", 42, "api_new") == tie
    renamed = apply(client, pending, "new-retained-version", [version("retained-3", "1")])
    released_retained = client.call("commit_workspace", scope(renamed))
    separate = snapshot_view(released_retained, "retained-3", 40, "api_old")
    assert separate == {**retained_edit, "version": "retained-3"}

    candidate = old["discoverable"][0]
    prior_hits = [row for row in tie["ranked_table"] if row["impl"] == candidate]
    assert len(prior_hits) == 1 and prior_hits[0]["refines_public"]
    choice = PROTOCOL["authored_choice"]
    chosen = identities[choice["implementation_label"]]
    target = choice["arch"], choice["os"]
    assert target == fixture.TARGET and chosen == candidate
    active = client.call("open_workspace", {"snapshot_id": current["snapshot_id"]})
    assert active["base_snapshot"] == current["snapshot_id"]
    refreshed = apply(editor, active, "new-active-version", [version("active-3", "2")])
    at_choice = draft_view(refreshed, "active-3", 42, "api_new")
    assert at_choice == {**tie, "version": "active-3"}
    assert not any(tuple(row["axes"]) == target for row in at_choice["ranked_table"])
    action = fixture.bind(identities["api_new"], chosen, target, choice["expected_implementation"])
    stale = apply(client, active, "stale-authored-choice", [action], succeeds=False)
    assert stale["code"] == "StaleRevision"
    assert stale["message"] == f"current revision is {refreshed['revision']}"
    wrong_row = apply(client, refreshed, "wrong-row-expectation", [
        {**action, "expected_implementation": chosen},
    ], succeeds=False)
    assert wrong_row["code"] == "Conflict" and wrong_row["message"] == (
        f'export binding: expected Some("{chosen}"), found None'
    ), wrong_row
    open_view(refreshed)
    assert draft_view(refreshed, "active-3", 42, "api_new") == at_choice
    authored = apply(client, refreshed, "explicit-exact-choice", [action])
    selected = draft_view(authored, "active-3", 42, "api_new")
    assert selected["discoverable"] == [chosen] and selected["disposition"] == "compatible"
    best, = [row for row in selected["ranked_table"] if tuple(row["axes"]) == target]
    assert (best["value"], best["impl"]) == (42, chosen)
    released_active = client.call("commit_workspace", scope(authored))
    assert snapshot_view(released_active, "active-3", 42, "api_new") == selected
    assert snapshot_view(retained, "1", 40, "api_old") == old
    assert snapshot_view(current, "2", 42, "api_new") == tie
    assert snapshot_view(released_retained, "retained-3", 40, "api_old") == separate

    all_releases = [retained, current, released_retained, released_active]
    published = {item["version"]: item["snapshot_id"] for item in all_releases}
    assert len(set(published.values())) == 4
    obligations = {}
    for item, selected_view in ((released_retained, separate), (released_active, selected)):
        package = Path(item["package_path"])
        runs = json.loads((package / "verification_runs.json").read_text())
        verified = {row["obligationHash"] for row in runs if row["status"] == "VERIFIED"}
        rules = json.loads((package / "verification_obligations.json").read_text())
        refined = [row for row in rules if row["obligationHash"] in verified
                   and row["kind"] == "public_refinement"
                   and row["callerImplHash"] in selected_view["discoverable"]
                   and row["publicContractHash"] == selected_view["public_contract"]]
        assert refined, (item["version"], rules, runs)
        obligations[item["version"]] = sorted(refined, key=lambda row: row["obligationHash"])
    return {
        "scope": {"retained_draft_base": "1", "active_draft_base": "2",
                  "retained_revisions": [retained_draft["revision"], pending["revision"], renamed["revision"]],
                  "active_revisions": [active["revision"], refreshed["revision"], authored["revision"]]},
        "old_snapshot": old, "exhaustive_live_tie": tie, "retained_publication_refusal": reused,
        "retained_separate_publication": separate, "advisory_candidate": prior_hits[0],
        "explicit_author_action": action, "stale_authored_choice": stale,
        "wrong_exact_row_expectation": wrong_row, "active_exact_publication": selected,
        "verified_publication_obligations": obligations, "unchanged_snapshots_reread": ["1", "2"],
    }, published


def main():
    """Pin the executable, server and tool source, then archive the replay."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "scratch"):
        parser.add_argument(name, type=lambda text: Path(text).resolve(strict=True))
    parser.add_argument("--snapshot-identities", type=Path, required=True)
    args = parser.parse_args()
    assert fixture.sha(args.server) == PROTOCOL["server_sha256"]
    baseline = PROTOCOL["baseline"]
    source_inputs = fixture.BUILD_INPUTS + fixture.TOOLS
    git = ["git", "-C", args.checkout]
    assert not subprocess.check_output([*git, "diff", "--name-only", PROTOCOL["server_source"],
                                        baseline, "--", *source_inputs])
    assert not subprocess.check_output([*git, "diff", "--name-only", baseline, "--", *source_inputs])
    prior = str(PRIOR.relative_to(HERE.parents[3]))
    assert PRIOR.read_bytes() == subprocess.check_output([*git, "show", f"{baseline}:{prior}"])
    sys.path.insert(0, str(args.checkout / fixture.TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    try:
        with TemporaryDirectory(prefix="provider-authored-", dir=args.scratch) as directory:
            catalog = Path(directory) / "catalog"
            with server(args.server, catalog) as client, server(args.server, catalog) as editor:
                result, snapshots = replay(client, editor)
    finally:
        shutdown_suite_daemons()
    args.snapshot_identities.write_text(json.dumps(snapshots, sort_keys=True, indent=2) + "\n")
    print(json.dumps({"baseline": baseline, "protocol_sha256": fixture.sha(HERE / "protocol.json"),
                      "checker_sha256": fixture.sha(Path(__file__)), "prior_checker_sha256": fixture.sha(PRIOR),
                      "server_sha256": fixture.sha(args.server), "source_tools": {
                          path: fixture.sha(args.checkout / path) for path in fixture.TOOLS},
                      "verifiers": {name: fixture.sha(Path(os.environ[name])) for name in ("BOOGIE", "Z3")},
                      "python": platform.python_version(), "result": result}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
