"""Regression checks for state compatibility solver outcomes."""

from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from draft.build.server import scalar
from . import state


class StateCompatibilityTests(unittest.TestCase):
    def test_cache_reuses_only_verified_results_with_the_same_dependencies(self):
        def declaration(fields):
            return {"canonical_declaration": {"fields": fields, "parents": []}}

        structures = {
            "outer": declaration([{"name": "child", "type": {"struct_impl_hash": "inner"}}]),
            "inner": declaration([{"name": "amount", "type": "I64"}]),
        }
        job = {
            "contract_hash": "account",
            "signature": {"compatibility": "static", "roles": [
                {"name": "self", "shape": {"struct_impl_hash": "outer"}},
            ]},
            "rules": [{
                "rule_hash": "requirement",
                "predicate": {"op": "binary", "operator": "ge",
                              "left": {"op": "field", "role": "self", "path": ["child", "amount"]},
                              "right": {"op": "int", "value": 128}},
            }],
        }
        with TemporaryDirectory() as directory:
            request = {
                "action": "verify",
                "proof_cache": {"directory": directory, "server_digest": "test", "target": "linux-x86_64"},
                "package": {
                    "manifest": {"language_version": "test", "language_component_registry_digest": "test"},
                    "tables": {"structures": structures, "functions": {}},
                },
                "state_compatibility_jobs": [job],
            }
            with (
                patch.object(scalar.proof_cache, "z3_toolchain", return_value=["test solver"]),
                patch.object(state, "check", wraps=state.check) as check,
            ):
                first = scalar.handle(request)["report"]
                structures["unrelated"] = declaration([])
                repeated = scalar.handle(request)["report"]
                self.assertEqual(first["reused_state_checks"], 0)
                self.assertEqual(repeated["reused_state_checks"], 1)
                self.assertEqual(first["state_compatibility_checks"], repeated["state_compatibility_checks"])
                self.assertEqual(check.call_count, 1)

                # The nested declaration bounds the field. A cached I64 witness
                # is invalid once the dependency has been changed to I8.
                structures["inner"]["canonical_declaration"]["fields"][0]["type"] = "I8"
                for _ in range(2):
                    rejected = scalar.handle(request)["report"]
                    self.assertEqual(rejected["status"], "REJECTED")
                    self.assertEqual(rejected["reused_state_checks"], 0)
                self.assertEqual(check.call_count, 3)

                job["rules"][0]["predicate"]["right"]["value"] = 127
                with patch.object(state.time, "monotonic", side_effect=[100, 131]):
                    expired = scalar.handle(request)["report"]
                self.assertEqual(expired["status"], "UNKNOWN")
                self.assertEqual(expired["reused_state_checks"], 0)

                changed = scalar.handle(request)["report"]
                self.assertEqual(changed["status"], "VERIFIED")
                self.assertEqual(changed["reused_state_checks"], 0)
                self.assertEqual(check.call_count, 5)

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

    def test_expired_composition_check_blocks_verification(self):
        structures = {
            "outer": {"canonical_declaration": {
                "parents": [{"name": "nested", "struct_impl_hash": "inner"}], "fields": [],
            }},
            "inner": {"canonical_declaration": {"parents": [], "fields": []}},
        }
        request = {
            "action": "verify",
            "package": {"tables": {"structures": structures, "functions": {}}},
            "state_composition": {"roots": ["outer"], "contracts": {
                pin: {"contract_hash": pin, "rules": [{
                    "rule_hash": pin, "predicate": {"op": "bool", "value": True},
                }]} for pin in structures
            }},
        }
        with patch.object(state.time, "monotonic", side_effect=[100, 131]):
            result = scalar.handle(request)
        self.assertFalse(result["ok"])
        self.assertEqual(result["report"]["status"], "UNKNOWN")
        check, = result["report"]["state_composition_checks"]
        self.assertEqual(check["struct_impl_hash"], "outer")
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
