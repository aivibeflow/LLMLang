"""Join only independently checked current root IDs. No verdict or receipt writes."""
import argparse
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path

from check_selected_float_groups import lib
from compare_selected_float_groups import REPORTS, audit, dependency_closure, read


def contracts(tables, root, selected):
    functions = tables["functions"]
    public = {b["interfaceHash"]: tables["interfaces"][b["interfaceHash"]]
              for b in tables["bindings"].values() if b["implHash"] == root}
    assert len(public) == 2
    profiles = {}
    for impl in sorted(selected):
        contract = functions[impl]["providedContractHash"]
        rules = [r for r in tables["contract_rules"].values() if r["contractHash"] == contract]
        requires = [r["predicate"]["expression"] for r in rules if r["kind"] == "requires"]
        profiles[impl] = dict(provided=contract, requires=requires,
                              ensures=sum(r["kind"] == "ensures" for r in rules))
    return dict(public=public, providers=profiles)


def check_edges(root, profiles, obligations, checked, jobs):
    edges = {k: v for k, v in obligations.items() if v["kind"] == "call_compatibility"
             and v["callerImplHash"] == root}
    assert len(edges) == 4
    for key, edge in edges.items():
        callee = edge["calleeImplHash"]
        required = edge["callerRequiredContractHash"]
        assert required == profiles["providers"][callee]["provided"]
        if key in checked:
            assert any(j["kind"] == "call_refinement" and j["implementation_hash"] == callee
                       and j["caller_impl_hash"] == root and j["contract_hash"] == required for j in jobs)
            if profiles["providers"][callee]["requires"]:
                assert any(j["kind"] == "callee_precondition" and j["implementation_hash"] == root
                           and j["callee_impl_hash"] == callee and j["contract_hash"] == required for j in jobs)
    for j in jobs:
        if j["kind"] == "body_conformance":
            assert j["contract_hash"] == profiles["providers"][j["implementation_hash"]]["provided"]
        if j["kind"] == "public_refinement":
            assert j["contract_hash"] == profiles["public"][j["interface_hash"]]["publicContractHash"]


def controls(batch, validate, root, body_id):
    # Offline mutations only. Do not mutate a live graph or a receipt.
    refused = []
    for change in ("required", "precondition", "summary", "toolchain", "body_id", "body_contract"):
        bad = deepcopy(batch)
        rows = bad["rows"]
        body, = [j for j in rows if j["kind"] == "body_conformance" and j["implementation_hash"] == root]
        edge = next(j for j in rows if j["kind"] == "call_refinement" and j["caller_impl_hash"] == root)
        pre = next(j for j in rows if j["kind"] == "callee_precondition" and j["implementation_hash"] == root)
        if change == "required":
            edge["contract_hash"] = "0" * 64
        elif change == "precondition":
            pre["callee_impl_hash"] = "0" * 64
        elif change == "summary":
            callee = edge["implementation_hash"]
            body["direct_summaries"][callee] = body["summarized_bodies"][callee] = "0" * 64
        elif change == "toolchain":
            bad["runs"][0]["toolchainDigest"] = "0" * 64
        elif change == "body_id":
            run = next(r for r in bad["runs"] if r["obligationHash"] == body_id)
            run["obligationHash"] = "0" * 64
        else:
            body["contract_hash"] = "0" * 64
        try:
            validate(bad)
        except AssertionError:
            refused.append(change)
        else:
            raise AssertionError("accepted " + change)
    return refused


def metrics(batch):
    cache = batch["cache"]
    return dict(wall_s=batch["wall"], starts=cache["direct_z3_checks_started"],
                verdicts=cache["verdicts"], history=cache["verification_runs"], status=batch["status"])


def compare(directory, tables):
    prior = read(REPORTS / "implementation-080-selected-groups.json")
    iso = read(REPORTS / "implementation-080-modular-sqrt.json")
    inv = read(REPORTS / "implementation-080-extended-float.json")["inventory"]
    remaining = prior["still_open"]
    obligations = tables["verification_obligations"]
    assert set(tables["versions"]) == {lib.VERSION}
    assert len(remaining) == 10 and all(obligations[k] == v for k, v in remaining.items())
    assert len(obligations) == 388
    report = dict(version=lib.VERSION, toolchain=prior["toolchain"], roots={}, restart={},
                  isolated_toolchain=iso["history_toolchain"], isolated_version=iso["version"])
    added = set()
    for name in ("sqrt_f64", "sqrt_f80"):
        root = inv["bindings"][name][0]
        selected = dependency_closure(obligations, [root])
        assert len(selected) == 5
        profiles = contracts(tables, root, selected)
        ids = {k for k, v in remaining.items() if v["callerImplHash"] == root}
        assert len(ids) == 5
        result = report["roots"][name] = dict(implementation=root, profiles=profiles,
                                               obligations={k: obligations[k] for k in sorted(ids)})
        common = ids.copy()
        for store in ("file", "sqlite"):
            folder = directory / store / name
            assert read(folder / "obligations.json") == obligations
            phases = result[store] = {}
            attempts = [(folder, "")]
            stable = directory / "pinned" / store / name
            if stable.exists():
                assert read(stable / "tables.json") == tables
                attempts.append((stable, "pinned_"))
            for attempt, prefix in attempts:
                for label in ("cold", "resume", "finish"):
                    path = attempt / (label + ".json")
                    if label != "cold" and not path.exists():
                        continue
                    phase = prefix + label
                    batch = read(path)

                    def validate(attempt):
                        checked, _, pending, jobs = audit(
                            attempt, selected, obligations, inv["provided"], prior["toolchain"], cold=label == "cold")
                        check_edges(root, profiles, obligations, checked, jobs)
                        return checked, pending, jobs

                    checked, pending, jobs = validate(batch)
                    if not pending:
                        body_id, = [key for key in ids if obligations[key]["kind"] == "body_conformance"]
                        phases["offline_refusals"] = controls(batch, validate, root, body_id)
                        assert len(checked) == 11
                        assert {j["interface_hash"] for j in jobs if j["kind"] == "public_refinement"} == profiles["public"].keys()
                    phases[phase] = dict(**metrics(batch), checked=checked, pending=pending, jobs=jobs)
            common &= checked.keys()
            if store == "file":
                first = jobs
            elif common == ids:
                def endpoints(rows):
                    return [{k: v for k, v in row.items() if k != "reused"} for row in rows]
                assert endpoints(first) == endpoints(jobs)
        if name == "sqrt_f64":
            result["isolated_rows"] = [v for v in iso["obligations"] if v["callerImplHash"] == root]
            same = {v["obligationHash"] for v in result["isolated_rows"] if obligations.get(v["obligationHash"]) == v}
            assert same == {k for k in ids if obligations[k]["kind"] == "call_compatibility"}
            result["matching_isolated_checks"] = sum(j in iso["checks"] for j in first)
        result["added"] = sorted(common)
        added.update(common)
    for store in ("file", "sqlite"):
        phases = report["restart"][store] = {}
        for label in ("cold", "different", "restored"):
            batch = read(directory / store / "words" / (label + ".json"))
            selected = set(prior["groups"]["words"]["closure"])
            checked, _, pending, jobs = audit(batch, selected, obligations, inv["provided"], prior["toolchain"],
                                              cold=label != "restored")
            assert not pending and len(checked) == len(jobs) == 69
            assert batch["cache"]["verdicts"] == ({"hits": 80, "misses": 0} if label == "restored"
                                                   else {"hits": 0, "misses": 80})
            phases[label] = metrics(batch)
    report["remaining"] = {k: remaining[k] for k in sorted(remaining.keys() - added)}
    report["new_by_kind"] = Counter(remaining[k]["kind"] for k in added)
    report["independently_checked"] = len(obligations) - len(report["remaining"])
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("tables", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    args.output.write_text(json.dumps(compare(args.directory, read(args.tables)), sort_keys=True, indent=2) + "\n")
