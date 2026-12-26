"""Independent ordering and ownership oracle for the queue-scope receipt."""
from itertools import permutations

import z3

from completion_protocol_checks import solve


def check_synchronization(protocol):
    model = protocol["model"]["synchronization"]
    assert model["profile"] == "llmlang.queue-scope/v1"
    assert model["regions"] == protocol["syntax"]["synchronization"]
    assert model["regions"]["wrappers"] == "4a42c0a76c8dd17d4bffca18d132aab1da2f7c66f3041912b72d49a3da1420bc"
    assert all(model["regions"][k] is True for k in ("register", "cancel", "next", "publish", "driver"))
    expected = set()
    for events in ("pdtu", "prdtu"):
        for order in permutations(events):
            if "".join(e for e in order if e in "prd") != events[:-2] or order.index("u") < order.index("t"):
                continue
            if "r" in events and order.index("p") > order.index("t"):
                continue
            expected.add(tuple(dict(p="poll", r="poll", d="detach", t="publish", u="deliver")[e] for e in order))
    rows = set()
    for trace in model["traces"]:
        order = tuple(row[0] for row in trace)
        expected.remove(order)
        terminal, wake, detach = map(order.index, ("publish", "deliver", "detach"))
        polls = [i for i, e in enumerate(order) if e == "poll"]
        for i, (_, *observed) in enumerate(trace):
            own = [0] * 5
            for k, start in enumerate(polls):
                if start > i:
                    continue
                end = polls[k+1] if k+1 < len(polls) else detach
                if terminal < start:
                    own[4] |= 1 << k
                    owner = 2
                elif terminal <= i and terminal < end:
                    owner = 3 if wake <= i else 1
                else:
                    owner = 2 if end <= i else 0
                own[owner] |= 1 << k
            assert observed == own
            rows.add((*observed[:4], (1 << sum(p <= i for p in polls)) - 1))
    assert not expected
    masks = z3.BitVecs("registered detached released woken created", 2)
    def violation(cases):
        a,b,c,d,total = masks
        possible = z3.Or(*(z3.And(*(x == y for x,y in zip(masks,row))) for row in cases))
        return z3.And(possible, z3.Or(a | b | c | d != total, a & (b | c | d) != 0,
                                     b & (c | d) != 0, c & d != 0))
    solve(violation(rows), z3.unsat)
    for mutant in [(1,1,0,0,1), (0,0,1,1,1), (0,0,0,2,3)]:
        solve(violation(rows | {mutant}), z3.sat)


if __name__ == "__main__":
    from deferred_checks import native_probe
    native_probe("synchronization.rs", "probe_synchronization")
