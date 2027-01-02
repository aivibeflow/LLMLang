"""Development regressions over retained inputs only. No solver or collection."""
import json
from pathlib import Path
import unittest
from dataclasses import replace

from src.byte_scan import Scan, construct
from src.obligation_ir import (Array, Declaration, MAX_INDEX, Obligation, Term,
                               UnsupportedConstruct, checked_index, decode, interpret)
from src.qf_lia_ir import QUERY_WIRE_SCHEMA, _validate_term
from src.sequence_inspection import inspect, lift, replay

ROOT = Path(__file__).resolve().parents[4]
DATA = ROOT / "research/formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01"
RAW = (DATA / "ordinary.json").read_bytes()
ROLE = "body_conformance"


def byte(number):
    return bytes([number])


class Inspection(unittest.TestCase):
    def test_retained_oracle(self):
        expected = json.loads((DATA / "evidence.json").read_bytes())["cases"]
        self.assertEqual(set(expected), {"reference", "wrong_position", "wrong_comparison", "skipped_byte"})
        for case, oracle in expected.items():
            q, binding = inspect(RAW, case, ROLE)
            public, other = inspect(RAW, case, "public_refinement")
            self.assertEqual(q, public)
            self.assertNotEqual(binding, other)
            self.assertEqual(decode(q.encode()), q)
            self.assertTrue(oracle["groundings"])
            for row in oracle["groundings"]:
                k = row["prior_calls"]
                env = dict(len=len(row["bytes"]), cursor=row["cursor"], calls=k,
                           bytes=Array(byte(0), tuple(enumerate(map(byte, row["bytes"])))),
                           indices=Array(-1, tuple((i, i) for i in range(k))),
                           yielded=Array(False), needle=byte(row["needle"]))
                self.assertEqual(interpret(q, env), ((True,), row["violation"]), (case, row))

    def test_binding(self):
        for args in [(RAW + b" ", "reference", ROLE), (RAW, "reference", "unknown"),
                     (RAW, "unsupported_needle_expression", ROLE)]:
            with self.assertRaises(UnsupportedConstruct):
                inspect(*args)
        q, receipt = inspect(RAW, "reference", ROLE)
        self.assertEqual(replay(RAW, "reference", ROLE, q.encode(), receipt), q)
        for role, encoded, binding in [
            ("public_refinement", q.encode(), receipt),
            (ROLE, replace(q, premises=()).encode(), receipt),
            (ROLE, q.encode(), receipt.replace(b"cursor", b"calls")),
            (ROLE, inspect(RAW, "wrong_position", ROLE)[0].encode(), receipt),
        ]:
            with self.assertRaises(UnsupportedConstruct):
                replay(RAW, "reference", role, encoded, binding)
        source = json.loads(receipt)[4]
        maintained = (ROOT / "draft/build/server/stdlib_io_packages.py").read_bytes()
        self.assertIn(b'FIRST_BYTE = """' + source.encode() + b'"""', maintained)
        wire = json.loads(receipt)[7]
        self.assertEqual(lift(wire.replace("j", "renamed")), q)
        self.assertNotEqual(lift(wire.replace("select indices j", "select indices calls")), q)
        for bad in [wire.replace("j", "cursor"), wire.replace("(< j calls)", "(< j j)"),
                    wire.replace("needle (_ BitVec 8)", "needle Int"),
                    wire.replace("(store indices calls cursor)", "(store indices calls needle)"),
                    wire.replace("(< j calls)", "(<= j calls)")]:
            with self.assertRaises(UnsupportedConstruct):
                lift(bad)

    def test_canonical(self):
        q, _ = inspect(RAW, "reference", ROLE)
        raw = q.encode()
        for bad in [raw + b" ", raw.replace(b"/3", b"/4"),
                    raw.replace(b"llmlang.relational-obligation/3", QUERY_WIRE_SCHEMA.encode()),
                    raw.replace(b'"atom":null', b'"atom":null,"atom":null', 1),
                    raw.replace(b'"op":"prefix"', b'"op":"forall"'),
                    raw.replace(b'"op":"bound"', b'"op":"int"'),
                    raw.replace(b'"op":"select"', b'"op":"store"')]:
            with self.assertRaises(UnsupportedConstruct):
                decode(bad)
        with self.assertRaises(UnsupportedConstruct):
            _validate_term(q.violation, q.symbols())  # no version upgrade by default

    def test_scope_and_budget(self):
        bound = Term("bound", "Int")
        five = Term("int", "Int", atom=5)
        less = Term("lt", "Bool", (bound, Term("int", "Int", atom=4)))
        prefix = Term("prefix", "Bool", (five, less))
        q = Obligation((), (), prefix)
        self.assertEqual(interpret(q, {}), ((), False))  # fifth element matters
        with self.assertRaises(UnsupportedConstruct):
            interpret(q, {}, budget=4)
        nested_limit = Term("ite", "Int", (prefix, five, five))
        for bad in (replace(prefix, args=(nested_limit, less)), less, replace(prefix, args=(five, prefix)), replace(prefix, args=(bound, less)),
                    replace(prefix, args=(five,)), replace(prefix, args=(five, five))):
            with self.assertRaises(UnsupportedConstruct):
                replace(q, violation=bad).encode()

    def test_array_sorts(self):
        i = Term("int", "Int", atom=2)
        for sort, value, default in (("Bool", True, False), ("Int", 2, -1),
                                     ("BV8", byte(255), byte(0))):
            a = Term("symbol", "Array:" + sort, atom="a")
            v = Term("symbol", sort, atom="v")
            declarations = (Declaration("a", a.sort), Declaration("v", sort))
            write = Term("store", a.sort, (a, i, v))
            read = Term("select", sort, (write, i))
            q = Obligation(declarations, (), Term("eq", "Bool", (read, v)))
            self.assertEqual(interpret(decode(q.encode()), {"a": Array(default), "v": value}), ((), True))
            with self.assertRaises(UnsupportedConstruct):
                replace(q, violation=Term("eq", "Bool", (a, write))).encode()

    def test_bounds_and_other_slots(self):
        for i, expected in [(-1, False), (0, True), (MAX_INDEX, True), (MAX_INDEX + 1, False)]:
            claim = checked_index(Term("int", "Int", atom=i))
            self.assertEqual(interpret(Obligation((), (), claim), {}), ((), expected))
        q, _ = inspect(RAW, "reference", ROLE)
        renamed = tuple(replace(d, name=f"slot_{i}") for i, d in enumerate(q.declarations))
        other, phases = construct(Scan(False, 3, 7), renamed)
        self.assertEqual(decode(other.encode()), other)
        self.assertIn("progress", phases)
        with self.assertRaises(UnsupportedConstruct):
            construct(Scan(True, None, MAX_INDEX + 1), renamed)
