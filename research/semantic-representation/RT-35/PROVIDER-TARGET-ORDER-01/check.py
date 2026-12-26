"""Compare ordinary revision-bound discovery with a direct four-target row oracle."""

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
PREVIOUS = HERE.parent / "PROVIDER-REVISION-BINDING-01"
sys.path.insert(0, str(PREVIOUS))
import check as fixture


def compare_targets(client, inspect, address, limit, prior=None):
    """Rank actual SPG rows by ADR-036 tiers and compare the public MCP results."""
    package = client.call("inspect_spg", inspect)
    tables = package["tables"]
    rows = []
    public_keys = {row["interfaceHash"] for row in tables["bindings"].values()}
    assert len(public_keys) == 1
    public, = public_keys
    contract = tables["interfaces"][public]["publicContractHash"]
    version = package["version"]
    for row in tables["bindings"].values():
        function = tables["functions"][row["implHash"]]
        value = re.fullmatch(r"\{ return ([0-9]+)i32; \}", function["canonicalBody"])
        assert value
        rows.append({"arch": row["arch"], "os": row["os"], "impl": row["implHash"],
                     "value": int(value[1]), "provided": function["providedContractHash"]})
    rows.sort(key=lambda row: (row["arch"], row["os"]))
    assert len({(row["arch"], row["os"]) for row in rows}) == len(rows)
    results = []
    for index, name in enumerate(PROTOCOL["targets"]):
        os_name, arch = name.split("-")
        ordered = [[row for row in rows if (row["arch"], row["os"]) in tier] for tier in (
            {(arch, os_name)}, {(arch, ""), ("", os_name)}, {("", "")},
        )]
        selected = next((tier for tier in ordered if tier), [])
        assert selected
        observed = client.call("find_functions_by_parameter_types",
                               {"scope": address, "parameters": [], "target": name})
        returned = [row for row in observed["matches"]
                    if row.get("interface_name") == fixture.QUALIFIED]
        diagnosis = "ambiguous" if len(selected) > 1 else (
            "compatible" if selected[0]["value"] >= limit else "incompatible")
        expected = [] if diagnosis == "ambiguous" else [
            (selected[0]["impl"], contract, version)]
        actual = [(row["impl_hash"], row["contract_hash"], row["binding_version"])
                  for row in returned]
        assert actual == expected, (name, actual, expected)
        old = None if prior is None else prior[index]["selected"][0]["impl"]
        cached = [row for tier in ordered for row in tier
                  if row["impl"] == old and row["value"] >= limit]
        results.append({"target": name, "version": version, "contract": contract,
                        "rows": rows, "lower_bound": limit, "selected": selected,
                        "status": diagnosis, "observed": actual, "candidate_only": cached,
                        "candidate_only_agrees": None if prior is None else
                        bool(len(selected) == 1 and cached == selected)})
    return results


def history(client, writer, order):
    """Apply edits in both serialized orders and retry the obsolete request."""
    from mcp_e2e import apply_request, scope

    def apply(actor, workspace, label, operations, succeeds=True):
        """Submit one normal revision-anchored authoring request."""
        return actor.call("apply_change_set", apply_request(
            workspace["workspace_id"], workspace["revision"], label, operations),
            succeeds=succeeds)

    def active(workspace, limit, prior=None):
        """Compare the four discovery results at one exact draft revision."""
        return compare_targets(client, {"workspace_id": workspace["workspace_id"]},
                               scope(workspace), limit, prior)

    workspace = client.call("create_package", {"name": fixture.NAME,
                                               "language_version": "2.5.8.1.1"})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        *(op for label, value in fixture.VALUES.items() for op in fixture.provider(label, value)),
        *fixture.interface("api_old", 40, export=True),
        fixture.bind(fixture.local("api_old"), fixture.local("fallback"), fixture.AXIS[3]),
        fixture.bind(fixture.local("api_old"), fixture.local("arch"), fixture.AXIS[1]),
    ]
    authored = apply(client, workspace, "initial", operations)
    ids = authored["identities"]
    retained = client.call("commit_workspace", scope(authored))
    initial = client.call("open_workspace", {"snapshot_id": retained["snapshot_id"]})
    before = active(initial, 40)
    assert [row["selected"][0]["value"] for row in before] == [42, 41, 42, 41]

    def edit(previous_exact):
        """Tighten the contract and materialize all revised interface rows."""
        new = fixture.local("api_new")
        operations = [
            {"op": "set_version", "version": "2", "expected_version": "1"},
            *fixture.interface("api_new", 42, export=True),
            fixture.bind(new, ids["new_fallback"], fixture.AXIS[3], ids["fallback"]),
            fixture.bind(new, ids["arch"], fixture.AXIS[1], ids["arch"]),
            fixture.bind(new, ids["os"], fixture.AXIS[2]),
        ]
        if previous_exact:
            operations.append(fixture.bind(new, ids["exact"], fixture.AXIS[0], ids["exact"]))
        return operations

    early_bind = [fixture.bind(ids["api_old"], ids["exact"], fixture.AXIS[0])]
    if order == "edit-first":
        first = apply(writer, initial, "edit-first", edit(False))
        first_limit = 42
        obsolete_actor, obsolete_label, obsolete_operations = client, "old-binding", early_bind
        second_operations = [fixture.bind(first["identities"]["api_new"], ids["exact"], fixture.AXIS[0])]
        second_actor = client
    else:
        first = apply(client, initial, "bind-first", early_bind)
        first_limit = 40
        obsolete_actor, obsolete_label, obsolete_operations = writer, "old-edit", edit(False)
        second_operations = edit(True)
        second_actor = writer

    after_first = active(first, first_limit, before)
    if order == "edit-first":
        assert after_first[0]["status"] == "ambiguous"
    else:
        assert after_first[0]["selected"][0]["value"] == 44
    refused_change = apply(obsolete_actor, initial, obsolete_label, obsolete_operations, succeeds=False)
    refused_queries = [client.call("find_functions_by_parameter_types",
                       {"scope": scope(initial), "parameters": [], "target": target}, succeeds=False)
                       for target in PROTOCOL["targets"]]
    assert refused_change["code"] == "StaleRevision"
    assert all(result["code"] == "StaleRevision" and
               result["message"] == f"current revision is {first['revision']}"
               for result in refused_queries)
    assert active(first, first_limit, before) == after_first
    second = apply(second_actor, first, "refresh", second_operations)
    after_refresh = active(second, 42, before)
    assert [row["selected"][0]["value"] for row in after_refresh] == [44, 43, 42, 46]
    assert all(row["status"] == "compatible" for row in after_refresh)

    new = client.call("commit_workspace", scope(second))
    addresses = [{"snapshot_id": item["snapshot_id"]} for item in (retained, new)]
    old_view = compare_targets(client, addresses[0], addresses[0], 40)
    new_view = compare_targets(client, addresses[1], addresses[1], 42, before)
    assert old_view == before and new_view == after_refresh
    return {"schedule": order, "revisions": [initial["revision"], first["revision"], second["revision"]],
            "initial": before, "first_change": after_first, "refreshed_change": after_refresh,
            "retained_snapshot": old_view, "current_snapshot": new_view,
            "stale_change": refused_change, "stale_queries": refused_queries,
            "repeat_after_refusal_equal": True}


def main():
    """Verify the exact inputs, run both histories, and retain observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "scratch"):
        parser.add_argument(name, type=lambda text: Path(text).resolve(strict=True))
    args = parser.parse_args()
    paths = fixture.BUILD_INPUTS + fixture.TOOLS
    content = {name: fixture.sha(args.checkout / name) for name in paths
               if (args.checkout / name).is_file()}
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only",
                                       PROTOCOL["server_source"], PROTOCOL["baseline"],
                                       "--", *fixture.BUILD_INPUTS])
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only",
                                       PROTOCOL["baseline"], "--", *paths])
    assert fixture.sha(args.server) == PROTOCOL["server_sha256"]
    prior = PREVIOUS / "check.py"
    anchor = str(prior.relative_to(HERE.parents[3]))
    assert prior.read_bytes() == subprocess.check_output(
        ["git", "-C", args.checkout, "show", PROTOCOL["baseline"] + ":" + anchor])
    sys.path.insert(0, str(args.checkout / fixture.TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    results = []
    for order in PROTOCOL["schedules"]:
        try:
            with TemporaryDirectory(prefix="provider-order-", dir=args.scratch) as directory:
                catalog = Path(directory) / "catalog"
                with server(args.server, catalog) as client, server(args.server, catalog) as writer:
                    results.append(history(client, writer, order))
        finally:
            shutdown_suite_daemons()

    print(json.dumps({"baseline": PROTOCOL["baseline"], "protocol": fixture.sha(HERE / "protocol.json"),
                      "checker": fixture.sha(Path(__file__)), "fixture": fixture.sha(prior),
                      "tool_sources": content, "python": platform.python_version(),
                      "server": fixture.sha(args.server), "verifiers":
                      {name: fixture.sha(Path(os.environ[name])) for name in ("BOOGIE", "Z3")},
                      "results": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
