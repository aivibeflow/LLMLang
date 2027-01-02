"""No solver. Retained local groundings are extended explicitly to total arrays."""
from dataclasses import replace
import json
import unittest

from src.joint_model import Candidate, Observation, _eval, _value, check
from src.obligation_ir import Array, MAX_INDEX, Term, UnsupportedConstruct
from src.sequence_inspection import inspect

if __package__:
    from .test_sequence_inspection import RAW, DATA, ROLE, byte
else:  # unittest discover -s tests imports test modules at top level.
    from test_sequence_inspection import RAW, DATA, ROLE, byte

PUBLIC = "public_refinement"
CASE = "wrong_position"
CASES = json.loads((DATA / "evidence.json").read_bytes())["cases"]


def retained(case=CASE, role=ROLE):
    row = next(r for r in CASES[case]["groundings"]
               if r["bytes"] == [0, 128] and r["needle"] == 128 and r["cursor"] == 1)
    query, receipt = inspect(RAW, case, role)
    values = dict(len=len(row["bytes"]), calls=row["prior_calls"], cursor=row["cursor"],
                  bytes=Array(byte(0), tuple(enumerate(map(byte, row["bytes"])))),
                  indices=Array(-1, ((0, 0),)), yielded=Array(False), needle=byte(row["needle"]))
    return Candidate(query.encode(), receipt, values), row["violation"]


def walk(term):
    yield term
    for child in term.args:
        yield from walk(child)


class Joint(unittest.TestCase):
    def setUp(self):
        self.candidate, self.expected = retained()
        self.assertTrue(self.expected)

    def changed(self, **changes):
        return check(RAW, CASE, ROLE, replace(self.candidate, values=self.candidate.values | changes))

    def test_retained_roles(self):
        for case in CASES:
            for role in (ROLE, PUBLIC):
                candidate, flag = retained(case, role)
                expected = Observation("witness" if flag else "non_witness", (True,), flag)
                self.assertEqual(check(RAW, case, role, candidate), expected)

    def test_shared_indices_and_byte(self):
        for edit in [dict(indices=Array(-1, ((0, 1),))), dict(calls=0),
                     dict(bytes=Array(byte(128))), dict(bytes=Array(byte(0)))]:
            self.assertEqual(self.changed(**edit), Observation("non_witness", (True,), False))
        # The history default alone supplies the sole recorded index.
        self.assertEqual(self.changed(indices=Array(0)).status, "witness")

    def test_identity_and_premise(self):
        q, _ = inspect(RAW, CASE, ROLE)
        for candidate in [replace(self.candidate, encoded=replace(q, premises=()).encode()),
                          replace(self.candidate, binding=retained(CASE, PUBLIC)[0].binding),
                          replace(self.candidate, binding=self.candidate.binding + b" ")]:
            self.assertEqual(check(RAW, CASE, ROLE, candidate).status, "refused_envelope")
        self.assertEqual(check(RAW + b" ", CASE, ROLE, self.candidate).status, "refused_envelope")
        self.assertEqual(self.changed(len=MAX_INDEX + 1), Observation("premise_failed", (False,), True))

    def test_unsupported_source(self):
        self.assertEqual(check(RAW, "unsupported_needle_expression", ROLE,
                               self.candidate), Observation("unsupported"))

    def test_checked_arithmetic(self):
        q, _ = inspect(RAW, CASE, ROLE)
        env = {k: _value(s, self.candidate.values[k]) for k, s in q.symbols().items()}
        claim = next(t for t in walk(q.violation)
                     if t.op == "le" and t.args[0].op == "add"
                     and t.args[0].args[0].atom == "cursor" and t.args[1].atom == MAX_INDEX)
        self.assertTrue(_eval(claim, env | {"cursor": MAX_INDEX - 1}))
        self.assertFalse(_eval(claim, env | {"cursor": MAX_INDEX}))

    def test_completeness(self):
        partial = self.candidate.values.copy()
        del partial["yielded"]
        self.assertEqual(check(RAW, CASE, ROLE, replace(self.candidate, values=partial)).status, "missing")
        self.assertEqual(self.changed(bytes=Array(None, ((1, byte(128)),))).status, "missing")
        for edit in [dict(bytes=Array(0)), dict(needle=128), dict(cursor=True),
                     dict(indices=Array(0, ((0, 1), (0, 0)))), dict(extra=1)]:
            self.assertEqual(self.changed(**edit).status, "invalid")

    def test_whole_interval_and_ordered_stores(self):
        # Extract the actual retained guarded prefix. Isolate its byte condition
        # so an enormous interval can be true under a finite representation.
        q, _ = inspect(RAW, CASE, ROLE)
        head = next(t for t in walk(q.violation) if t.op == "prefix" and t.args[0].op == "symbol")
        env = {k: _value(s, self.candidate.values[k]) for k, s in q.symbols().items()}
        env.update(calls=MAX_INDEX, bytes=_value("Array:BV8", Array(byte(0))))
        prefix = replace(head, args=(head.args[0], head.args[1].args[-1]))
        self.assertTrue(_eval(prefix, env))
        self.assertFalse(_eval(head, env))
        tape = env["bytes"].write(MAX_INDEX, env["needle"])
        self.assertTrue(_eval(prefix, env | {"bytes": tape}))
        last = MAX_INDEX - 1
        tape = tape.write(last, env["needle"])
        self.assertFalse(_eval(prefix, env | {"bytes": tape}))
        self.assertTrue(_eval(prefix, env | {"bytes": tape.write(last, byte(0))}))
        self.assertFalse(_eval(prefix, env | {"bytes": tape}))
        j = Term("bound", "Int")
        unsupported = replace(head, args=(head.args[0], Term("lt", "Bool", (j, head.args[0]))))
        with self.assertRaises(UnsupportedConstruct):
            _eval(unsupported, env)
