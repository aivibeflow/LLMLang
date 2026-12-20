"""Check residual evidence gates using the small, local POB-006 receipts."""

import gzip
import importlib.util
import json
from pathlib import Path
import unittest
from unittest.mock import patch


BENCH = Path(__file__).resolve().parents[1] / "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
STUDY = BENCH / "C3-RESIDUAL-REVIEW-01"
SPEC = importlib.util.spec_from_file_location("residual_review", STUDY / "check.py")
review = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(review)


class RosterTests(unittest.TestCase):
    def test_complete_roster(self):
        review.validate_roster()

    def test_missing_empty_or_extra_case_stops_before_replay(self):
        for cases in ({}, {k: v for k, v in review.FILES.items() if k != "023"},
                      {**review.FILES, "041": {}}):
            with self.subTest(cases=list(cases)), patch.object(review, "FILES", cases):
                with patch.object(review, "pinned", side_effect=AssertionError("unexpected Git read")):
                    with self.assertRaisesRegex(ValueError, "rosters must match"):
                        review.run(BENCH)

    def test_protocol_and_reader_must_cover_each_case(self):
        for entries in (review.PLAN["inputs"]["patches"], review.READERS):
            with patch.dict(entries):
                del entries["025"]
                with self.assertRaisesRegex(ValueError, "rosters must match"):
                    review.validate_roster()

    def test_missing_evidence_role(self):
        for case, role in (("006", "receipt"), ("039", "preregistration"), ("040", "O3.rs.gz")):
            with self.subTest(case=case, role=role), patch.dict(review.FILES[case]):
                del review.FILES[case][role]
                with self.assertRaisesRegex(ValueError, "evidence roles"):
                    review.validate_roster()


class CleanupTests(unittest.TestCase):
    def setUp(self):
        members = review.FILES["006"]
        self.raw = json.loads(gzip.decompress((BENCH / members["receipt"]["path"]).read_bytes()))
        self.ledger = json.loads((BENCH / members["audit"]["path"]).read_bytes())

    def failure_trace(self, route):
        return next(row["events"] for row in self.ledger[route]["cases"] if row["n"] == 3 and row["failure"])

    def test_recorded_comparison(self):
        archived = json.loads((STUDY / "audit.json").read_bytes())
        self.assertEqual(review.cleanup(self.raw, self.ledger), archived["exact_receipt_checks"]["POB-006"])

    def test_changed_order_keeps_the_same_set_of_releases(self):
        events = self.failure_trace("reference/reference")
        i, j = events.index(201), events.index(200)
        events[i], events[j] = events[j], events[i]
        with self.assertRaisesRegex(ValueError, "close order"):
            review.cleanup(self.raw, self.ledger)

    def test_double_close_after_inner_boundary(self):
        events = self.failure_trace("deferred/reference")
        events.insert(events.index(960), 202)
        with self.assertRaisesRegex(ValueError, "close order"):
            review.cleanup(self.raw, self.ledger)

    def test_missing_outer_close(self):
        self.failure_trace("deferred/deferred").remove(202)
        with self.assertRaisesRegex(ValueError, "close order"):
            review.cleanup(self.raw, self.ledger)

    def test_wrong_process_output_despite_unchanged_ledger(self):
        entry = self.raw["rows"]["reference/reference"]["process_cases"][0]
        entry["observed"]["stdout"] += b"e:200\n".hex()
        with self.assertRaisesRegex(ValueError, "process output"):
            review.cleanup(self.raw, self.ledger)

    def test_duplicate_case_or_receipt(self):
        route = "deferred/reference"
        cases = self.ledger[route]["cases"]
        cases.append(cases[0])
        with self.assertRaisesRegex(ValueError, "repeated cleanup case"):
            review.cleanup(self.raw, self.ledger)
        cases.pop()
        receipts = self.raw["rows"][route]["process_cases"]
        receipts[-1] = receipts[0]
        with self.assertRaisesRegex(ValueError, "repeated process receipt"):
            review.cleanup(self.raw, self.ledger)

    def test_removed_claim_variant(self):
        del self.raw["rows"]["deferred/deferred"]
        with self.assertRaisesRegex(ValueError, "route roster"):
            review.cleanup(self.raw, self.ledger)


if __name__ == "__main__":
    unittest.main()
