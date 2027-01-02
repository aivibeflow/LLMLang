"""Transport unit checks only. The reply is hand-written, never a solver observation."""
from dataclasses import replace
import json
import unittest

from src.joint_model import Observation
from src.obligation_ir import Array
from src.scan_model import decode_model, replay_sat, session_digest
from src.sequence_inspection import inspect
if __package__:
    from .test_sequence_inspection import RAW, ROLE
else:  # unittest discover -s tests imports test modules at top level.
    from test_sequence_inspection import RAW, ROLE

# The retained wrong-position grounding has one prior non-match, followed
# by a hit. Exercise shadowing, a negative key and all three byte spellings.
MODEL = b"""(
 (define-fun needle () (_ BitVec 8) #x80)
 (define-fun len () Int 2)
 (define-fun indices () (Array Int Int)
    (store ((as const (Array Int Int)) (- 1)) 0 0))
 (define-fun calls () Int 1)
 (define-fun cursor () Int 1)
 (define-fun yielded () (Array Int Bool)
    (store ((as const (Array Int Bool)) false) (- 3) true))
 (define-fun bytes () (Array Int (_ BitVec 8))
    (store (store ((as const (Array Int (_ BitVec 8))) #x00)
           1 (_ bv13 8)) 1 #b10000000))
 (define-fun max_usize () Int 18446744073709551615)
)"""


class Transport(unittest.TestCase):
    def setUp(self):
        self.query, self.slot = inspect(RAW, "wrong_position", ROLE)
        self.conditions = json.loads(RAW)["ordinary"]["wrong_position"]["assertions"].encode()
        self.stdin = self.conditions + b"\n(check-sat)\n(get-model)\n(exit)\n"

    def replay(self, model=MODEL, **changes):
        stdout = b"sat\n" + model
        args = dict(expected_slot=self.slot, canonical=self.query.encode(),
                    conditions=self.conditions, slot=self.slot, stdin=self.stdin,
                    stdout=stdout, expected_digest=session_digest(self.slot, self.stdin, stdout))
        return replay_sat(**(args | changes))

    def test_complete(self):
        values = decode_model(MODEL, self.query)
        self.assertEqual(values["bytes"], Array(b"\x00", ((1, b"\x80"),)))
        self.assertEqual(values["yielded"], Array(False, ((-3, True),)))
        self.assertEqual(self.replay(), Observation("witness", (True,), True))
        for old, new in [(b"calls () Int 1", b"calls () Int 2"), (b"0 0))", b"0 1))"),
                         (b"#b10000000", b"#b00000000")]:
            self.assertEqual(self.replay(MODEL.replace(old, new)).status, "non_witness")
        self.assertEqual(self.replay(MODEL.replace(b"Int 2)", b"Int (- 1))")).status,
                         "premise_failed")

    def test_identity(self):
        _, other = inspect(RAW, "wrong_position", "public_refinement")
        for changes in [dict(slot=other), dict(expected_digest=b"x"*32),
                        dict(canonical=replace(self.query, premises=()).encode()),
                        dict(stdout=b"sat\n" + MODEL + b"\n"), dict(stdin=self.stdin + b" ")]:
            self.assertEqual(self.replay(**changes).status, "identity")
        changed = self.conditions.replace(b"(< cursor len)", b"(> cursor len)")
        self.assertNotEqual(changed, self.conditions)
        stdin = self.stdin.replace(self.conditions, changed)
        digest = session_digest(self.slot, stdin, b"sat\n" + MODEL)
        self.assertEqual(self.replay(conditions=changed, stdin=stdin,
                                     expected_digest=digest).status, "identity")

    def test_format(self):
        needle = b"(define-fun needle () (_ BitVec 8) #x80)"
        for old, new, status in [
            (b" false)", b")", "missing"), (needle, needle * 2, "invalid"),
            (needle, b"(define-fun needle () Int 128)", "invalid"),
            (b"(_ bv13 8)", b"(_ bv256 8)", "invalid"),
            (b"18446744073709551615", b"0", "invalid"),
            (b"#x80", b"(let ((x #x80)) x)", "unsupported"),
            (b"(- 3)", b"(+ 1 2)", "unsupported"),
            (b"(- 3)", b"cursor", "unsupported"),
            (b"(store ((as const (Array Int Bool)) false) (- 3) true)",
             b"(_ as-array f)", "unsupported"),
            (b"(define-fun yielded () (Array Int Bool)\n"
             b"    (store ((as const (Array Int Bool)) false) (- 3) true))", b"", "missing"),
            (b"(- 3)", b"(- 0)", "invalid"),
            (b"(- 1)", b"(- 01)", "invalid"),
            (needle, b"", "missing")]:
            with self.subTest(old=old, new=new):
                self.assertEqual(self.replay(MODEL.replace(old, new)).status, status)
        for bad in [MODEL + b" ()", MODEL[:-1], b"sat\n" + MODEL, MODEL + b"\x00"]:
            self.assertEqual(self.replay(bad).status, "invalid")
        self.assertEqual(self.replay(b"(" * 70 + b")" * 70).status, "unsupported")
        self.assertEqual(self.replay(MODEL + b" " * 65536).status, "unsupported")
