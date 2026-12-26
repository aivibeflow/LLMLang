"""Fixed signed-CNF reference, no production admission surface."""


def residual(db, trail):
    return [(i, [x for x in row if -x not in trail])
            for i, row in enumerate(db) if not any(x in trail for x in row)]


def split(n, db, trail=()):
    rows = residual(db, trail)
    if not rows:
        return ["sat", [i if i in trail else -i for i in range(1, n + 1)]]
    if any(not row for _, row in rows):
        return ["conflict"]
    for _, row in rows:
        if len(row) == 1:
            return ["unit", row[0], split(n, db, trail + tuple(row))]
    var = next(i for i in range(1, n + 1) if i not in trail and -i not in trail)
    return ["fork", var, split(n, db, trail + (-var,)), split(n, db, trail + (var,))]


def solve(n, clauses, saved, budget=None):
    db = clauses + saved
    trail, events = [], []
    level = 0
    while budget is None or len(events) < budget:
        assigned = [x for x, _, _ in trail]
        rows = residual(db, assigned)
        if not rows:
            model = [i if i in assigned else -i for i in range(1, n + 1)]
            return ["SAT", events + [["model", model]]]
        conflict = next((i for i, row in rows if not row), None)
        if conflict is not None:
            lemma = set(db[conflict])
            steps = []
            for lit, _, reason in reversed(trail):
                if reason is not None and -lit in lemma:
                    steps.append([lit, reason])
                    lemma.remove(-lit)
                    lemma.update(set(db[reason]) - {lit})
            levels = [depth for x, depth, _ in trail if -x in lemma]
            level = levels[-2] if len(levels) >= 2 else 0
            events.append(["resolve", conflict, steps, sorted(lemma), level])
            if not lemma:
                return ["UNSAT", events]
            db.append(sorted(lemma))
            trail = [item for item in trail if item[1] <= level]
            continue
        for i, row in rows:
            if len(row) == 1:
                trail.append((row[0], level, i))
                events.append(["propagate", row[0], i])
                break
        else:
            level += 1
            lit = next(-i for i in range(1, n + 1) if i not in assigned and -i not in assigned)
            trail.append((lit, level, None))
            events.append(["decide", lit])
    return ["UNKNOWN", events]


class Session:
    def __init__(self, n, clauses):
        self.n = n
        self.frames = [(clauses, [])]

    def push(self, lit):
        db, saved = self.frames[-1]
        self.frames.append((db + [[lit]], saved.copy()))

    def pop(self):
        self.frames.pop()

    def query(self, assumption, budget=None):
        db, saved = self.frames[-1]
        if assumption:
            db = db + [[assumption]]
        result = solve(self.n, db, saved, budget)
        if not assumption and result[0] != "UNKNOWN":
            saved.extend(e[3] for e in result[1] if e[0] == "resolve" and e[3])
        return result
