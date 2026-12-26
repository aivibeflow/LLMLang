"""Independent counterexamples to ownership inference and checks of a proposed relation.

Nothing in the compiler imports this module. Arrays model a caller's tracked
slots, not kernel memory. A fresh epoch is above all previously issued epochs.
"""

from z3 import And, Array, Bool, If, IntSort, Ints, Not, Or, Solver, Store, sat, unsat


def cases(name, proof):
    """Use the actual selected raw premise. Keep the proposed transition separate."""
    assert name in ("dup", "dup3")
    premise = proof["providers"][0]
    assert premise["catalog_digest"] == "071720bd75682603180532986d6b461091e6d4dacec9c92f474b62e5635e5843"
    rule = premise["conditional_scalar"]["rule"]
    replace = name == "dup3"
    assert rule["syscall"] == name
    assert rule["effects"] == ["allocate_descriptor"] + (["may_close_descriptor"] if replace else [])
    domain = rule["outcome"]
    assert domain == dict(
        kind="value_range", meaning="file_descriptor", min_success=0, max_success=2147483647, can_fail=True
    )
    source, requested, raw, slot, last, flags, pos = Ints("source requested raw slot last flags pos")
    live = Array("token", IntSort(), IntSort())
    ofd = Array("description", IntSort(), IntSort())
    offset = Array("position", IntSort(), IntSort())
    success = And(raw >= domain["min_success"], raw <= domain["max_success"])
    failure = And(raw >= -4095, raw < 0)
    target = requested if replace else raw
    owned = And(source >= 0, source <= 2147483647, live[source] > 0, live[source] <= last)
    results = {}

    def check(label, formula, expected=unsat):
        solver = Solver()
        solver.set(timeout=5000)
        solver.add(formula)
        verdict = solver.check()
        assert verdict == expected, (name, label, verdict)
        results[label] = str(verdict)

    # Countermodels for the interval alone. No assertion that Linux takes these paths.
    check("range_permits_source_alias", And(owned, success, raw == source), sat)
    check("range_permits_occupied_slot", And(owned, success, live[raw] > 0, raw != source), sat)
    unspecified = Array("unconstrained_post", IntSort(), IntSort())
    check("range_does_not_frame_failure", And(owned, failure, unspecified[source] != live[source]), sat)
    if replace:
        check("range_does_not_require_destination", And(success, raw != requested), sat)

    # Candidate managed profile. Zero denotes an empty reserved slot.
    # The borrowed source, target reservation and stable descriptor table
    # must be supplied separately. No numeric comparison establishes them.
    authorized, loan = Bool("destination_authority"), Bool("conflicting_loan")
    allowed = And(
        owned,
        Or(success, failure),
        live[slot] >= 0,
        live[slot] <= last,
        (
            And(
                authorized,
                Not(loan),
                requested >= 0,
                requested <= 2147483647,
                requested != source,
                live[requested] >= 0,
                live[requested] <= last,
                live[requested] != live[source],
            )
            if replace
            else True
        ),
        Or(
            failure,
            And(
                raw != source,
                And(raw == requested, Or(flags == 0, flags == 0o2000000)) if replace else live[raw] == 0,
            ),
        ),
    )
    issued = last + 1
    after = If(success, Store(live, target, issued), live)
    descriptions = If(success, Store(ofd, target, ofd[source]), ofd)
    retired = And(success, live[target] > 0)
    check("reachable_failure", And(allowed, failure), sat)
    check("reachable_fresh_success", And(allowed, success, live[target] == 0), sat)
    check("fresh_generation", And(allowed, success, after[target] <= last))
    check(
        "frame",
        And(
            allowed,
            Or(failure, slot != target),
            Or(after[slot] != live[slot], descriptions[slot] != ofd[slot]),
        ),
    )
    check("source_retained", And(allowed, after[source] != live[source]))
    check("failure_does_not_retire", And(allowed, failure, retired))
    changed = Store(offset, descriptions[target], pos)
    check("shared_position_after_seek", And(allowed, success, changed[ofd[source]] != pos))
    check(
        "unrelated_position",
        And(
            allowed,
            success,
            ofd[slot] != ofd[source],
            slot != target,
            changed[ofd[slot]] != offset[ofd[slot]],
        ),
    )
    check("stale_cannot_close", And(allowed, success, after[target] == live[target]))
    closed = Store(after, target, 0)
    check("consuming_close_cannot_retry", And(allowed, success, closed[target] == issued))
    check("close_frame", And(allowed, success, slot != target, closed[slot] != live[slot]))
    # A release must match the current positive generation in this slot.
    stale_release = If(And(live[target] > 0, after[target] == live[target]), Store(after, target, 0), after)
    check("stale_release_preserves_successor", And(allowed, success, stale_release[target] != issued))
    if replace:
        check(
            "same_description_can_displace",
            And(allowed, retired, ofd[target] == ofd[source], live[target] != live[source]),
            sat,
        )
        check("old_generation_retired", And(allowed, success, live[target] > 0, Not(retired)))
        check("requires_replacement_authority", And(allowed, Not(authorized)))
        check("loan_blocks_replacement", And(allowed, loan))
    return results
