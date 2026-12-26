"""Independently check the typed omission classifications and both Git selections."""

import argparse
from collections import Counter
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
POLICY = json.loads((HERE / "protocol.json").read_bytes())
BODIES = json.loads((HERE.parent / "ORDINARY-CALLER-REVISION-COMMIT-01" / "bodies.json").read_bytes())
ACTIONS = POLICY["action_order"]
MISSING = {
    "put_contract": "contract_v2",
    "put_function_provider": "add_v2",
    "put_function_caller": "main_v2",
    "put_interface": "public_v2",
}
PUBLISHED = {
    "complete": ("new", "new"),
    "bind": ("new", "old"),
    "set_entry_point": ("old", "new"),
}


def side(cohort, entry, labels):
    return next(role for role in labels if entry == cohort[role]["caller"])


def expected_caller(edge):
    return (BODIES["caller"]["canonicalBody"]
            .replace("{callee_impl_hash}", edge["callee"])
            .replace("{required_contract_hash}", edge["required_contract_hash"]))


def verify_archive(path):
    raw = json.loads(path.read_bytes())
    number = raw["fixture"]
    assert raw["baseline"] == POLICY["baseline"] and raw["server_sha256"] == POLICY["server_sha256"]
    old_body, new_body = [BODIES[str(number)][key]["canonicalBody"] for key in
                          ("base_provider", "candidate_a_provider")]
    cases = raw["cases"]
    assert set(cases) == {"complete", *ACTIONS}
    complete = cases["complete"]
    base = complete["base"]
    old, new = base["selected_edge"], complete["selected"]["selected_edge"]
    assert raw["base"]["source"]["edge"] == old and raw["base"]["verification_status"] == "VERIFIED"
    assert base["version"] == "1.0.0" and complete["selected"]["version"] == "2.0.0"
    assert all(old[key] != new[key] for key in ("caller", "callee", "required_contract_hash"))
    assert base["entry_body"] == expected_caller(old) and base["provider_body"] == old_body
    assert complete["selected"]["entry_body"] == expected_caller(new)
    assert complete["selected"]["provider_body"] == new_body
    edges = {"old": old, "new": new}
    bodies = {"old": old_body, "new": new_body}
    counts = Counter()
    clauses = {}
    snapshots = set()
    git_trees = set()
    for case, row in cases.items():
        counts["trials"] += 1
        if case != "complete":
            counts["single_omissions"] += 1
        assert row["operations"] == [key for key in ACTIONS if key != case]
        assert row["initial_exported_members"] == 0
        assert row["base"] == base
        if case in MISSING:
            rejection = row["apply"]
            assert rejection["code"] == "MissingReference" and MISSING[case] in rejection["message"]
            assert rejection["catalog_sha256"] == row["initial_catalog_sha256"] and "commit" not in row
            assert rejection["exported_members"] == row["initial_exported_members"]
            counts["atomic_apply_refusals"] += 1
            clauses[case] = {"apply": rejection["code"], "commit": None}
            continue

        assert row["apply"]["revision"] == 1 and row["stale_code"] == "StaleRevision"
        assert row["verification"]["report_ok"] and row["verification"]["status"] == "VERIFIED"
        counts.update({"verified_current_candidates": 1, "stale_commit_refusals": 1})
        selected = row["selected"]
        assert selected["edges"] == complete["selected"]["edges"]
        call_ids = {(item["caller_impl_hash"], item["callee_impl_hash"], item["required_contract_hash"])
                    for item in row["verification"]["calls"]}
        assert all((edge["caller"], edge["callee"], edge["required_contract_hash"]) in call_ids
                   for edge in edges.values())

        commit = row["commit"]
        if case == "set_version":
            assert selected["version"] == "1.0.0" and commit["code"] == "Conflict"
            assert commit["catalog_before_sha256"] == commit["catalog_after_sha256"] and "git" not in row
            assert commit["exported_members"] == row["initial_exported_members"]
            assert "binding version already identifies another snapshot" in commit["message"]
            counts["current_coordinate_refusals_after_verification"] += 1
            clauses[case] = {"apply": "accepted", "commit": commit["code"]}
            continue

        expected_entry, expected_export = PUBLISHED[case]
        assert commit["status"] == "VERIFIED" and commit["revision"] == 1
        assert selected["version"] == "2.0.0"
        entry = side(edges, selected["entry"], ("old", "new"))
        (binding,) = selected["exports"]
        exported = side(edges, binding["impl_hash"], ("old", "new"))
        assert (entry, exported) == (expected_entry, expected_export)
        assert selected["selected_edge"] == edges[entry]
        git = row["git"]
        snapshots.add(git["snapshot"])
        git_trees.add(git["tree"])
        assert git["snapshot"] == commit["snapshot"] and git["head"] != raw["base"]["git_head"]
        assert commit["exported_members"] == len(git["files"])
        assert git["selected_entry"] == edges[entry]["caller"] and git["provider_body"] == bodies[entry]
        assert git["entry_body"] == expected_caller(edges[entry])
        (physical_binding,) = git["bindings"]
        assert physical_binding["implHash"] == edges[exported]["caller"]
        assert physical_binding["interfaceHash"] == binding["interface_hash"]
        (interface,) = [item for item in git["interfaces"]
                        if item["interfaceHash"] == physical_binding["interfaceHash"]]
        assert interface["name"] == "main" and interface["publicContractHash"] == edges[exported]["required_contract_hash"]
        for role, edge in edges.items():
            route = git["exact_routes"][edge["caller"]]
            assert route == {"edge": edge, "caller_body": expected_caller(edge), "provider_body": bodies[role]}
            (rule,) = [item for item in git["rules"] if item["contractHash"] == edge["required_contract_hash"]]
            assert rule["kind"] == "ensures"
            assert rule["predicate"] == {"expression": f"result == {number + int(role == 'new')}"}
        assert {"bindings.json", "contract_rules.json", "functions.json", "interfaces.json", "package.json"} <= {
            Path(path).name for path in git["files"]
        }
        counts["actual_ordinary_publications"] += 1
        counts["checked_git_members"] += len(git["files"])
        if case != "complete":
            counts["published_omissions_with_distinct_selection"] += 1
        clauses[case] = {"apply": "accepted", "commit": "VERIFIED", "entry": entry, "public_export": exported}
    assert len(snapshots) == len(git_trees) == len(PUBLISHED)
    return number, counts, clauses


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archives", type=Path, nargs="*", default=sorted(HERE.glob("evidence-*.json")))
    args = parser.parse_args()
    counts = Counter()
    fixtures = {}
    decisions = []
    for path in args.archives:
        number, observations, clauses = verify_archive(path)
        assert str(number) not in fixtures
        fixtures[str(number)] = dict(observations)
        counts.update(observations)
        decisions.append(clauses)
    assert set(fixtures) == {"37", "91"} and decisions[0] == decisions[1]
    print(json.dumps({"counts": counts, "fixtures": fixtures, "paired_dispositions": decisions[0]},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
