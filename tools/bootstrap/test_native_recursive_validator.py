"""Check that retained module provenance names the actual native producer."""

import unittest

from bootstrap.native_package_to_rust import sha256
from bootstrap.native_recursive_validator import native_module
from bootstrap_conformance import BootstrapError


class RecursiveValidatorProvenance(unittest.TestCase):
    def test_requires_native_seed_and_exact_source_and_output_hashes(self):
        rows = {"validate": {"framed_row_sha256": sha256(b"fields")}}
        rust = b"validator output"
        call = {
            "executable": {"sha256": "seed"},
            "stdin_sha256": rows["validate"]["framed_row_sha256"],
            "stdout_sha256": sha256(rust),
            "exit": 0,
        }
        receipt = native_module("validate", rust, rows, "seed", [call])
        self.assertEqual(receipt["origin"], "retained_native_seed_projection")
        self.assertEqual(receipt["producer"], call)
        with self.assertRaisesRegex(BootstrapError, "lacks an observed native producer"):
            native_module("validate", rust, rows, "different-seed", [call])
        with self.assertRaisesRegex(BootstrapError, "lacks an observed native producer"):
            native_module("validate", b"other output", rows, "seed", [call])
