"""Check that retained module provenance names the actual native producer."""

from contextlib import contextmanager
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock

from bootstrap.native_package_to_rust import sha256
from bootstrap.native_recursive_validator import Acceptance, SNAPSHOT, native_module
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

    def test_offline_baseline_never_requests_mcp_kernel_build(self):
        with tempfile.TemporaryDirectory() as root:
            directory = Path(root)
            stdio = directory / "stdio.rlib"
            stdio.write_bytes(b"host link input fixture")
            client = Mock()
            client.call.return_value = {"artifact": str(stdio)}
            acceptance = Acceptance(None, None, None, None, None, None, None)
            acceptance.offline_seeds = {0: directory / "seed-O0", 3: directory / "seed-O3"}

            @contextmanager
            def server():
                yield client

            with acceptance.server(server) as session:
                for optimize, level in ((False, 0), (True, 3)):
                    result = session.call("build_package", {"snapshot_id": SNAPSHOT, "optimize": optimize})
                    self.assertEqual(result["artifact"], str(acceptance.offline_seeds[level]))
                remaining = {"snapshot_id": "stdio"}
                self.assertEqual(session.call("build_package", remaining), {"artifact": str(stdio)})
            client.call.assert_called_once_with("build_package", remaining)
            self.assertEqual(acceptance.mcp_builds[0]["request"], remaining)
