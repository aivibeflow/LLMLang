"""Application-specific source theorem conditional on ADR-054 local region semantics.

The input is the checked, staged semantic tree. No native provider, imported
VERIFIED flag or private function body supplies an assumption.
"""
import hashlib
import json
import operator
from pathlib import Path
import runpy

import z3 as z

IDENTITY = runpy.run_path(str(Path(__file__).resolve().parents[3] / "tools" / "check_unified_vectors.py"))
MAX = 2**64 - 1
BINARY = {"==": operator.eq, "!=": operator.ne, "<": operator.lt, ">": operator.gt,
          "<=": operator.le, ">=": operator.ge, "+": operator.add, "-": operator.sub}
RULE = {"eq": operator.eq, "gt": operator.gt, "add": operator.add, "sub": operator.sub,
        "and": z.And, "or": z.Or}


def require(test, reason):
    if not test:
        raise ValueError(reason)


def sha(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def prove(row, context, rules):
    evidence = context.copy()
    key = evidence.pop("context_hash")
    require(sha(["llmlang-local-transaction/v1", evidence]) == key, "changed transaction context")

    named = row.get("named_text")
    require(isinstance(named, dict) and isinstance(named.get("text"), str) and named["text"]
            and type(named.get("version")) is int and named["version"] == 1,
            "missing or unsupported canonical text")
    body_hash = IDENTITY["digest"]("llmlang-semantic-ast/v1", row["canonical_body"])
    implementation = IDENTITY["named_impl_hash"](
        row["function_signature_hash"], body_hash, row["provided_contract_hash"],
        row["arch"], row["os"], named["version"], named["text"])
    require(row["body_hash"] == body_hash and row["impl_hash"] == implementation,
            "stale body or implementation")
    b = row["canonical_body"]["body"]
    require(row["impl_hash"] == context["implementation_hash"] and
            row["function_signature_hash"] == context["signature_hash"] and
            row["provided_contract_hash"] == context["provided_contract_hash"] and
            context["status"] == "CHECKED" and context["compatibility"] == "runtime" and
            b["kind"] == "managed_transaction" and b["domain"] == context["domain"] and
            b["mapping"] == context["mapping"] and b["parameters"] == ["U64", "U64", "U64", "Bool"],
            "wrong runtime transaction selection")
    actual = list(context["rules"].values())
    require(sorted(sha({k: r[k] for k in ("kind", "predicate", "check_boundary")}) for r in actual)
            == sorted(map(sha, rules)) and all(r["contract_hash"] == b["domain"] for r in actual),
            "changed domain premises")
    source, destination, amount = z.Ints("source destination amount")
    inject = z.Bool("inject_failure")
    args = (source, destination, amount, inject)
    solver = z.Solver()
    solver.set(timeout=10000)
    solver.add(*(z.And(x >= 0, x <= MAX) for x in args[:3]))
    checks = {}

    def check(label, goal):
        solver.push()
        solver.add(z.Not(goal))
        answer = solver.check()
        if answer != z.unsat:
            raise ValueError(f"{label}: {solver.model() if answer == z.sat else answer}")
        checks[label] = sha(solver.sexpr())
        solver.pop()

    # Every arithmetic edit of this ledger is on a U64 balance.
    # The sole I64 edit copies the entry count without arithmetic.
    bounds = []
    names = {}

    def term(e, editing=False):
        if isinstance(e, str):
            return names[e]
        (op, v), = e.items()
        if op == "arg":
            return args[v]
        if op == "literal":
            return z.IntVal(v[1])
        if op == "draft":
            return draft[tuple(v)]
        if op == "read":
            return visible[tuple(v)]
        if op == "choice":
            return z.If(*(term(item) for item in v))
        require(op == "binary", "unsupported receipt term")
        t = BINARY[v[0]](term(v[1], editing), term(v[2], editing))
        if v[0] in ("+", "-"):
            if editing:
                bounds.append(z.And(t >= 0, t <= MAX))
            else:
                check("preflight arithmetic " + str(len(checks)), z.And(t >= 0, t <= MAX))
        return t

    def fields(record, prefix=()):
        for name, e in record["fields"]:
            path = prefix + (name,)
            if isinstance(e, dict) and "record" in e:
                yield from fields(e["record"], path)
            else:
                yield path, term(e)

    names["status"] = term(b["status"])
    stop = term(b["stop"])
    initial = dict(fields(b["initial"]))
    roles = dict(b["mapping"])

    def predicate(e, current):
        if e["op"] == "field":
            state = initial if e["state"] == "before" else current
            return state[(roles[e["role"]], *e["path"])]
        if e["op"] == "int":
            return z.IntVal(e["value"])
        return RULE[e["operator"]](predicate(e["left"], current), predicate(e["right"], current))

    admission = z.And(*[predicate(r["predicate"], initial) for r in actual if r["kind"] == "invariant"])
    draft = initial.copy()
    names["request"] = term(b["input"])
    for p, value in b["writes"]:
        if p == ["journal", "entries"]:
            require(value == "request", "unsupported signed edit")
        draft[tuple(p)] = term(value, True)
    valid = z.And(*[predicate(r["predicate"], draft) for r in actual])
    committed = z.And(b["accept"], *bounds, valid)
    names["committed"] = committed
    # There is one nonescaping handle, one completed exclusive edit and
    # no further writer between these distinct scoped reads.
    visible = {p: z.If(committed, draft[p], v) for p, v in initial.items()}
    early, refused, receipt = (dict(fields(b[k])) for k in ("early", "refused", "receipt"))
    preflight = z.If(amount == 0, 2, z.If(amount > source, 1, z.If(destination + amount > MAX, 3, 0)))
    ready = preflight == 0
    success = z.And(ready, z.Not(inject))
    check("status", names["status"] == preflight)
    check("early return", stop == z.Not(ready))
    check("admission", z.Implies(ready, admission))
    check("edit arithmetic", z.Implies(ready, z.And(*bounds)))
    check("validation", z.Implies(ready, valid == z.Not(inject)))
    check("settlement", z.Implies(ready, committed == z.Not(inject)))
    original = dict(source=source, destination=destination, entries=0, debit=0, credit=0)
    after = dict(source=source-amount, destination=destination+amount, entries=1, debit=amount, credit=amount)
    for field, value in dict(status=4, **original).items():
        p = (field,)
        check("refusal " + field, refused[p] == value)
        result = z.If(stop, early[p], z.If(admission, receipt[p], refused[p]))
        if field == "status":
            expected = z.If(ready, z.If(inject, 4, 0), preflight)
        else:
            expected = z.If(success, after[field], value)
            path = (field, "balance") if field in ("source", "destination") else ("journal", field)
            check("published " + field, z.Implies(ready, visible[path] == expected))
        check("returned " + field, result == expected)
    return dict(context=key, solver=z.get_version_string(), obligations=checks)
