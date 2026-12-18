import unittest

from check_unified_coverage import account, bootstrap_gaps


class CoverageTests(unittest.TestCase):
    def setUp(self):
        self.body = ("p", {"implHash": "a", "canonicalBody": "{ return 1; }"})
        self.row = {"package": "p", "impl_hash": "a", "status": "EQUIVALENT", "reason": ""}
        self.match = dict(self.row, body_hash="ad" * 32)

    def test_exact_body_coverage(self):
        _, gaps = account([self.body], [self.match])
        self.assertFalse(gaps)
        for status in ("NOT_REPRESENTABLE", "UNSUPPORTED_BY_OLD_FRONTEND"):
            _, gaps = account([self.body], [dict(self.row, status=status, reason="unsupported")])
            self.assertEqual(gaps, {"p": 1})

    def test_only_declarations_can_skip_hash_comparison(self):
        declaration = dict(self.row, status="DECLARATION", reason="ABI")
        with self.assertRaisesRegex(ValueError, "declaration/body"):
            account([self.body], [declaration])
        foreign = ("p", {"implHash": "a", "canonicalBody": {"foreign": {}}})
        self.assertFalse(account([foreign], [declaration])[1])
        with self.assertRaisesRegex(ValueError, "declaration/body"):
            account([foreign], [self.match])

    def test_missing_duplicate_unexplained_or_unknown_status_fails(self):
        for rows in ([], [self.match, self.match], [dict(self.row, status="NOT_REPRESENTABLE")],
                     [dict(self.row, status="NATIVE_ROW", reason="ran")]):
            with self.assertRaises(ValueError):
                account([self.body], rows)

    def test_only_a_matched_body_hash_can_support_equivalence(self):
        candidate = {"body_hash": "bc" * 32}
        for row in [self.row, dict(self.row, body_hash="bad"),
                    dict(self.row, callable_probe=candidate),
                    dict(self.match, status="NOT_REPRESENTABLE", reason="missing")]:
            with self.assertRaisesRegex(ValueError, "matched BodyHash"):
                account([self.body], [row])

    def test_bootstrap_diagnostic_counts_and_one_sided_hashes_do_not_close_gaps(self):
        package = "packages/bootstrap_demo"
        rows = [dict(self.row, package=package, impl_hash=key, status="NOT_REPRESENTABLE", reason="missing")
                for key in "abc"]
        for i, row in enumerate(rows[:2], 1):
            row["callable_probe"] = {"diagnostic": f"callable body line {i}, column 5: unknown operand"}
        rows[2].update(status="UNSUPPORTED_BY_OLD_FRONTEND", callable_probe={"body_hash": "ad" * 32})
        functions = [(package, dict(self.body[1], implHash=key)) for key in "abc"]
        self.assertEqual(account(functions, rows)[1], {package: 3})
        report = bootstrap_gaps(rows)
        self.assertEqual(report["first_diagnostics"], {"unknown operand": 2})
        self.assertEqual(report["candidate_only"], [
            {"package": package, "impl_hash": "c", "body_hash": "ad" * 32},
        ])

    def test_incomplete_or_misplaced_bootstrap_evidence_is_rejected(self):
        gap = dict(self.row, package="packages/bootstrap_demo", status="NOT_REPRESENTABLE", reason="missing")
        for bad in [gap, dict(self.row, callable_probe={"diagnostic": "unexpected"}),
                    dict(gap, callable_probe={"body_hash": "bad"}),
                    dict(gap, callable_probe={"diagnostic": ""}),
                    dict(gap, callable_probe={"diagnostic": "callable body line 1, column 2:  "}),
                    dict(gap, callable_probe={"diagnostic": "missing", "body_hash": "ad" * 32})]:
            with self.assertRaisesRegex(ValueError, "bootstrap probe"):
                bootstrap_gaps([bad])
