"""Verify I64 arithmetic followed by proof-only narrowing to I32."""

import unittest

from .. import scalar


# Operation, literal operand, inclusive safe input bounds, first result below I32.
CASES = {
    "multiply": ("*", 2, -1073741824, 1073741823, -2147483650),
    # Signed division truncates toward zero.
    "divide": ("/", 2, -4294967297, 4294967295, -2147483649),
    "add": ("+", 1, -2147483649, 2147483646, -2147483649),
    "subtract": ("-", 1, -2147483647, 2147483648, -2147483649),
}


class ArithmeticNarrowingTests(unittest.TestCase):
    def verify_ranges(self, ranges):
        # A provider that always returns zero satisfies every range. The callers
        # must use their pinned requirements even though the provider proves more.
        tables = {
            "functions": {
                "bla": {
                    "impl_hash": "bla",
                    "provided_contract_hash": "zero",
                    "typed_signature": {"params": [], "result": "i64"},
                    "canonical_body": [["return", ["i64", 0]]],
                },
            },
            "contracts": {name: {"contract_hash": name} for name in ("zero", "plain")},
            "contract_rules": {
                "zero": {"contract_hash": "zero", "kind": "ensures", "predicate": "result == 0"},
            },
            "interfaces": {},
            "bindings": {},
            "verification_obligations": {},
        }
        for caller, operation, lower, upper in ranges:
            operator, operand, *_ = CASES[operation]
            required = f"range_{caller}"
            tables["contracts"][required] = {"contract_hash": required}
            tables["contract_rules"][required] = {
                "contract_hash": required,
                "kind": "ensures",
                "predicate": f"result >= {lower} and result <= {upper}",
            }
            tables["functions"][caller] = {
                "impl_hash": caller,
                "provided_contract_hash": "plain",
                "typed_signature": {"params": [], "result": "i32"},
                "canonical_body": [
                    ["let", "a", {
                        "callee_impl_hash": "bla", "required_contract_hash": required, "arguments": [],
                    }],
                    ["let", "b", ["integer_conversion", "i32", "proof", 3, 18,
                                  ["bin", operator, ["var", "a"], ["i64", operand]]]],
                    ["return", ["var", "b"]],
                ],
            }
        report = scalar.handle({"action": "verify", "package": {"tables": tables}})["report"]
        rows = {
            report["identities"][row["function"]]["implementation_hash"]: row
            for row in report["checks"]
        }
        return report, rows

    def test_proves_the_exact_safe_ranges(self):
        report, rows = self.verify_ranges(
            (name, name, lower, upper) for name, (_, _, lower, upper, _) in CASES.items()
        )
        self.assertEqual(report["status"], "VERIFIED", report)
        for name in CASES:
            with self.subTest(operation=name):
                self.assertEqual(rows[name]["body"], "verified")

    def test_rejects_widening_each_bound_by_one(self):
        ranges = []
        outside = {}
        for name, (_, _, lower, upper, below_i32) in CASES.items():
            ranges.extend([
                (f"{name}_below", name, lower - 1, upper),
                (f"{name}_above", name, lower, upper + 1),
            ])
            outside[f"{name}_below"] = below_i32
            outside[f"{name}_above"] = 2147483648
        report, rows = self.verify_ranges(ranges)
        self.assertEqual(report["status"], "REJECTED", report)
        for caller, value in outside.items():
            with self.subTest(caller=caller):
                witness, = rows[caller]["body_counterexamples"]
                self.assertEqual(witness["status"], "confirmed-contract", witness)
                self.assertEqual(witness["kind"], "narrowing-range", witness)
                self.assertEqual((witness["line"], witness["column"]), (3, 18), witness)
                self.assertEqual((witness["source_type"], witness["target"]), ("I64", "I32"), witness)
                self.assertEqual(witness["value"], value, witness)
                self.assertEqual(witness["caller_requirements"], [{
                    "caller_impl_hash": caller,
                    "callee_impl_hash": "bla",
                    "required_contract_hash": f"range_{caller}",
                }], witness)
