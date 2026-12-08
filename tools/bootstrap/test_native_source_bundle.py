"""Check the authenticated source field handoff at the sandbox boundary."""

from pathlib import Path
import unittest
from unittest.mock import Mock

from bootstrap.native_package_to_rust import sha256
from bootstrap.native_source_seam import bundle_fields, check_bundle_rejections
from bootstrap_conformance import BootstrapError


class BundleFieldsControls(unittest.TestCase):
    def setUp(self):
        self.reader = Path("/authenticated/reader")
        self.bundle = Path("/canonical/bundle")
        self.fields = b"native canonical fields"
        self.pins = {
            "implementation_pin": "a" * 64,
            "contract_pin": "b" * 64,
            "signature_pin": "c" * 64,
            "fields_sha256": sha256(self.fields),
        }
        self.snapshot = "d" * 64
        self.transport = Mock()
        self.transport.call.return_value = self.fields

    def test_pinned_fields_and_negative_arguments(self):
        data, command = bundle_fields(
            self.transport, self.reader, self.bundle, self.snapshot, "bootstrap_scalar", self.pins, 1284,
        )
        self.assertEqual(data, self.fields)
        self.assertEqual(command, ["bundle-fields", self.bundle, self.snapshot, "bootstrap_scalar",
                                   "a" * 64, "b" * 64, "c" * 64])
        self.transport.call.assert_called_once_with("bundle-fields", self.reader, *command)
        check_bundle_rejections(self.transport, self.reader, command)
        root = ["bundle-fields", self.bundle, "0" * 64, "bootstrap_scalar", "a" * 64, "b" * 64, "c" * 64]
        implementation = ["bundle-fields", self.bundle, self.snapshot, "bootstrap_scalar",
                          "0" * 64, "b" * 64, "c" * 64]
        self.transport.call.assert_any_call("wrong-bundle-snapshot", self.reader, *root, status=1)
        self.transport.call.assert_any_call("wrong-bundle-implementation", self.reader, *implementation, status=1)

    def test_rejects_unpinned_export(self):
        self.transport.call.return_value = b"wrong canonical fields"
        with self.assertRaisesRegex(BootstrapError, "authenticated source fields differ"):
            bundle_fields(
                self.transport, self.reader, self.bundle, self.snapshot, "bootstrap_scalar", self.pins, 1284,
            )
