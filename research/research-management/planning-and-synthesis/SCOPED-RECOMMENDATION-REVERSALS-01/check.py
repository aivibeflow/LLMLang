"""Recompute scoped recommendation reversals from exact semantic and cost evidence."""

from collections import Counter
from decimal import Decimal, getcontext
from fractions import Fraction
from hashlib import sha256
import importlib.util
from itertools import combinations
import json
import math
from pathlib import Path
import re
from statistics import median
import subprocess
import sys


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
REVISION = PROTOCOL["source_revision"]
EXTRA_PINS = PROTOCOL["published_or_staged_receipt_blob_pins"]
ROUTES = PROTOCOL["workload"]["fixed_cost_routes"]
DEMANDS = PROTOCOL["workload"]["schedule_claims_requested"]
COST = "FIXED-ORDER-PARSED-COST-01"
ACTOR = "TWO-ORDER-ACTOR-PUBLICATION-01"
PARSED = "research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01"
TIE = Decimal(PROTOCOL["comparison"]["tie_ratio"])
LIMIT = Decimal(PROTOCOL["comparison"]["illustrative_missing_pairwise_limit"])
getcontext().prec = 54


def local(relative):
    """Resolve a synthesis study file relative to the repository."""
    return str((HERE.parent / relative).relative_to(ROOT))


def pinned(path, digests, *, used_as_code=False):
    """Read the selected immutable Git input and check any materialized counterpart."""
    extra = EXTRA_PINS.get(path)
    args = ("cat-file", "blob", extra["git_blob"]) if extra else ("show", f"{REVISION}:{path}")
    data = subprocess.check_output(["git", "-C", str(ROOT), *args])
    digest = sha256(data).hexdigest()
    if extra:
        assert digest == extra["sha256"]
    materialized = ROOT / path
    if used_as_code:
        assert materialized.read_bytes() == data, path
    digests[path] = digest
    return data


def encode(value):
    """Canonical JSON form for the checked fixture identity joins."""
    return json.dumps(value, separators=(",", ":"), sort_keys=True, ensure_ascii=False).encode()


def hash_json(value):
    """Return the fixture's independently computed JSON content digest."""
    return sha256(encode(value)).hexdigest()


def model_transition(row, order):
    """Compute balance, causal outcome and lease disposition without the archived evaluator."""
    balance = row["balance"]
    settlements = []
    for index, role in enumerate(order):
        if role == "x":
            continue
        delta, retain = row["jobs"]["ab".index(role)]
        if role == row["target"] and order.index("x") < index:
            reason = "cancelled"
        elif role not in row["grants"]:
            reason = "denied"
        elif balance + delta < 0:
            reason = "underflow"
        else:
            balance += delta
            reason = "committed"
        settlements.append((reason, "returned" if retain else "released"))
    return balance, settlements


def witness_replay(fixture, row, expected, digests):
    """Replay the first strong scalar/settlement discriminator with the real restricted evaluator."""
    module_path = local(f"{COST}/measure.py")
    pinned(module_path, digests, used_as_code=True)
    pinned(local(f"{COST}/protocol.json"), digests, used_as_code=True)
    for path, digest in fixture["source_sha256"].items():
        assert sha256(pinned(path, digests, used_as_code=True)).hexdigest() == digest
    specification = importlib.util.spec_from_file_location("reversal_profile_input", ROOT / module_path)
    preparation = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(preparation)
    sys.path.insert(0, str(preparation.PARSED))
    resource = preparation.load("reversal_resource", preparation.PARSED / "run.py")
    program, static = resource.read((preparation.PARSED / "workload.py").read_text())
    case = resource.REF["Input"](row["balance"], tuple(resource.REF["Job"](*job) for job in row["jobs"]),
                                row["target"], frozenset(row["grants"]))
    declared = DEMANDS["two_schedule_indexed"]
    views = {}
    for order, (balance, leases) in zip(declared, expected, strict=True):
        outcome, journal, pending, settlements = resource.enact(program, case, tuple(order), row["depths"], "actor")
        resource.reference_control(case, tuple(order), outcome, journal, static["branches"], row["depths"], settlements)
        digest = resource.digest([resource.REF["encode_result"](outcome), journal])
        assert pending == [3, 2, 1, 0]
        assert digest == row["ordered_trace_digests"][fixture["orders"].index(list(order))]
        assert (outcome.balance, [(v.outcome, v.disposition) for v in settlements]) == (balance, leases)
        views[order] = {"balance": balance, "settlements": leases, "trace": outcome.trace,
                        "retained_roles": sorted(outcome.retained), "typed_trace_digest": digest}
    return {"input": {key: value for key, value in row.items() if key != "ordered_trace_digests"}, "views": views}


def applicability(costs, actor, schedules, published, digests):
    """Check same-workload source pins and derive hard eligibility statuses without using cost."""
    scope = costs["common"]["scope"]
    assert scope["pins"] == actor["scope_source_digests"]
    assert scope["case_count"] == actor["semantics"]["case_count"] == schedules["case_count"] == published["cases"] == 768
    for path, digest in scope["pins"].items():
        assert sha256(pinned(path, digests)).hexdigest() == digest
    assert actor["narrow_roster"] == DEMANDS["two_schedule_indexed"]
    assert actor["full_roster"] == DEMANDS["full_schedule_indexed"] == ["".join(order) for order in schedules["orders"]]
    assert published["actor_full_and_scalar_distinctness"] == schedules["actor_shape"]
    assert actor["catalog"]["committed_history_rows"] == 96
    assert len(actor["catalog"]["scopes_after_reopen"]) == 48
    counts = actor["catalog"]["scenario_counts"]
    checks = {
        "select_narrow / published", "select_full / published", "narrow_for_full / schedule-coverage",
        "full_for_narrow / schedule-coverage", "replacement_for_narrow / schedule-coverage",
        "swapped_order_views / trace", "changed_settlement / trace", "retired_generation / authority",
        "reissue_narrow_from_matching_full_bytes / already-selected",
    }
    assert all(counts[key] == 48 for key in checks)
    source = hash_json(published["sources"])
    assert source == scope["source_id"]
    provider = sha256(b"reference provider and scope 1").hexdigest()
    actions = set()
    for record in actor["catalog"]["scopes_after_reopen"]:
        assert record["root"]["narrow"] != record["root"]["full"]
        for key, roster in (("narrow", actor["narrow_roster"]), ("full", actor["full_roster"])):
            action = hash_json(["C3", record["case"], source, provider, sorted(roster)])
            assert record["action"][key] == action
            assert record["selection_subject"][key] == hash_json([record["case"], sorted(roster)])
            actions.add(action)
    assert len(actions) == 96
    profiles = {route: ["axb"] for route in ROUTES}
    profiles.update({"C3-two": actor["narrow_roster"], "C3-full": actor["full_roster"]})
    eligibility = {demand: {
        "exact_roster_routes_at_tested_endpoint": [route for route, orders in profiles.items() if orders == required],
        "measured_cost_routes": [route for route in ROUTES if profiles[route] == required],
    } for demand, required in DEMANDS.items()}
    return {
        "typed_workload_case_count": scope["case_count"], "source_envelope_id": source,
        "direct_narrow_and_full_action_id_recomputations": len(actions),
        "observed_discriminating_gate_counts": {key: counts[key] for key in sorted(checks)},
        "demands": eligibility,
    }


def decimal(fraction):
    """Convert exact integer-ratio medians for high-precision logarithms."""
    return Decimal(fraction.numerator) / Decimal(fraction.denominator)


def text(value, places=10):
    """Serialize calculated decimal results to a fixed stable display precision."""
    return f"{value:.{places}f}"


def scores(ratios):
    """Return constant and slope of each log-cost score as CPU weight varies."""
    points = {}
    for route, (cpu, heap) in ratios.items():
        cpu_log, heap_log = decimal(cpu).ln(), decimal(heap).ln()
        points[route] = (-heap_log, heap_log - cpu_log)
    return points


def practical_leaders(points, weight):
    """Return all routes within prior practical tolerance of the best measured score."""
    values = {route: intercept + slope * weight for route, (intercept, slope) in points.items()}
    high = max(values.values())
    return [route for route in ROUTES if high - values[route] <= TIE.ln() + Decimal("1e-49")]


def segments(points):
    """Exhaust all analytic practical-tie transitions among the measured routes."""
    cuts = {Decimal(0), Decimal(1)}
    tolerance = TIE.ln()
    for a, b in combinations(ROUTES, 2):
        intercept = points[a][0] - points[b][0]
        slope = points[a][1] - points[b][1]
        if slope == 0:
            continue
        for threshold in (-tolerance, tolerance):
            weight = (threshold - intercept) / slope
            if 0 < weight < 1:
                cuts.add(weight)
    closed = sorted(cuts)
    result = []
    for a, b in zip(closed, closed[1:]):
        current = practical_leaders(points, (a + b) / 2)
        if result and current == result[-1]["leaders"] and practical_leaders(points, a) == current:
            result[-1]["finish"] = b
        else:
            result.append({"start": a, "finish": b, "leaders": current})
    return result


def geometric_leaders(ratios, weight):
    """Evaluate the same practical condition independently in geometric-ratio space."""
    weighted = {route: float(cpu) ** weight * float(heap) ** (1.0 - weight)
                for route, (cpu, heap) in ratios.items()}
    threshold = float(TIE) * min(weighted.values())
    return [route for route in ROUTES if weighted[route] <= threshold + 1e-13]


def compare_costs(costs, raw):
    """Derive continuous regimes and illustrative unknown-cost changes from raw paired samples."""
    seed = str(raw["hash_seed"])
    assert raw["scope"] == costs["common"]["scope"] and raw["pinned_cpu"] == costs["common"]["pinned_cpu"]
    output = {}
    for boundary in PROTOCOL["workload"]["measured_boundaries"]:
        clocks = [row["samples"] for row in raw["blocks"] if row["kind"] == "clock" and row["boundary"] == boundary]
        heaps = [row["samples"] for row in raw["blocks"] if row["kind"] == "heap" and row["boundary"] == boundary]
        assert len(clocks) == 12 and len(heaps) == 6 and all(set(row) == set(ROUTES) for row in clocks + heaps)
        ratios = {
            route: (
                median(Fraction(row[route]["cpu_ns"], row["C2"]["cpu_ns"]) for row in clocks),
                median(Fraction(row[route]["traced_peak_delta_bytes"], row["C2"]["traced_peak_delta_bytes"])
                       for row in heaps),
            ) for route in ROUTES
        }
        archived = costs["replays"][seed][boundary]
        for route, (cpu, heap) in ratios.items():
            for metric, ratio in (("paired_cpu_ratio", cpu), ("paired_peak_ratio", heap)):
                assert math.isclose(float(ratio), archived["routes"][route][metric]["median"], rel_tol=1e-15)
        points = scores(ratios)
        regimes = segments(points)
        for n in range(1001):
            weight = Decimal(n) / 1000
            leaders = geometric_leaders(ratios, n / 1000)
            assert leaders == practical_leaders(points, weight)
            within = [regime["leaders"] for regime in regimes if regime["start"] < weight < regime["finish"]]
            assert not within or within == [leaders]
        for w, previous in archived["sensitivity"].items():
            assert practical_leaders(points, Decimal(w)) == previous["measured_leaders_allowing_tie"]

        minimum_missing_weight = {}
        for checkpoint in PROTOCOL["comparison"]["minimum_missing_weight_checkpoints"]:
            w = Decimal(checkpoint)
            exact_scores = {route: intercept + slope * w for route, (intercept, slope) in points.items()}
            max_score = max(exact_scores.values())
            needed = {}
            for route, score in exact_scores.items():
                gap = max_score - score
                # Best permitted addition for the tested route and worst for a rival.
                mass = max(Decimal(0), (gap - TIE.ln()) / (gap + LIMIT.ln()))
                assert (1 - mass) * gap - mass * LIMIT.ln() <= TIE.ln() + Decimal("1e-49")
                if mass > 0:
                    lower = mass / 2
                    assert (1 - lower) * gap - lower * LIMIT.ln() > TIE.ln()
                needed[route] = text(mass)
            minimum_missing_weight[checkpoint] = needed

        break_even = {}
        for route in ROUTES:
            deltas = [Fraction(row[route]["cpu_ns"] - row["C2"]["cpu_ns"], 768) for row in clocks]
            break_even[route] = {
                "paired_CPU_delta_ns_per_case": {"min": text(decimal(min(deltas)), 3),
                                                 "median": text(decimal(median(deltas)), 3),
                                                 "max": text(decimal(max(deltas)), 3)},
                "additional_route_minus_C2_CPU_delta_for_median_parity_ns_per_case":
                    text(decimal(-median(deltas)), 3),
            }
        output[boundary] = {
            "ratios_exact": {route: {"cpu": str(cpu), "heap": str(heap)} for route, (cpu, heap) in ratios.items()},
            "practical_weight_intervals": [
                {"from": text(item["start"]), "through": text(item["finish"]), "interior_leaders": item["leaders"],
                 "leaders_at_right_endpoint": practical_leaders(points, item["finish"])}
                for item in regimes
            ],
            "required_illustrative_missing_weight": minimum_missing_weight,
            "additive_CPU_break_even": break_even, "independent_weight_checks": 1001,
        }
    return output


def main():
    """Verify exact inputs and emit the bounded recommendation discrimination ledger."""
    digests = {}
    plan = pinned("PLAN.md", digests).decode()
    original = pinned(local("ARCHITECTURE-RECOMMENDATIONS.md"), digests).decode()
    questions = {}
    for question, boundary in PROTOCOL["affected_LL_questions"].items():
        header, = re.findall(rf"^#### [0-9.]+ {question} — (.*)$", plan, re.MULTILINE)
        assert f"**{question}**" in original
        questions[question] = {"pinned_heading": header, "affected_boundary": boundary}
    cost = json.loads(pinned(local(f"{COST}/evidence.json"), digests))
    actor = json.loads(pinned(local(f"{ACTOR}/evidence.json"), digests))
    schedules = json.loads(pinned(local("SCHEDULE-SPECIFICATION-SPACE-01/evidence.json"), digests))
    published = json.loads(pinned(local("PARSED-PUBLICATION-01/evidence.json"), digests))
    scope = applicability(cost, actor, schedules, published, digests)

    fixture = json.loads(pinned(f"{PARSED}/evidence.json", digests))
    narrow = DEMANDS["two_schedule_indexed"]
    relations = Counter()
    same_disposition = 0
    witness = None
    for row in fixture["records"]:
        first, second = [model_transition(row, order) for order in narrow]
        same_balance, same_settlement = first[0] == second[0], first[1] == second[1]
        relations[(same_balance, same_settlement)] += 1
        if [disposition for _, disposition in first[1]] == [disposition for _, disposition in second[1]]:
            same_disposition += 1
        if witness is None and same_balance and not same_settlement:
            witness = witness_replay(fixture, row, (first, second), digests)
    assert witness is not None
    relations = {f"same scalar={a}, same settlement={b}": n for (a, b), n in sorted(relations.items())}
    assert relations == actor["semantics"]["equality_counts"]
    assert same_disposition == fixture["input_cases"] == scope["typed_workload_case_count"]

    comparison = {}
    for seed in PROTOCOL["workload"]["cost_replay_seeds"]:
        raw = json.loads(pinned(local(f"{COST}/raw-{seed}.json"), digests))
        assert raw["hash_seed"] == seed
        comparison[str(seed)] = compare_costs(cost, raw)

    print(json.dumps({
        "source_revision": REVISION, "registry_study": PROTOCOL["registry_study_id"], "affected_questions": questions,
        "checked_input_digests": digests, "scope_eligibility": scope, "scalar_vs_settlement_counts": relations,
        "same_return_or_release_disposition_cases": same_disposition,
        "smallest_retained_witness": witness, "fixed_route_cost": comparison,
        "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
