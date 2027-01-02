"""Run the exact mutation matrix through maintained caller and merge checks."""

from collections import Counter
from dataclasses import asdict, replace
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import sys

HERE = Path(__file__).resolve().parent
HISTORIES = HERE.parent / "COMMON-IDENTITY-HISTORIES-01"
GRAPH = HERE.parents[2] / "PROTOTYPES/DEPENDENCY-GRAPH-01"
sys.path.insert(0, str(GRAPH))
from src.candidate_validation import validate_candidate_call_site_decisions
from src.contract_model import FiniteBehaviorModel, check_finite_refinement
from src.impact_planning import CallSiteDecision, CallSiteDisposition, ImpactPlan
from src.semantic_dependency_index import FORMAT, SCHEMA_VERSION, publish_declaration
from src.semantic_graph import ContentStore, make_snapshot
from src.semantic_merge_core import merge_closed, pin_merge_input

ARCHIVE = runpy.run_path(str(HISTORIES / "run.py"))
ORACLE = json.loads((HERE / "oracle.json").read_text())
BASELINE = "2093c13d05c6b7728b8cc2cbdf0071aefbb1274f"
REPLACEMENTS = {
    "signature": "(U64)->Result<I64>",
    "body": "fetch-v2",
    "effect_order": "close,read",
    "ownership": "transfer-release",
    "public_contract": "goal-v2",
    "required_contract": "callee-v2",
    "repr": "portable-be-i64",
}


def mutation_inputs():
    frozen = json.loads((HISTORIES / "evidence.json").read_text())
    archived_source = sha256((HISTORIES / "run.py").read_bytes()).hexdigest()
    assert archived_source == frozen["script_sha256"]
    changes = frozen["semantic_field_changes"]
    assert changes == ARCHIVE["sensitivity"]() and len(changes) == 28
    assert set(ORACLE["profiles"]) == set(ARCHIVE["PROFILES"])
    assert set(ORACLE["fields"]) == set(REPLACEMENTS) == set(ARCHIVE["SEMANTIC"])
    return changes, archived_source


def finite_result(field):
    traces = {
        "-1": [("result:i64",)],
        "0": [("result:i64",)],
        "resource": [("read", "close", "release")],
    }
    actual = dict(traces)
    complete = True
    if field == "signature":
        del actual["-1"]
    elif field == "effect_order":
        actual["resource"] = [("close", "read", "release")]
    elif field == "ownership":
        actual["resource"] = [("read", "close", "transfer")]
    else:
        complete = False

    spec = FiniteBehaviorModel.create("contract", traces, traces)
    implementation = FiniteBehaviorModel.create("implementation", actual, actual, complete)
    result = check_finite_refinement(spec, implementation)
    expect = ORACLE["fields"][field]
    assert result.status == expect["finite_status"]
    if "witness" in expect:
        witness, = result.counterexamples
        recorded = asdict(witness)
        recorded["implementation_trace"] = (
            list(witness.implementation_trace) if witness.implementation_trace is not None else None
        )
        assert {key: recorded[key] for key in expect["witness"]} == expect["witness"]
    else:
        assert not result.counterexamples
    return asdict(result)


def lineage_results(base, changed, rival, scheme):
    split = (
        replace(changed, entity="split-left", slot="public/left"),
        replace(rival, entity="split-right", slot="public/right"),
    )
    recreated = replace(changed, entity="new-lifetime")
    cases = {
        "continuation": ((changed,), ((0, 0),)),
        "split": (split, ((0, 0), (0, 1))),
        "recreated_slot": ((recreated,), ()),
    }
    actual = {}
    for label, (rows, edges) in cases.items():
        matched = list(ARCHIVE["resolve"]((base,), rows, edges, 0)[scheme])
        assert matched == ORACLE["lineage"][scheme][label]
        actual[label] = {
            "candidate_indexes": matched,
            "destination_entities": [row.entity for row in rows],
            "destination_slots": [row.slot for row in rows],
            "destination_value_pins": [row.value_hash for row in rows],
            "explicit_lineage": [list(edge) for edge in edges],
            "transition": {
                "continuation": "eligible-for-compatibility-check",
                "split": "unresolved-successor",
                "recreated_slot": "lifetime-authority-required",
            }[label],
        }
    return actual


def publish(store, kind, name, content, **extra):
    return publish_declaration(store, {
        "format": FORMAT,
        "schema_version": SCHEMA_VERSION,
        "kind": kind,
        "declaration_id": name,
        "content": content,
        **extra,
    })


def provided(address):
    return [{"reference_id": "public", "relation": "provides_contract",
             "target_hash": address, "target_kind": "contract"}]


def calls(target, required, site):
    return [{"call_site_id": site, "targets": [{"target_id": "direct",
             "target_hash": target, "condition": None, "required_contract_hash": required}]}]


def materialize(profile, source, changed, rival, scheme, mutation):
    store = ContentStore()
    independent = publish(store, "contract", "existing-caller-need", {"context": profile})
    stale = publish(store, "contract", "different-caller-need", {"context": profile})
    outgoing_provider = publish(store, "contract", "outgoing-offer", {"context": profile})
    downstream = publish(store, "function", "outgoing-provider", {"body": "fixed"},
                         references=provided(outgoing_provider))
    inventory = {"existing-caller-need": independent, "different-caller-need": stale,
                 "outgoing-offer": outgoing_provider, "outgoing-provider": downstream}
    addresses = []
    for label, row in (("old", source), ("new", changed), ("rival", rival)):
        public = publish(store, "contract", "public", {
            "profile": profile, "text_id": row.state["public_contract"],
        })
        nested = publish(store, "contract", "outgoing-need", {
            "profile": profile, "text_id": row.state["required_contract"],
        })
        inventory[f"contract:{public}"] = public
        inventory[f"contract:{nested}"] = nested
        # Keep each frozen value projection separate from the reference-bearing SPG address.
        proof_pin = ARCHIVE["digest"]("rt24-fixture/proof-input/1", [profile, row.state])
        if label != "rival":
            assert proof_pin == mutation["exact_original" if label == "old" else "exact_new"]
        addresses.append(publish(store, "function", "callee", {
            "field_values": row.state, "profile": profile, "frozen_proof_input": proof_pin,
        }, references=provided(public), call_sites=calls(downstream, nested, "nested")))

    callers = [publish(store, "function", "caller", {"body": "fixed"}, references=provided(independent),
                       call_sites=calls(target, independent, "dispatch")) for target in addresses]
    selection_key = {
        "stable_entity": f"entity:{source.entity}",
        "explicit_lineage": f"lineage:{source.occurrence_hash}",
        "scoped_slot": f"slot:{source.slot}",
    }[scheme]
    return store, inventory, addresses, callers, independent, stale, selection_key


def check_merge(store, label, states, *, required_contract_diverged=False):
    inputs = [pin_merge_input(make_snapshot(selected), roots) for selected, roots in states]
    result = merge_closed(store, *inputs)
    assert result.input_pins == tuple(row.exact_pin for row in inputs)
    classification = "structural-candidate" if result.candidate else result.conflicts[0].kind
    expected = ORACLE["merge"][label]
    # Record the original oracle's coarse classification and the narrower
    # implementation behavior independently when the required Contract differs.
    if required_contract_diverged:
        assert label == "divergent_callee" and classification == "retarget"
        assert result.conflicts[0].details == ("nested/direct",)
    else:
        assert classification == expected, (label, result)
    assert not result.conflicts if result.candidate else len(result.conflicts) == 1
    return result, {
        "classification": classification,
        "preregistered_classification": expected,
        "matches_preregistered_classification": classification == expected,
        "input_pins": list(result.input_pins),
        "conflicts": [asdict(conflict) for conflict in result.conflicts],
        "resulting_pin": result.candidate.exact_pin if result.candidate else None,
    }


def structural_results(context, field):
    store, inventory, addresses, callers, required, _, key = context
    old, new, rival = addresses
    old_caller, new_caller, rival_caller = callers
    root = {"entry": "caller"}
    prior = inventory | {key: old}
    updated = inventory | {key: new}
    competing = inventory | {key: rival}
    added_caller = prior | {"caller": old_caller}
    retained = updated | {"retained-old-callee": old}
    results = {}
    accepted, results["retain_old"] = check_merge(store, "retain_old", (
        (prior, {}), (retained, {}), (added_caller, root),
    ))
    assert accepted.candidate.snapshot.mapping == retained | {"caller": old_caller}
    denied, results["drop_old"] = check_merge(store, "drop_old", (
        (prior, {}), (updated, {}), (added_caller, root),
    ))
    assert denied.conflicts[0].details == (f"unselected dependency {old}",)
    disjoint, results["divergent_callee"] = check_merge(store, "divergent_callee", (
        (prior, {}), (updated, {}), (competing, {}),
    ), required_contract_diverged=field == "required_contract")
    assert disjoint.conflicts[0].subject == key
    retained_targets = prior | {"candidate-callee": new, "rival-callee": rival}
    competing_callers, results["divergent_caller"] = check_merge(store, "divergent_caller", tuple(
        (retained_targets | {"caller": caller}, root)
        for caller in (old_caller, new_caller, rival_caller)
    ))
    assert competing_callers.conflicts[0].details == ("dispatch/direct",)
    assert required in inventory.values()
    return results


def caller_results(context):
    store, inventory, addresses, callers, required, stale, key = context
    old, new, _ = addresses
    old_caller, new_caller, _ = callers
    baseline = make_snapshot(inventory | {key: old, "caller": old_caller})
    retained = make_snapshot(inventory | {key: new, "retained-old-callee": old,
                                          "caller": old_caller})
    updated = make_snapshot(inventory | {key: new, "caller": new_caller})
    missing = make_snapshot(inventory | {key: new, "caller": old_caller})
    preserve = CallSiteDecision(
        caller_hash=old_caller, call_site_id="dispatch", target_id="direct",
        base_callee_hash=old, disposition=CallSiteDisposition.PRESERVE,
        selected_callee_hash=old, resulting_caller_hash=old_caller,
        rationale="Retain the already pinned old implementation and required Contract.",
        decision_evidence_id="fixture:old-pin-premise", required_contract_hash=required,
        compatibility_status="PROVEN",
    )
    unverified = replace(
        preserve, disposition=CallSiteDisposition.MIGRATE, selected_callee_hash=new,
        resulting_caller_hash=new_caller, rationale="Structural control only.",
        compatibility_status="UNKNOWN", decision_evidence_id=None,
    )
    unauthenticated = replace(unverified, compatibility_status="PROVEN",
                              decision_evidence_id="fixture:unauthenticated-label")
    unresolved = replace(unverified, disposition=CallSiteDisposition.UNRESOLVED)
    cases = {
        "retain_old": (retained, preserve),
        "old_removed": (missing, preserve),
        "pending_migration": (updated, unverified),
        "unauthenticated_proven_label": (updated, unauthenticated),
        "stale_required_contract": (updated, replace(unauthenticated, required_contract_hash=stale)),
        "ambiguous_successor": (updated, unresolved),
        "recreated_lifetime": (updated, unresolved),
        "preserve_to_different_hash": (updated, replace(unauthenticated,
                                                       disposition=CallSiteDisposition.PRESERVE)),
    }
    results = {}
    for name, (candidate, decision) in cases.items():
        plan = ImpactPlan(
            plan_id=f"fixture:{name}", baseline_root=baseline.root_hash, candidate_root=candidate.root_hash,
            policy_id="fixture:structural-validation", actions=(), audit_statuses=(),
            call_site_decisions=(decision,),
        )
        verdict = validate_candidate_call_site_decisions(store, baseline, candidate, plan)
        assert verdict.valid == ORACLE["caller"][name], (name, verdict)
        assert verdict.checked_decisions == 1
        results[name] = {
            "structural_valid": verdict.valid,
            "candidate_root": verdict.candidate_root,
            "errors": list(verdict.errors),
        }
    return {
        "baseline_root": baseline.root_hash,
        "old_caller": old_caller,
        "candidate_caller": new_caller,
        "old_callee": old,
        "candidate_callee": new,
        "required_contract": required,
        "stale_required_contract": stale,
        "decisions": results,
        "authorized_new_pin": False,
    }


def run():
    changes, archived_source = mutation_inputs()
    base = ARCHIVE["BASE"]
    records = []
    for row in changes:
        field = row["changed"]
        replacement = REPLACEMENTS[field]
        updated = replace(base, state=base.state | {field: replacement})
        rival = replace(base, state=base.state | {field: f"independent-rival:{replacement}"})
        finite = finite_result(field)
        for scheme in ORACLE["lineage"]:
            lineage = lineage_results(base, updated, rival, scheme)
            context = materialize(row["profile"], base, updated, rival, scheme, row)
            records.append({
                "mutation": row,
                "old_field": base.state[field],
                "new_field": replacement,
                "scheme": scheme,
                "semantic_class": ORACLE["fields"][field]["semantic_class"],
                "caller_obligation": ORACLE["fields"][field]["caller_obligation"],
                "profile_obligation": ORACLE["profiles"][row["profile"]],
                "finite": finite,
                "lineage": lineage,
                "merge": structural_results(context, field),
                "caller": caller_results(context),
            })
    assert len(records) == 84
    return {
        "baseline": BASELINE,
        "archived_run_sha256": archived_source,
        "python": platform.python_version(),
        "platform": f"{platform.system()} {platform.machine()}",
        "finite_mutations": Counter(finite_result(row["changed"])["status"] for row in changes),
        "records": records,
    }


if __name__ == "__main__":
    assert sys.flags.optimize == 0, "The research checks require assertions."
    print(json.dumps(run(), sort_keys=True, indent=2))
