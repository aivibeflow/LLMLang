"""Join one exact two-order actor scope to the archived source and local publication gate."""

import argparse
from collections import Counter, defaultdict
from contextlib import closing
from dataclasses import asdict
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import platform
import sqlite3
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
NARROW = tuple(PROTOCOL["narrow_roster"])
COMMON = HERE.parent / "FIXED-ORDER-PARSED-COST-01/measure.py"


def load_common():
    """Reuse the exact preparation of archived source cases without timing a route."""
    specification = importlib.util.spec_from_file_location("two_order_input", COMMON)
    module = importlib.util.module_from_spec(specification)
    specification.loader.exec_module(module)
    return module


def checked_view(resource, program, static, corpus_item, order, route, archived):
    """Compare the full view with the independent trace checker and cached full digest."""
    subject, case, depth, _ = corpus_item
    observed, journal, remaining, settlements = resource.enact(program, case, tuple(order), depth, route)
    resource.reference_control(case, tuple(order), observed, journal, static["branches"], depth, settlements)
    assert remaining == ([3, 2, 1, 0] if route == "actor" else [])
    view = resource.REF["encode_result"](observed)
    assert archived[(subject, order)] == resource.digest([view, journal])
    return [*view, journal, [asdict(value) for value in settlements]]


def guarded_delivery(order, authorized, run):
    """Check a proposed finite delivery before entering the actor evaluator."""
    if order not in authorized:
        return None
    return run(order)


def settlement_view(view):
    """Extract exact dispositions and retained roles independently of balance."""
    return [view[2], view[-1]]


def audit_semantics(resource, gate, common, baseline):
    """Check the fixed profiles and narrowed actor for the entire archived typed workload."""
    program, static, items, _, _, corpus, _ = baseline
    archived = {(item[0], "".join(order)): digest for item, row in zip(items, corpus["records"], strict=True)
                for order, digest in zip(corpus["orders"], row["ordered_trace_digests"], strict=True)}
    orders = tuple("".join(order) for order in corpus["orders"])
    assert gate.FIXED in NARROW and len(orders) == 6 and len(set(NARROW)) == 2
    projections = {}
    view_counts = Counter()
    first_equal_scalar = None
    rejected = 0
    for item in items:
        subject = item[0]
        entries = []

        def run_actor(order):
            entries.append(order)
            return checked_view(resource, program, static, item, order, "actor", archived)

        narrowed = {}
        for order in orders:
            before = len(entries)
            observation = guarded_delivery(order, NARROW, run_actor)
            if order in NARROW:
                assert observation is not None and len(entries) == before + 1
                narrowed[order] = observation
            else:
                assert observation is None and len(entries) == before
                rejected += 1
        assert sorted(entries) == sorted(narrowed) == sorted(NARROW)
        for route in common.ROUTES.values():
            assert checked_view(resource, program, static, item, gate.FIXED, route, archived) == narrowed[gate.FIXED]
        first, second = [narrowed[key] for key in NARROW]
        assert first != second and first[1] != second[1]
        same_scalar = first[0] == second[0]
        same_settlement = settlement_view(first) == settlement_view(second)
        view_counts[(same_scalar, same_settlement)] += 1
        if same_scalar and first_equal_scalar is None:
            first_equal_scalar = {"subject": subject, "orders": list(NARROW),
                                  "balance": first[0], "complete_view_claims": narrowed}
        projections[subject] = narrowed
    text = (ROOT / PROTOCOL["source"]).read_text()
    invalid = text.replace("update(job)", "update(hops)")
    assert invalid != text
    try:
        resource.read(invalid)
    except (ValueError, AssertionError) as error:
        type_result = type(error).__name__
    else:
        raise AssertionError("ill-typed role operand passed the common parser")
    return projections, archived, orders, {
        "case_count": len(items), "fixed_profile_views": len(items) * len(common.ROUTES),
        "narrow_actor_checked_views": 2 * len(items), "actor_rejected_before_evaluation": rejected,
        "distinct_complete_actor_views_in_every_case": all(len({gate.digest(v) for v in data.values()}) == 2
                                                          for data in projections.values()),
        "equal_scalar_cases": sum(count for (same, _), count in view_counts.items() if same),
        "equal_settlement_cases": sum(count for (_, same), count in view_counts.items() if same),
        "equality_counts": {f"same scalar={a}, same settlement={b}": n for (a, b), n in sorted(view_counts.items())},
        "rejected_type_control": type_result, "first_equal_scalar_witness": first_equal_scalar,
        "all_narrow_view_digest": gate.digest(projections),
    }


def select_stratified(items):
    """Select one case per preregistered balance/target/grants/depth stratum."""
    groups = defaultdict(list)
    for item in items:
        _, case, depth, _ = item
        groups[(case.initial, case.target, "".join(sorted(case.permitted)), tuple(depth))].append(item)
    assert len(groups) == 48 and {len(group) for group in groups.values()} == {16}
    chosen = []
    for index, (stratum, candidates) in enumerate(sorted(groups.items())):
        ordered = sorted(candidates, key=lambda item: tuple((job.delta, job.retain) for job in item[1].jobs))
        chosen.append((stratum, ordered[index % len(ordered)]))
    assert len({tuple((job.delta, job.retain) for job in item[1].jobs) for _, item in chosen}) == 16
    return chosen


def catalog_case(gate, db, repo, source_id, subject, generation, narrow, full):
    """Check exact scopes against one synthetic local authority and its immutable receipts."""
    narrow, full = json.loads(gate.encode(narrow)), json.loads(gate.encode(full))

    def packet(views):
        return gate.envelope("C3", subject, views, source_id, gate.PROVIDER)

    def subset(roster):
        return {key: full[key] for key in roster}

    def digest_action(views):
        value = ["C3", subject, source_id, gate.PROVIDER, sorted(views)]
        return sha256(json.dumps(value, separators=(",", ":"), sort_keys=True).encode()).hexdigest()

    def scope_id(views):
        return gate.digest([subject, sorted(views)])

    def selection(id):
        return db.execute("SELECT tree,generation FROM selections WHERE subject=?", (id,)).fetchone()

    scopes = {"narrow": (scope_id(narrow), packet(narrow)), "full": (scope_id(full), packet(full))}
    assert scopes["narrow"][0] != scopes["full"][0]
    for name, views in (("narrow", narrow), ("full", full)):
        assert scopes[name][1]["action"] == digest_action(views)
    assert scopes["narrow"][1]["action"] != scopes["full"][1]["action"]

    roots = {key: gate.archive(repo, value) for key, (_, value) in scopes.items()}
    assert roots["narrow"] != roots["full"]
    swapped = dict(zip(NARROW, (narrow[key] for key in reversed(NARROW)), strict=True))
    ownership = json.loads(gate.encode(narrow))
    # Preserve balance, external effect trace and typed journal while changing one returned disposition.
    settlement = ownership[NARROW[0]][-1][0]
    settlement["disposition"] = "released" if settlement["disposition"] == "returned" else "returned"
    assert ownership[NARROW[0]][:-1] == narrow[NARROW[0]][:-1]
    assert ownership != narrow and swapped != narrow
    candidates = [
        ("select_narrow", "narrow", roots["narrow"], None),
        ("select_full", "full", roots["full"], None),
        *[(label, "narrow", gate.archive(repo, packet(subset(roster))), roots["narrow"])
          for label, roster in (
              ("one_for_narrow", PROTOCOL["roster_controls"]["omitted"]),
              ("extra_for_narrow", PROTOCOL["roster_controls"]["extra"]),
              ("replacement_for_narrow", PROTOCOL["roster_controls"]["replacement"]),
          )],
        ("narrow_for_full", "full", roots["narrow"], roots["full"]),
        ("full_for_narrow", "narrow", roots["full"], roots["narrow"]),
        ("swapped_order_views", "narrow", gate.archive(repo, packet(swapped)), roots["narrow"]),
        ("changed_settlement", "narrow", gate.archive(repo, packet(ownership)), roots["narrow"]),
    ]
    outcomes = {}
    for action, scope, tree, parent in candidates:
        id, expected = scopes[scope]
        before = selection(id)
        history_before = db.execute("SELECT count(*) FROM history WHERE subject=?", (id,)).fetchone()[0]
        status = gate.publish(db, repo, id, expected, tree, generation, parent)
        outcomes[action] = status
        assert status == PROTOCOL["expected_gate"][action]
        history_after = db.execute("SELECT count(*) FROM history WHERE subject=?", (id,)).fetchone()[0]
        if status == "published":
            assert before is None and selection(id) == (tree, generation) and history_after == history_before + 1
        else:
            assert selection(id) == before and history_after == history_before
    # Reissue only the two independently checked views through their own exact scope.
    full_selected = gate.load(repo, roots["full"])
    assert full_selected == scopes["full"][1]
    projected = packet({order: full_selected["schedules"][order] for order in NARROW})
    reissue = gate.archive(repo, projected)
    assert projected == scopes["narrow"][1] and reissue == roots["narrow"]
    id, expected = scopes["narrow"]
    action = "reissue_narrow_from_matching_full_bytes"
    outcomes[action] = gate.publish(db, repo, id, expected, reissue, generation, roots["narrow"])
    with db:
        db.execute("UPDATE policy SET generation=?,active=0", (generation + 1,))
    outcomes["retired_generation"] = gate.publish(db, repo, id, expected, reissue, generation, roots["narrow"])
    assert outcomes == PROTOCOL["expected_gate"]

    for key, (id, _) in scopes.items():
        assert db.execute("SELECT previous,tree,generation FROM history WHERE subject=?", (id,)).fetchall() == [
            (None, roots[key], generation)
        ]
    return outcomes, {"generation": generation, "root": roots, "selection_subject": {key: values[0] for key, values in scopes.items()},
                      "action": {key: values[1]["action"] for key, values in scopes.items()}}


def audit_catalog(resource, gate, root, prepared, projections, archived, orders):
    """Exercise both actual local publication scopes over the fixed 48-case cohort."""
    program, static, items, _, source_id, _, _ = prepared
    repo = root / "archive"
    repo.mkdir()
    gate.git(repo, "init", "-q", "--bare", "--object-format=sha1")
    chosen = select_stratified(items)
    counts = Counter()
    records = []
    with closing(sqlite3.connect(root / "selection.sqlite")) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone() == ("wal",)
        db.executescript(gate.SCHEMA)
        for index, (stratum, item) in enumerate(chosen):
            subject = item[0]
            generation = 2 * index + 1
            with db:
                db.execute("UPDATE policy SET generation=?,active=1", (generation,))
            full = {order: checked_view(resource, program, static, item, order, "actor", archived)
                    for order in orders}
            narrow = projections[subject]
            assert {order: full[order] for order in NARROW} == narrow
            recorded, exact = catalog_case(gate, db, repo, source_id, subject, generation, narrow, full)
            counts.update((scenario, status) for scenario, status in recorded.items())
            records.append({"stratum": stratum, "case": subject,
                            "jobs": [(job.delta, job.retain) for job in item[1].jobs], **exact})
    with closing(sqlite3.connect(root / "selection.sqlite")) as reopened:
        assert reopened.execute("SELECT count(*) FROM history").fetchone() == (2 * len(chosen),)
        selected = {id: (tree, generation) for id, tree, generation in
                    reopened.execute("SELECT subject,tree,generation FROM selections")}
        assert selected == {row["selection_subject"][scope]: (row["root"][scope], row["generation"])
                            for row in records for scope in ("narrow", "full")}
        assert reopened.execute("SELECT generation,active FROM policy").fetchone() == (2 * len(chosen), 0)
    gate.git(repo, "fsck", "--no-progress", "--full")
    return {"case_count": len(chosen), "live_full_scope_observations": len(orders) * len(chosen),
            "gate_calls": sum(counts.values()), "committed_history_rows": len(selected),
            "scenario_counts": {f"{scenario} / {status}": count for (scenario, status), count in sorted(counts.items())},
            "git_object_integrity_checked": True, "scopes_after_reopen": records}


def main():
    """Replay all typed cases, and run both local publication scopes on the pinned strata."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", default="/tmp", type=Path)
    options = parser.parse_args()
    assert platform.python_version() == "3.12.14"
    common = load_common()
    sys.path.insert(0, str(common.PARSED))
    resource = common.load("two_order_resource", common.PARSED / "run.py")
    gate = common.load("two_order_gate", common.GATE)
    baseline = common.prepare(resource, gate)
    projections, archived, orders, semantics = audit_semantics(resource, gate, common, baseline)
    with TemporaryDirectory(prefix="actor-order-publication-", dir=options.scratch) as scratch:
        catalog = audit_catalog(resource, gate, Path(scratch), baseline, projections, archived, orders)
    print(json.dumps({
        "source_revision": PROTOCOL["source_revision"], "registry_study_id": PROTOCOL["registry_study_id"],
        "narrow_roster": list(NARROW), "full_roster": orders, "semantics": semantics, "catalog": catalog,
        "scope_source_digests": baseline[3], "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
        "git": gate.resource.git("--version"),
        "protocol_sha256": sha256((HERE / "protocol.json").read_bytes()).hexdigest(),
        "reference_preparation_sha256": sha256(COMMON.read_bytes()).hexdigest(),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
