import unittest

from check_unified_coverage import account


class CoverageTests(unittest.TestCase):
    def setUp(self):
        self.body = ("p", {"implHash": "a", "canonicalBody": "{ return 1; }"})
        self.row = {"package": "p", "impl_hash": "a", "status": "EQUIVALENT", "reason": ""}

    def test_exact_body_coverage(self):
        _, gaps = account([self.body], [self.row])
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
            account([foreign], [self.row])

    def test_missing_duplicate_unexplained_or_unknown_status_fails(self):
        for rows in ([], [self.row, self.row], [dict(self.row, status="NOT_REPRESENTABLE")],
                     [dict(self.row, status="NATIVE_ROW", reason="ran")]):
            with self.assertRaises(ValueError):
                account([self.body], rows)
