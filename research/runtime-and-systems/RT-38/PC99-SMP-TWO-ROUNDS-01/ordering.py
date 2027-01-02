"""Enumerate conditional two-round barrier schedules independently of Bochs."""

from itertools import permutations


def traces(stale=False):
    """Run both arrivals and sender return from an explicit per-round state."""
    outputs = set()
    initial = (0, 0, 0, 0, ())
    pending = [initial]
    while pending:
        round_id, arrived, sense, saved, path = pending.pop()
        for cpu in (0, 1):
            bit = 1 << cpu
            if arrived & bit:
                continue
            fresh = arrived | bit
            pending.append((round_id, fresh, sense + (fresh == 3), saved, path + ((round_id, cpu),)))
        if arrived & 1 and sense != saved:
            step = path + ((round_id, "return"),)
            if round_id == 0:
                assert arrived == 3
                pending.append((1, 0, sense, saved if stale else sense, step))
            else:
                outputs.add(step)
    return outputs


def projected(stale=False):
    """Independently list all full phase orders and the stale guard's early cut."""
    full_rounds = []
    for phase in (0, 1):
        full_rounds.append([tuple((phase, cpu) for cpu in order) + ((phase, "return"),)
                            for order in permutations((0, 1))])
    second = full_rounds[1]
    if stale:
        second += [((1, 0), (1, "return"))]
    return {first + last for first in full_rounds[0] for last in second}


def evidence():
    """Verify finite projection agreement and produce the premature-return witness."""
    checked = {}
    for label, stale in (("current-snapshot", False), ("stale-second-snapshot", True)):
        seen = traces(stale)
        assert seen == projected(stale)
        early = sorted((path for path in seen if (1, 1) not in path), key=repr)
        assert len(seen) == (6 if stale else 4)
        assert len(early) == (2 if stale else 0)
        checked[label] = {"trace_count": len(seen), "early_second_returns": len(early),
                          "first_early_witness": list(early[0]) if early else None}
    return checked
