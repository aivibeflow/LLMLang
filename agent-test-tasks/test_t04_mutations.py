"""Regression controls for the finite T04 example."""
import json
import runpy
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
API = runpy.run_path(str(HERE / "t04_mutations.py"))


class T04Mutations(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rows = API["results"]()

    def test_archived_evidence(self):
        path = HERE / "examples" / "t04-mutations.json"
        self.assertEqual(self.rows, json.loads(path.read_text(encoding="utf-8")))
        note = (HERE / "T04-MUTATIONS.md").read_text(encoding="utf-8")
        self.assertIn("\n".join(API["table"](self.rows)), note)

    def test_reference_and_public_examples(self):
        for row in self.rows.values():
            self.assertEqual(row["examples"], dict(total=6, failures=0, first_mismatch=None))
            self.assertEqual(row["quote"]["total"], 80040)
            self.assertEqual(row["rebate"]["total"], 80002)
        for check in self.rows["reference"].values():
            self.assertEqual(check["failures"], 0)

    def test_rounding_affects_both_functions(self):
        rounded = self.rows["nearest_half_up"]
        self.assertEqual(rounded["quote"]["failures"], 4191)
        self.assertEqual(rounded["rebate"]["failures"], 1398)
        self.assertEqual(rounded["quote"]["first_mismatch"],
                         dict(inputs=[1, 6, True], expected=6, actual=5))
        self.assertEqual(rounded["rebate"]["first_mismatch"],
                         dict(inputs=[6, True], expected=0, actual=1))

    def test_only_direct_helper_check_sees_early_cap(self):
        early = self.rows["early_cap"]
        self.assertEqual(early["quote"]["failures"], 0)
        self.assertEqual(early["rebate"]["failures"], 1)
        self.assertEqual(early["rebate"]["first_mismatch"],
                         dict(inputs=[2999, True], expected=249, actual=250))
        self.assertFalse(any(2999 % q == 0 and 2999 // q <= 2000 for q in range(1, 21)))
