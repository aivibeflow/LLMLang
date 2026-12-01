"""Regression checks for state compatibility solver outcomes."""

import unittest
from unittest.mock import patch

from draft.build.server import scalar
from . import state


class StateCompatibilityTests(unittest.TestCase):
    def test_expired_compatibility_check_blocks_verification(self):
        job = {
            "contract_hash": "sample",
            "signature": {"compatibility": "static", "roles": []},
            "rules": [{"rule_hash": "rule", "predicate": {"op": "bool", "value": True}}],
        }
        request = {
            "action": "verify",
            "package": {"tables": {"structures": {}, "functions": {}}},
            "state_compatibility_jobs": [job],
        }
        with patch.object(state.time, "monotonic", side_effect=[100, 131]):
            result = scalar.handle(request)
        self.assertFalse(result["ok"])
        self.assertEqual(result["report"]["status"], "UNKNOWN")
        check, = result["report"]["state_compatibility_checks"]
        self.assertEqual(check["rule_hashes"], ["rule"])
        self.assertEqual(check["reason"], "verification time limit")

    def test_explicit_compatibility_modes_preserve_mutation_obligations(self):
        predicate = {"op": "binary", "operator": "ge",
                     "left": {"op": "field", "role": "self", "path": ["balance"], "state": "current"},
                     "right": {"op": "int", "value": 0}}
        structures = {"account": {"canonical_declaration": {
            "fields": [{"name": "balance", "type": "I64"}],
        }}}
        for mode in ("runtime", "disabled"):
            with self.subTest(mode=mode):
                job = {
                    "contract_hash": "rules", "implementation_hash": "write", "struct_impl_hash": "account",
                    "signature": {"compatibility": mode},
                    "rules": [{"rule_hash": "rule", "predicate": predicate, "kind": "invariant",
                               "check_boundary": "write"}],
                    "mutation": {"parameters": {}, "steps": [
                        {"write": ["balance"], "reads": [], "value": {"literal": -1}},
                    ]},
                }
                request = {
                    "action": "verify", "package": {"tables": {"structures": structures, "functions": {}}},
                    "state_mutation_jobs": [job],
                }
                result = scalar.handle(request)
                self.assertFalse(result["ok"])
                self.assertEqual(result["report"]["status"], "REJECTED")
                check, = result["report"]["state_mutation_checks"]
                self.assertGreaterEqual(check["before"]["balance"], 0)
                self.assertEqual(check["after"], {"balance": -1})


if __name__ == "__main__":
    unittest.main()
