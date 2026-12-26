"""Independent enabled-step, product and linear-resource checks on MCP evidence."""
import z3

from completion_protocol_checks import solve

ORDER = ["take_frame", "clear", "sample", "restore", "take_context", "store", "hook", "settle"]


def encode(p, cancel, receipt, outcome, grant, heavy):
    # Derive ownership independently from the action boundary.
    assert 0 <= p <= 12 and (not grant or heavy and 2 <= p < 12)
    assert not receipt or (not heavy and p < 4)
    assert p < 4 or outcome
    bits = [p <= 4, p <= 5, p <= 8, p < 12, heavy and 2 <= p < 12, grant, p >= 10, p == 12]
    return p, cancel, receipt, outcome, sum(int(x) << i for i, x in enumerate(bits))


def successors(row, heavy):
    p, c, r, v, mask = row
    grant = bool(mask & 32)
    assert encode(p, c, r, v, grant, heavy) == tuple(row)
    if p == 12:
        return
    waiting = r in (1, 2)
    woken = {1: 0, 2: 3}.get(p, p)

    def step(op, phase=p, cancel=c, receipt=r, outcome=v, held=grant):
        return op, encode(phase, cancel, receipt, outcome, held, heavy)

    if not c:
        yield step("request", 0 if p == 1 and not waiting else p, cancel=True)
    if woken != p:
        yield step("wake", woken)
    if waiting:
        yield step("finish_value", woken, receipt=4 if r == 1 else 0)
        yield step("finish_empty", woken, receipt=3 if r == 1 else 0)
    if r and r != 2:
        yield step("abandon", receipt=2 if waiting else 0)
    if p == 0:
        yield step("dispatch", 2)
        if heavy:
            yield step("grant", 2, held=True)
    elif p in (2, 3):
        if not v:
            if not heavy and not c and not r:
                yield step("start", receipt=1)
            if r in (3, 4):
                yield step("cancel_poll" if c else "poll", receipt=0)
            yield step("suspend", int(p == 2 and (not c or waiting)), held=False)
            if heavy:
                yield step("quantum", 0, held=False)
        for result in ([v] if v else [1, 2]):
            if waiting:
                yield step("defer", 1, outcome=result)
            else:
                yield step("clean", 4, receipt=0, outcome=result)
    elif p >= 4:
        yield step(ORDER[p - 4], p + 1, held=grant and p < 11)


def local(graph, heavy):
    rows, edges = graph["states"], graph["edges"]
    assert rows[0] == [0, False, 0, 0, 15]
    assert len(rows) == len(edges) == len(set(map(tuple, rows)))
    for state, links in zip(rows, edges):
        assert all(0 <= j < len(rows) for _, j in links)
        actual = {(name, tuple(rows[j])) for name, j in links}
        assert len(links) == len(actual) and actual == set(successors(state, heavy)), (state, actual)
    seen = {0}
    todo = [0]
    while todo:
        for _, target in edges[todo.pop()]:
            if target not in seen:
                seen.add(target)
                todo.append(target)
    assert len(seen) == len(rows)


def product(left, right, limit):
    # Independent Cartesian count. For the shared lane, each slot can be
    # brought to an inactive boundary before dispatching its peer.
    count = steps = takes = 0
    for i, a in enumerate(left["states"]):
        for j, b in enumerate(right["states"]):
            if bool(a[-1] & 16) + bool(b[-1] & 16) > limit:
                continue
            count += 1
            for graph, index, other in [(left, i, b), (right, j, a)]:
                for _, end in graph["edges"][index]:
                    steps += bool(graph["states"][end][-1] & 16) + bool(other[-1] & 16) <= limit
            if a[0] == b[0] == 12:
                takes += 1
    return [count + takes, steps + takes, takes]


def violation(edges):
    # Collapse receipt, wake and result distinctions only for the resource
    # proof. Link each edge to its before/after ownership masks.
    pre, post, use, give = z3.BitVecs("pre post use give", 8)
    enabled = z3.Or(*(z3.And(pre == a, post == b, use == c, give == d) for a,b,c,d in edges))
    return z3.And(enabled, z3.Or(pre & use != use, pre & give != 0, post != (pre & ~use) | give))


def check_lifecycle(machine):
    assert machine["profile"] == "llmlang.local-lifecycle/v1"
    assert set(machine["guards"].values()) == {True}
    a, b = machine["ordinary"], machine["heavy"]
    effects = set()
    for graph, heavy in [(a, False), (b, True)]:
        local(graph, heavy)
        for row, links in zip(graph["states"], graph["edges"]):
            pre = row[-1]
            for op, j in links:
                released = (pre & 32) | 16 if heavy else 0
                use = {"suspend": released, "quantum": released, "take_frame": 1, "clear": 2,
                       "take_context": 4, "settle": released | 8}.get(op, 0)
                give = {"grant": 48, "dispatch": 16 if heavy else 0, "store": 64, "settle": 128}.get(op, 0)
                effects.add((pre, graph["states"][j][-1], use, give))
    solve(violation(effects), z3.unsat)
    for bad in [(63, 31, 0, 0), (14, 14, 1, 0), (64, 192, 8, 128), (192, 192, 8, 128)]:
        solve(violation(effects | {bad}), z3.sat)
    assert machine["products"] == dict(ordinary=product(a,a,0), mixed=product(a,b,1),
                                       shared=product(b,b,1), parallel=product(b,b,2))


if __name__ == "__main__":
    from deferred_checks import native_probe

    native_probe("lifecycle.rs", "probe_lifecycle")
