"""Match the four scoped source profiles and observe same-input composition gaps."""

import argparse
from collections import defaultdict
from dataclasses import asdict
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
from itertools import product
import json
from pathlib import Path
import platform
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
SYN = Path("research/research-management/planning-and-synthesis")
PARSED = Path("research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01")
COMMON = Path("research/language-design/RT-03/COMMON-RESOURCE-PROFILES-01")
GATE = SYN / "PROFILE-PUBLICATION-AUDIT-01"
ROUTES = {"C1": "pure", "C2": "linear_owner", "C3": "actor", "C4": "handler"}
EFFECTS = {"request_cancel": "cancel", "update": "write", "settle": "settle"}


def pin(checkout):
    """Check exact source, fixture evidence, candidate vectors and existing scoped receipt files."""
    relative = [PARSED / name for name in ("run.py", "workload.py", "parser.py", "evidence.json")]
    relative += [COMMON / "check.py", GATE / "run.py",
                 SYN / "PARSED-PUBLICATION-01/evidence.json", SYN / "TWO-ORDER-ACTOR-PUBLICATION-01/protocol.json",
                 SYN / "TWO-ORDER-ACTOR-PUBLICATION-01/evidence.json",
                 SYN / "OWNED-EFFECT-ROLLBACK-01/evidence.json", SYN / "TYPED-CALLER-PUBLICATION-01/evidence.json",
                 Path("research/research-management/RESEARCH-OPTION-MATRIX-01.md")]
    fingerprints = {}
    for path in relative:
        archived = subprocess.check_output(["git", "-C", checkout, "show", f"{PROTOCOL['baseline']}:{path}"], timeout=20)
        assert archived == (checkout / path).read_bytes()
        fingerprints[str(path)] = sha256(archived).hexdigest()
    return fingerprints


def load(name, path):
    """Run the existing exact local fixture source under a study-specific name."""
    spec = spec_from_file_location(name, path)
    module = module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def cases(resource, gate, corpus):
    """Use the complete previously archived typed workload and exact subject identifiers."""
    rows = []
    for record in corpus["records"]:
        case = resource.REF["Input"](record["balance"], tuple(resource.REF["Job"](*job) for job in record["jobs"]),
                                     record["target"], frozenset(record["grants"]))
        case_id = gate.digest({key: val for key, val in record.items() if key != "ordered_trace_digests"})
        expected = {"".join(order): digest for order, digest in zip(corpus["orders"], record["ordered_trace_digests"],
                                                                   strict=True)}
        rows.append((case_id, case, record["depths"], expected))
    assert len(rows) == len({row[0] for row in rows}) == 768
    return rows


def observe(resource, program, static, case, order, depth, route, expected):
    """Compare independent source/trace expectations with actual exact typed view."""
    result, journal, delivery, settlement = resource.enact(program, case, tuple(order), depth, route)
    assert delivery == ([3, 2, 1, 0] if route == "actor" else [])
    resource.reference_control(case, tuple(order), result, journal, static["branches"], depth, settlement)
    base = resource.REF["encode_result"](result)
    assert resource.digest([base, journal]) == expected
    assert all(event[1] in case.permitted for event in result.trace if event[0] == "write")
    assert sorted(event[1] for event in result.trace if event[0] == "settle") == ["a", "b"]
    return [*base, journal, [asdict(entry) for entry in settlement]]


def missing_effect(resource, program, case, order, depth, omitted, original):
    """Observe actual called primitive prefixes and prior logical ownership on refusal."""
    expected_primitives = [entry[2] for entry in original[3] if entry[0] == "call" and entry[2] in resource.PRIMITIVES]
    instances = []
    base = resource.Owner

    class ObservedOwner(base):
        def __init__(self, observed_case):
            super().__init__(observed_case)
            self.dispatched = []
            instances.append(self)

        def dispatch(self, name, args):
            self.dispatched.append(name)
            return super().dispatch(name, args)

    controls = {}
    for profile in ("pure", "linear_owner", "actor", "handler"):
        instances.clear()
        try:
            with patch.object(resource, "Owner", ObservedOwner):
                result, journal, delivery, settlement = resource.enact(program, case, tuple(order), depth, profile, omitted)
        except ValueError as refusal:
            assert profile == "handler" and str(refusal) == f"unhandled effect: {omitted}"
            owner, = instances
            progress = owner.dispatched
            assert omitted not in progress and progress == expected_primitives[:expected_primitives.index(omitted)]
            prior_effects = [event[0] for event in owner.trace]
            assert prior_effects == [EFFECTS[name] for name in progress if name in EFFECTS]
            controls[profile] = {"disposition": "refused", "prior_dispatches": progress,
                                 "prior_effects": prior_effects, "outstanding": sorted(owner.outstanding)}
        else:
            assert profile != "handler" or omitted not in expected_primitives
            actual = [*resource.REF["encode_result"](result), journal, [asdict(value) for value in settlement]]
            assert actual == original
            if profile != "pure":
                owner, = instances
                assert owner.dispatched == expected_primitives
            assert delivery == ([3, 2, 1, 0] if profile == "actor" else [])
            controls[profile] = {"disposition": "identical"}
    return controls


def strata(items):
    """Select exactly one job pair in each existing balanced stratum."""
    grouped = defaultdict(list)
    for item in items:
        _, case, depth, _ = item
        grouped[(case.initial, case.target, "".join(sorted(case.permitted)), tuple(depth))].append(item)
    assert len(grouped) == 48 and {len(rows) for rows in grouped.values()} == {16}
    chosen = []
    for index, (stratum, available) in enumerate(sorted(grouped.items())):
        order = sorted(available, key=lambda row: tuple((job.delta, job.retain) for job in row[1].jobs))
        chosen.append((stratum, order[index % len(order)][0]))
    return dict((case_id, group) for group, case_id in chosen)


def publication(gate, root, entries, source):
    """Check authentic per-profile packets through the unchanged local catalog."""
    repo, database = root / "archive", root / "catalog.sqlite"
    repo.mkdir()
    gate.git(repo, "init", "-q", "--bare", "--object-format=sha1")
    all_rows = []
    with sqlite3.connect(database) as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone() == ("wal",)
        db.executescript(gate.SCHEMA)

        def current_rows():
            return (db.execute("SELECT subject,tree,generation FROM selections ORDER BY subject").fetchall(),
                    db.execute("SELECT subject,previous,tree,generation FROM history ORDER BY ordinal").fetchall())

        expected = {}
        for subject, views in entries.items():
            views = json.loads(gate.encode(views))
            envelopes = {route: gate.envelope(route, subject, observations, source, gate.PROVIDER)
                         for route, observations in views.items()}
            trees = {route: gate.archive(repo, record) for route, record in envelopes.items()}
            assert len(set(trees.values())) == 4
            assert all(gate.load(repo, trees[name]) == envelopes[name] for name in trees)
            for route in ROUTES:
                request = subject + "/" + route
                assert gate.publish(db, repo, request, envelopes[route], trees[route], 1, None) == "published"
                expected[request] = (trees[route], 1)
            matching = []
            frozen = current_rows()
            for recipient, donor in product(ROUTES, repeat=2):
                request = subject + "/" + recipient
                disposition = gate.publish(db, repo, request, envelopes[recipient], trees[donor], 1, trees[recipient])
                assert disposition == ("already-selected" if recipient == donor else "profile")
                assert current_rows() == frozen
                matching.append({"recipient": recipient, "donor": donor, "outcome": disposition,
                                 "same_full_schedule_views": views[recipient] == views[donor],
                                 "same_fixed_view": views[recipient][gate.FIXED] == views[donor][gate.FIXED]})
            all_rows.append({"subject": subject, "trees": trees, "actions": {r: e["action"] for r, e in envelopes.items()},
                             "matching": matching, "envelopes": envelopes})
        frozen = current_rows()
        db.execute("UPDATE policy SET generation=2, active=0 WHERE key='publish'")
        db.commit()
        for row in all_rows:
            subject = row["subject"]
            row["retired"] = {}
            for route, record in row.pop("envelopes").items():
                tree = row["trees"][route]
                outcome = gate.publish(db, repo, subject + "/" + route, record, tree, 1, tree)
                assert outcome == "authority" and current_rows() == frozen
                row["retired"][route] = outcome
    with sqlite3.connect(database) as reopened:
        rows = reopened.execute("SELECT subject,tree,generation FROM selections ORDER BY subject").fetchall()
        history = reopened.execute("SELECT subject,previous,tree,generation FROM history ORDER BY ordinal").fetchall()
        assert rows == [(subject, *result) for subject, result in sorted(expected.items())]
        assert len(history) == len(expected) and all(previous is None for _, previous, _, _ in history)
        assert reopened.execute("SELECT generation, active FROM policy").fetchone() == (2, 0)
    gate.git(repo, "fsck", "--no-progress", "--full")
    return {"packet_cases": all_rows, "retained_selection_rows": rows, "retained_history_rows": history}


def run(root, checkout):
    """Pin, execute and return the complete bounded per-case report."""
    pins = pin(checkout)
    sys.path.insert(0, str(checkout / PARSED))
    resource = load("same_workload_resource", checkout / PARSED / "run.py")
    gate = load("same_workload_gate", checkout / GATE / "run.py")
    prior = json.loads((checkout / SYN / "PARSED-PUBLICATION-01/evidence.json").read_bytes())
    corpus = json.loads((checkout / PARSED / "evidence.json").read_bytes())
    assert all(pins[path] == checksum for path, checksum in corpus["source_sha256"].items())
    source = (checkout / PARSED / "workload.py").read_text()
    program, static = resource.read(source)
    assert json.loads(gate.encode(static)) == corpus["static"]
    try:
        resource.read(source.replace("update(job)", "update(hops)"))
    except (ValueError, AssertionError) as refusal:
        typed_negative = type(refusal).__name__
    else:
        raise AssertionError("type-mismatched update admitted")
    items = cases(resource, gate, corpus)
    selected = strata(items)
    effects, views = {}, {}
    chosen = {}
    for subject, case, depths, expected in items:
        routed = {candidate: {order: observe(resource, program, static, case, order, depths, profile, expected[order])
                              for order in (expected if candidate == "C3" else (gate.FIXED,))}
                  for candidate, profile in ROUTES.items()}
        fixed = routed["C1"][gate.FIXED]
        assert all(route[gate.FIXED] == fixed for route in routed.values())
        views[subject] = {profile: gate.digest(observed) for profile, observed in routed.items()}
        effects[subject] = {kind: missing_effect(resource, program, case, gate.FIXED, depths, kind, fixed)
                            for kind in resource.PRIMITIVES}
        if subject in selected:
            chosen[subject] = routed
    return {"input_sha256": pins, "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
            "git": gate.resource.git("--version"), "subjects": list(views), "full_views_sha256": views,
            "fixed_order": gate.FIXED, "full_actor_roster": sorted(expected), "selected_strata": selected,
            "static_call_sites": len(static["calls"]), "typed_negative": typed_negative,
            "effect_controls": effects, "publication": publication(gate, root, chosen, gate.digest(prior["sources"]))}


def main():
    """Execute exact observer and local publication comparisons."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-aspect-composition-", dir=args.scratch) as scratch:
        results = run(Path(scratch), args.checkout.resolve())
    args.raw.write_text(json.dumps(results, sort_keys=True, separators=(",", ":")) + "\n")


if __name__ == "__main__":
    main()
