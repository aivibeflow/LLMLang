import copy
import unittest

from check_syscall_projections import SCHEMA, check_row, digest, unique


class SyscallProjectionChecks(unittest.TestCase):
    def setUp(self):
        self.function = {"arch": "x86_64", "os": "linux", "functionSignatureHash": "s",
                         "providedContractHash": "c"}
        self.entry = {"syscall": "read", "providedContractHash": "c", "outcome": {"kind": "byte_count"}}
        projection = {"number_operand": 0, "call": {"qualified_interface": "builtin.syscall"},
                      "transfer": {"kind": "return"}, "words": [{"kind": "zero"}] * 6}
        self.row = {"projection": projection, "projection_digest": digest([SCHEMA, projection]),
                    "name": "read", "number": 0, "mode": "ordinary", "signature": "s",
                    "contract": "c", "outcome_class": "byte_count"}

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
            "kind": "dedicated_continuation", "continuation": {"kind": "shared_stack_child"}})
        self.row.update(name="vfork", mode="vfork", number=58, outcome_class="dedicated_continuation")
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
