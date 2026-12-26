"""Independent proof replay. No imports from either producer module."""
from collections import Counter
from copy import deepcopy
from itertools import product, zip_longest
import json
from pathlib import Path
import sys


def roster():
    for i in range(256):
        yield 3, [[v if j & (8 >> v) else -v for v in (1, 2, 3)]
                  for j in range(8) if (i >> j) % 2]
    archive = json.loads(Path("../LRAT-CHECKER-BASELINE-01/evidence.json").read_text())
    for name in ["unit", "four", "sat", "swapped"]:
        _, *lines = archive["positive_inputs"][name]["cnf"].splitlines()
        yield 4, [[1] + [{1: 3, 2: 4, -1: -3, -2: -4}[int(x)]
                          for x in line.split() if x != '0'] for line in lines]
    yield 4, [[1, 3, 4], [1, 3, -4]]
    yield 4, [[1, 4], [1, -4]]
    yield 4, []
    yield 4, [[]]
    yield 4, [[a, -2*a, b] for a in (-1, 1) for b in (3, -3)]


def tree(node, db, models, free, path):
    kind, *args = node
    dead = any(all(-x in path for x in row) for row in db)
    if kind == "conflict":
        assert dead and not args
        return False
    assert not dead
    if kind == "sat":
        assert len(args) == 1 and tuple(args[0]) in models and path <= set(args[0])
        return True
    x = args[0]
    assert abs(x) in free
    left = free - {abs(x)}
    if kind == "unit":
        assert len(args) == 2 and any(set(c) - {-t for t in path} == {x} for c in db)
        return tree(args[1], db, models, left, path | {x})
    assert kind == "fork" and x == min(free) and len(args) == 3
    return tree(args[1], db, models, left, path | {-x}) | tree(args[2], db, models, left, path | {x})


def replay(result, db, saved, models, variables, counts):
    verdict, events = result
    assert verdict == ("SAT" if models else "UNSAT")
    clauses = [set(c) for c in db + saved]
    trail = {}
    depth = 0
    learned = []
    for k, event in enumerate(events):
        kind, *args = event
        false = {-x for x in trail}
        pending = [c - false for c in clauses if c.isdisjoint(trail)]
        if kind == "model":
            assert not pending and len(args) == 1 and tuple(args[0]) in models
            assert set(trail) <= set(args[0]) and k + 1 == len(events)
            return learned
        if kind == "resolve":
            start, chain, clause, jump = args
            assert 0 <= start < len(clauses) and clauses[start] <= false
            acc = clauses[start]
            for pivot, reason in chain:
                assert -pivot in acc and trail[pivot][1] == reason
                assert 0 <= reason < len(clauses) and pivot in clauses[reason]
                acc = (acc - {-pivot}) | (clauses[reason] - {pivot})
                assert acc <= false
            assert sorted(acc) == clause and all(acc.intersection(m) for m in models)
            assert all(trail[-x][1] is None for x in acc)
            if not acc:
                assert jump == depth == 0 and k + 1 == len(events) and verdict == "UNSAT"
                return learned
            levels = sorted(trail[-x][0] for x in acc)
            assert levels[-1] == depth and jump == max([0] + levels[:-1])
            assert acc not in clauses and len(learned) < 3 ** len(variables)
            counts["learn"] += 1
            counts["skip"] += int(depth - jump > 1)
            trail = {x: entry for x, entry in trail.items() if entry[0] <= jump}
            assert len(acc - {-x for x in trail}) == 1
            depth = jump
            learned.append(clause)
            clauses.append(acc)
            continue
        free = variables - set(map(abs, trail))
        assert free and pending and all(pending)
        if kind == "decide":
            assert args == [-min(free)] and all(len(c) > 1 for c in pending)
            depth += 1
            trail[args[0]] = (depth, None)
        else:
            x, reason = args
            assert kind == "propagate" and abs(x) in free and 0 <= reason < len(clauses)
            assert clauses[reason] - false == {x}
            counts["saved_reason"] += int(len(db) <= reason < len(db) + len(saved))
            trail[x] = (depth, reason)
    raise AssertionError("missing terminal")


def check(rows):
    counts = Counter()
    scopes = [[], [], [-1], [-1, 1], [-1], [-1, 2], [-1], [], [-1], []]
    expected = ((i, j, n, base + [[x] for x in units])
                for i, (n, base) in enumerate(roster()) for j, units in enumerate(scopes + ([[1], [-1], [], [1], [-1], []] if i == 264 else [])))
    for request, row in zip_longest(expected, rows):
        assert request is not None and row is not None
        i, j, n, db = request
        if j == 0:
            saved = []
        if j in (2, 13):
            outer = saved.copy()
        if j == 5:
            inner = saved.copy()
        if j == 6:
            counts["discard_pop"] += len(saved) - len(inner)
            saved = inner
        if j in (7, 14):
            counts["discard_pop"] += len(saved) - len(outer)
            saved = outer
        assert row[:6] == ["4e513905ac6feac1f620a3fb8eff31689f23bc91", i, j, n, db, saved]
        proof, cold, warm, attempts, threshold, after = row[6:]
        variables = set(range(1, n + 1))
        models = {m for m in product(*[(-v, v) for v in sorted(variables)])
                  if all(set(m).intersection(c) for c in db)}
        assert tree(proof, db, models, variables, set()) == bool(models)
        replay(cold, db, [], models, variables, Counter())
        added = replay(warm, db, saved, models, variables, counts)
        counts[warm[0]] += 1
        assert warm == threshold and len(attempts) == len(warm[1])
        for limit, (stop, retry) in enumerate(attempts):
            assert stop == ["UNKNOWN", warm[1][:limit]] and retry == warm
            counts["stops"] += 1
            counts["after_learning"] += int(any(e[0] == "resolve" for e in stop[1]))
        if j not in (3, 8, 10, 11, 14):
            saved.extend(added)
        else:
            counts["discard_assumption"] += len(added)
        assert saved == after
    assert min(counts[x] for x in ("skip", "after_learning", "saved_reason", "discard_pop", "discard_assumption")) > 0
    return counts


def controls(rows):
    def reject(change):
        altered = rows.copy()
        change(altered)
        try:
            check(altered)
        except AssertionError:
            return
        raise AssertionError("accepted control")

    reject(lambda r: r.pop(0))
    reject(lambda r: r.insert(0, r[0]))
    reject(lambda r: r.insert(0, r.pop(1)))

    def replace(i, path, value):
        def edit(r):
            r[i] = deepcopy(r[i])
            target = r[i]
            for key in path[:-1]:
                target = target[key]
            target[path[-1]] = value
        reject(edit)

    replace(0, [0], "stale")
    replace(0, [4], [[]])
    replace(0, [8, 0], "UNSAT")
    replace(0, [8, 1, -1, 1], [])
    replace(10, [7, 1, -1, 1], [1, 2, 3])
    replace(3, [8, 1, -1, 2], [])
    replace(1920, [7, 1, 3, 3], [-1])
    replace(1920, [7, 1, 3, 4], 0)
    replace(3, [4], [[-1]])
    replace(7, [5], [[-1]])
    replace(2651, [5], [[2]])
    replace(2654, [5], [[2]])


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    rows = [json.loads(line) for line in sys.stdin]
    counts = check(rows)
    controls(rows)
    print(json.dumps(counts, sort_keys=True))
