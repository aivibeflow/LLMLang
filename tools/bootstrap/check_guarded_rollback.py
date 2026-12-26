"""Independent 0010 runtime transfer model. No publication or certificate."""
from hashlib import sha256
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

import z3

from check_balance_composition import digest, term
from check_current_balance import check_managed
import unified_guarded_region as fixture


def model(report, ids):
    m = fixture.M
    # This is a manual model of this one generator, including the early return,
    # admission failure, injected credit, committed status, and five reads.
    source = m["transfer_body"]("domain", "ledger")
    assert sha256(source.encode()).hexdigest() == "932c0a2a1a88928fbeff4ab51232f19b0ef0fa699acf92ff8a670dec4fa1abfc"
    assert digest(report["contract_ir"]) == "223c5abf3ce8bc469d43fec2e8926c1dc128d1625369ea9c1e3c31b450feb01b"
    check, = report["checks"]
    assert check["body"] == check["refinement"] == "verified"
    assert report["identities"][check["function"]]["implementation_hash"] == ids["preflight"]
    contract = report["contract_ir"][ids["preflight"]][ids["status"]]
    assert not contract["requires"] and not contract["errors"]
    a, b, n, status = z3.Ints("source destination amount status")
    inject = z3.Bool("inject_failure")
    limit = 2**64 - 1
    solver = z3.SolverFor("QF_LIA")
    solver.set(timeout=5000)
    for x in a, b, n:
        solver.add(x >= 0, x <= limit)
    counts = {"sat": 0, "unsat": 0}

    def require(expected, *conditions):
        solver.push()
        solver.add(*conditions)
        result = solver.check()
        assert result == expected, (result, solver.model() if result == z3.sat else solver.reason_unknown())
        counts[str(result)] += 1
        solver.pop()

    def post(code):
        env = dict(source=a, destination=b, amount=n, result=code)
        return z3.And(*(term(goal, env) for goal in contract["ensures"]))

    oracle = z3.If(n == 0, 2, z3.If(n > a, 1, z3.If(b > limit - n, 3, 0)))
    require(z3.unsat, z3.Not(post(oracle)))
    solver.add(post(status))
    require(z3.unsat, status != oracle)
    ready = status == 0
    require(z3.unsat, ready, z3.Or(a - n < 0, b + n > limit))
    fields = [("source", "balance"), ("destination", "balance"), ("journal", "entries"),
              ("journal", "debit"), ("journal", "credit")]
    before = [a, b, 0, 0, 0]
    draft = [a - n, b + n, 1, n, z3.If(inject, 0, n)]
    rules = m["transfer_contract"]()["rules"]
    assert len(rules) == 7 and all(r["check_boundary"] == "transaction_commit" for r in rules)

    def valid(candidate, admission=False):
        env = {(stage, *key): value for stage, values in
               (("current", candidate), ("before", before), ("after", candidate))
               for key, value in zip(fields, values, strict=True)}
        return z3.And(*(term(r["predicate"], env) for r in rules if not admission or r["kind"] == "invariant"))

    admitted = valid(before, admission=True)
    require(z3.unsat, ready, z3.Not(admitted))
    commit = z3.And(ready, admitted, valid(draft))
    require(z3.unsat, commit != z3.And(ready, z3.Not(inject)))
    code = z3.If(ready, z3.If(commit, 0, 4), status)
    settled = [z3.If(commit, new, old) for old, new in zip(before, draft, strict=True)]

    def correct(values, outcome):
        left, right, entries, debit, credit = values
        unchanged = z3.And(left == a, right == b, entries == 0, debit == 0, credit == 0)
        success = z3.And(left == a - n, right == b + n, entries == 1, debit == n, credit == n, valid(values))
        return z3.And(outcome == z3.If(z3.And(oracle == 0, inject), 4, oracle),
                      left + right == a + b, z3.If(outcome == 0, success, unchanged))

    require(z3.unsat, z3.Not(correct(settled, code)))
    for expected in range(5):
        require(z3.sat, code == expected)
    require(z3.sat, code == 4, z3.Not(correct(draft, code)))
    require(z3.sat, code == 4, z3.Not(correct([a, b, 1, n, 0], code)))
    require(z3.sat, code == 4, z3.Not(correct(settled, 0)))
    require(z3.sat, code == 1, b + n > limit, z3.Not(correct(settled, 3)))
    return counts


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    with TemporaryDirectory() as root:
        for store in ("file", "sqlite"):
            with fixture.session(Path(sys.argv[1]).resolve(), Path(root)/store, store) as c:
                check_managed(c)
            with fixture.session(Path(sys.argv[1]).resolve(), Path(root)/(store+"-scalar"), store) as c:
                ws = fixture.apply(c, fixture.create(c, fixture.NAME), "defs", list(fixture.definitions()))
                ids = ws["identities"].copy()
                ws = fixture.apply(c, ws, "preflight", fixture.operation(ids, "preflight"))
                ids["preflight"] = ws["identities"]["preflight"]
                result = c.call("verify_workspace", fixture.scope(ws))["report"]
                assert result["ok"]
                print(store, model(result["report"], ids))
