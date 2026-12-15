import copy
import unittest

from check_syscall_projections import (
    SCHEMA, candidate_catalog_digest, canonical_identity, check_candidates, check_row, digest, unique,
)


class SyscallProjectionChecks(unittest.TestCase):
    def setUp(self):
        self.function = {"arch": "x86_64", "os": "linux", "functionSignatureHash": "s",
                         "providedContractHash": "c"}
        self.entry = {"syscall": "read", "provided_contract_hash": "c", "outcome": {"kind": "byte_count"}}
        projection = {"number_operand": 0, "call": {"qualified_interface": "builtin.syscall"},
                      "transfer": {"kind": "return"}, "words": [{"kind": "zero"}] * 6}
        self.row = {"projection": projection, "projection_digest": digest([SCHEMA, projection]),
                    "name": "read", "number": 0, "mode": "ordinary", "signature": "s",
                    "contract": "c", "outcome_class": "byte_count", "outcome_digest": digest(self.entry["outcome"])}

    def test_zero_number_and_unique_keys(self):
        check_row(SCHEMA, self.function, self.entry, "syscalls.read", self.row)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            unique([("impl", self.row), ("impl", self.row)])

    def test_wrong_boundary_is_refused_even_with_a_recomputed_digest(self):
        for key, changed in (("transfer", {"kind": "shared_stack_child"}), ("number_operand", 1),
                             ("words", []), ("call", {"qualified_interface": "builtin.trap"})):
            with self.subTest(key=key):
                row = copy.deepcopy(self.row)
                row["projection"][key] = changed
                row["projection_digest"] = digest([SCHEMA, row["projection"]])
                with self.assertRaises(ValueError):
                    check_row(SCHEMA, self.function, self.entry, "syscalls.read", row)

    def test_vfork_cannot_be_ordinary_or_bound(self):
        self.entry.update(syscall="vfork", number=58, outcome={
            "kind": "dedicated_continuation", "mode": {"kind": "shared_stack_child"}})
        self.row.update(name="vfork", mode="vfork", number=58, outcome_class="dedicated_continuation",
                        outcome_digest=digest(self.entry["outcome"]))
        body = self.row["projection"]
        body["number_operand"] = 58
        self.row["projection_digest"] = digest([SCHEMA, body])
        with self.assertRaisesRegex(ValueError, "continuation"):
            check_row(SCHEMA, self.function, self.entry, None, self.row)
        body["transfer"] = {"kind": "shared_stack_child"}
        self.row["projection_digest"] = digest([SCHEMA, body])
        with self.assertRaisesRegex(ValueError, "binding"):
            check_row(SCHEMA, self.function, self.entry, "syscalls.vfork", self.row)
        check_row(SCHEMA, self.function, self.entry, None, self.row)

    def test_domain_separation_and_target_scope(self):
        function = dict(self.function, functionSignatureHash="01" * 32, providedContractHash="ab" * 32)
        projection = self.row["projection"]
        # Fixed compact JSON preimages with a NUL after each versioned domain.
        scoped = canonical_identity(function, projection)
        self.assertEqual(scoped, {
            "body_hash": "8d328389342b941df5dbad36d625d990a2ba2e2706c8b4640dde5190d8e31f37",
            "impl_hash": "01a91295e71f0bcaf19306949b3300a965007832712693426e17afccecd35093",
        })
        portable = canonical_identity(dict(function, arch="", os=""), projection)
        self.assertEqual(portable["body_hash"], scoped["body_hash"])
        self.assertEqual(portable["impl_hash"], "61b2813280e3a210986545dc99f66a5f013ae042d3f497174154a75b529d8455")
        with self.assertRaisesRegex(ValueError, "adapter kind"):
            canonical_identity(function, dict(projection, kind="other"))

    def test_candidate_coverage_and_pins_are_exact(self):
        rows = {"first": self.row, "second": dict(self.row, projection=dict(self.row["projection"], number_operand=1))}
        functions = dict.fromkeys(rows, self.function)
        pairs = {k: canonical_identity(functions[k], row["projection"]) for k, row in rows.items()}
        selected = {"builtin.syscall": "selected", "builtin.trap": "trap"}
        registry = {"wrappers": dict.fromkeys(rows, self.entry), "legacy_builtin_implementations": {}}
        candidate = candidate_catalog_digest(registry, pairs, selected)
        check_candidates(rows, functions, registry, selected, pairs, candidate)
        first = pairs["first"]
        for invalid in (
            None, {"first": first}, dict(pairs, extra=first), dict(pairs, second=first),
            dict(pairs, first=dict(first, impl_hash="first")),
            dict(pairs, first=dict(first, body_hash=first["body_hash"].upper())),
            dict(pairs, first=dict(first, extra=True)),
        ):
            with self.assertRaises(ValueError):
                check_candidates(rows, functions, registry, selected, invalid, candidate)
        with self.assertRaisesRegex(ValueError, "catalog digest"):
            check_candidates(rows, functions, registry, selected, pairs, digest(registry))

    def test_catalog_rekeys_the_signal_trap_and_removes_legacy_pins(self):
        entry = {"number": 15, "primitive_implementation_hash": "prior",
                 "outcome": {"mode": {"kind": "restore_signal_context", "trap_implementation_hash": "old"}}}
        registry = {"kernel_commit": "pinned", "legacy_builtin_implementations": {"old": "legacy"},
                    "wrappers": {"old_signal": entry}}
        original = copy.deepcopy(registry)
        selected = {"builtin.syscall": "new_syscall", "builtin.trap": "new_trap"}
        pairs = {"old_signal": {"impl_hash": "new_signal"}}
        self.assertEqual(candidate_catalog_digest(registry, pairs, selected), digest({
            "kernel_commit": "pinned", "legacy_builtin_implementations": {},
            "wrappers": {"new_signal": {"number": 15, "primitive_implementation_hash": "new_syscall",
                "outcome": {"mode": {"kind": "restore_signal_context", "trap_implementation_hash": "new_trap"}}}},
        }))
        self.assertEqual(registry, original)
