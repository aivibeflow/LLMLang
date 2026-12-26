"""Independent local obligations on the selected entry and destruction projection."""
from copy import deepcopy

import z3

from completion_protocol_checks import digest, solve


def reservation_error(model):
    cases = model["reserve"]
    assert len(cases) == 32
    live, bound, last = z3.Ints("live bound last")
    same_task, same_worker, inactive = z3.Bools("same_task same_worker inactive")
    maximum = 2**64 - 1
    flags = [live >= bound, same_task, same_worker, inactive, last == maximum]
    mask = sum(z3.If(flag, 1 << index, 0) for index, flag in enumerate(flags))
    conflict = z3.Or(same_task, same_worker, live >= bound)
    expected = z3.If(conflict, "unavailable", z3.If(inactive, "unknown_group",
                     z3.If(last == maximum, "exhausted", "insert")))
    return z3.And(live >= 0, bound > 0, bound < 2**32, live <= bound,
                  last >= 0, last <= maximum,
                  z3.Or(*[z3.And(mask == i, value != expected) for i, value in enumerate(cases)]))


def ownership_checks():
    # Issued IDs dominate all still-live IDs in a non-resetting policy.
    # Inductive step for a selected, eligible index and a fresh epoch.
    last, prior, epoch, lane, cap, n, index = z3.Ints("last prior epoch lane cap n index")
    ready = z3.Array("ready", z3.IntSort(), z3.IntSort())
    grants = z3.Array("grants", z3.IntSort(), z3.IntSort())
    task, grant = ready[index], last + 1
    after = z3.Store(grants, grant, task)
    maximum = 2**64 - 1
    premises = z3.And(0 <= prior, prior <= last, last < maximum, 0 <= epoch, epoch < maximum,
                      0 <= lane, lane < cap, cap <= maximum, 0 <= index, index < n, n <= maximum)
    solve(z3.And(premises, z3.Or(after[grant] != task, grant <= prior, grant > maximum,
                               after[prior] != grants[prior], epoch + 1 <= epoch,
                               epoch + 1 > maximum, lane + 1 > cap)), z3.unsat)
    solve(z3.And(premises, ready[0] != task), z3.sat)
    solve(z3.And(epoch == maximum, epoch + 1 > maximum), z3.sat)

    # Induction on the unprocessed prefix of distinct initialized keys.
    # The step removes exactly its final live key. A panic is an event
    # after take and cannot cause another take of the same key.
    k, i, size = z3.Ints("remaining position initialized")
    alive = z3.Lambda(i, z3.And(i >= 0, i < k))
    after = z3.Store(alive, k - 1, False)
    solve(z3.And(0 < k, k <= size, 0 <= i, i < size,
                 z3.Or(z3.Not(alive[k-1]), after[i] != (i < k-1))), z3.unsat)
    solve(z3.And(k == 0, alive[i]), z3.unsat)
    solve(z3.And(k > 1, i == 0, z3.Store(alive, 0, False)[i] != (i < k-1)), z3.sat)


def check_entry(protocol):
    model = protocol["model"]["entry"]
    assert model == protocol["syntax"]["entry"]
    assert digest(model["methods"]) == "2ff4f56701e71d1df6bd8461b998ed65a9e4424a72f62b7db3ab4aa10e29a9f0"
    assert model["attach"] and model["steps"] == [
        "take_frame", "clear", "sample", "restore", "take_context", "store", "hook", "settle"]
    assert model["locals"] == dict(reverse=True, no_borrows=True, seal_once=True, drop_once=True, resume=True)
    solve(reservation_error(model), z3.unsat)
    for flag in range(5):
        mutant = deepcopy(model)
        mutant["reserve"][1 << flag] = "insert"
        solve(reservation_error(mutant), z3.sat)
    ownership_checks()


if __name__ == "__main__":
    from deferred_checks import native_probe

    native_probe("entry_drop.rs", "probe_entry")
