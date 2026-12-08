"""Regression checks for authenticated producer assembly order."""

import os
import subprocess
import sys
import unittest

from bootstrap_scalar_net_projection_e2e import (
    ACTIVE_CHECKER_ROW,
    ACTIVE_LOWERER_ROW,
    REWRITER_ROW,
    assemble_producer,
    checked_authenticated_rust,
    digest,
    run_producer_cases,
)


REQUEST_ORDER = (ACTIVE_CHECKER_ROW, REWRITER_ROW, ACTIVE_LOWERER_ROW)
MODULES = {
    ACTIVE_CHECKER_ROW: b"fn project_command_entry() {}",
    REWRITER_ROW: b"fn lower_authenticated_source() {}",
    ACTIVE_LOWERER_ROW: b"fn lower_command_entry() {}",
}
FIELD_READER = b"fn field_end() {}"
TRANSPORT = b"fn main() {}\n"
EXPECTED = b"\n".join([FIELD_READER, *(MODULES[name] for name in REQUEST_ORDER), TRANSPORT])


def from_unordered_outputs():
    # Model a producer returning the same modules in a hash-dependent order.
    active_rust = {name: MODULES[name] for name in set(REQUEST_ORDER)}
    _, source = assemble_producer({}, FIELD_READER, REQUEST_ORDER, active_rust, TRANSPORT)
    sys.stdout.buffer.write(source)


class ProducerAssemblyTests(unittest.TestCase):
    def test_complete_rust_is_independent_of_hash_seed(self):
        for seed in ("1", "3"):
            with self.subTest(seed=seed):
                result = subprocess.run(
                    [sys.executable, "-B", __file__, "--emit"],
                    env={**os.environ, "PYTHONHASHSEED": seed}, capture_output=True, check=True, timeout=10,
                )
                self.assertEqual(result.stdout, EXPECTED)
                self.assertEqual(result.stderr, b"")

    def test_authenticated_rust_rejects_mutation(self):
        expected_hashes = {name: digest(data) for name, data in MODULES.items()}
        mutated = {**MODULES, ACTIVE_CHECKER_ROW: MODULES[ACTIVE_CHECKER_ROW] + b"\n"}
        with self.assertRaisesRegex(AssertionError, "authenticated Rust differs"):
            checked_authenticated_rust(mutated, REQUEST_ORDER, expected_hashes)

    def test_assembly_rejects_missing_extra_and_duplicate_modules(self):
        missing = {name: data for name, data in MODULES.items() if name != ACTIVE_LOWERER_ROW}
        with self.assertRaisesRegex(AssertionError, "output set"):
            assemble_producer({}, FIELD_READER, REQUEST_ORDER, missing, TRANSPORT)
        with self.assertRaisesRegex(AssertionError, "output set"):
            assemble_producer({}, FIELD_READER, REQUEST_ORDER, {**MODULES, "extra": b"extra"}, TRANSPORT)
        with self.assertRaisesRegex(AssertionError, "duplicate authenticated"):
            assemble_producer({}, FIELD_READER, (*REQUEST_ORDER, ACTIVE_CHECKER_ROW), MODULES, TRANSPORT)
        with self.assertRaisesRegex(AssertionError, "overlapping producer"):
            assemble_producer({"project_command_entry": b"extra"}, FIELD_READER, REQUEST_ORDER, MODULES, TRANSPORT)

    def test_execution_rejects_duplicate_case_before_invoking_producer(self):
        request = ("duplicate", ("project-launcher-projector", "pin"), b"bytes", 0)
        with self.assertRaisesRegex(AssertionError, "duplicate producer request"):
            run_producer_cases(None, [request, request], None, None)


if __name__ == "__main__":
    if sys.argv[1:] == ["--emit"]:
        from_unordered_outputs()
    else:
        unittest.main()
