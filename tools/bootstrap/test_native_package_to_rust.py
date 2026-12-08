"""Check transport and refusal without treating mocked outputs as native evidence."""

from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from bootstrap import native_package_to_rust as driver
from bootstrap_conformance import BootstrapError


SNAPSHOT = "1" * 64
IMPL = "2" * 64
CONTRACT = "3" * 64
SIGNATURE = "4" * 64
FIELD_BYTES = b"length-prefixed\x00opaque\nfields"
LSX = b"LSX\x00opaque"
RUST = b"pub fn scalar() {}\n"


def result(stdout=b"", status=0):
    return subprocess.CompletedProcess([], status, stdout, b"")


class ProviderTransportTests(unittest.TestCase):
    def setUp(self):
        parent = tempfile.TemporaryDirectory()
        self.addCleanup(parent.cleanup)
        self.package = Path(parent.name)
        (self.package / "manifest.json").write_bytes(b"canonical file bytes")
        self.reader = Path("/reader")
        self.kernel = Path("/kernel")
        artifacts = patch.object(driver, "native_artifact", side_effect=lambda path: {"path": str(path)})
        artifacts.start()
        self.addCleanup(artifacts.stop)

    def compile(self, expected_fields=None):
        return driver.compile_guard(self.package, "fixture.guard", SNAPSHOT, SIGNATURE,
                                    self.reader, self.kernel, expected_fields)

    def test_handoff_keeps_bytes_and_checks_native_provenance(self):
        with patch.object(driver.subprocess, "run", side_effect=[
            result(), result(), result(f"{IMPL}\n{CONTRACT}\n".encode()), result(FIELD_BYTES),
            result(LSX), result(RUST),
        ]) as proc:
            rust, evidence = self.compile(driver.sha256(FIELD_BYTES))
        self.assertEqual(rust, RUST)
        calls = proc.call_args_list
        private = calls[0].args[0][2]
        self.assertEqual(calls[1].args[0], ["/reader", "snapshot", private, SNAPSHOT])
        self.assertEqual(calls[3].args[0], [
            "/reader", "selected-fields", private, "fixture.guard", SNAPSHOT, IMPL, CONTRACT, SIGNATURE,
        ])
        self.assertEqual(calls[4].args[0], ["/kernel", "project-guard", IMPL, CONTRACT, SIGNATURE])
        self.assertEqual(calls[4].kwargs["input"], FIELD_BYTES)
        self.assertEqual(calls[5].kwargs["input"], LSX)
        for previous, following in zip(evidence["commands"][3:], evidence["commands"][4:]):
            self.assertEqual(previous["stdout_sha256"], following["stdin_sha256"])

    def test_unavailable_export_stops_before_kernel(self):
        with patch.object(driver.subprocess, "run", side_effect=[
            result(), result(), result(f"{IMPL}\n{CONTRACT}\n".encode()), result(status=1),
        ]) as proc:
            with self.assertRaisesRegex(BootstrapError, "FieldExportUnavailable"):
                self.compile()
        self.assertEqual(proc.call_count, 4)

    def test_snapshot_rejection_stops_before_export(self):
        with patch.object(driver.subprocess, "run", side_effect=[result(), result(status=1)]) as proc:
            with self.assertRaisesRegex(BootstrapError, "snapshot: exited with status 1"):
                self.compile()
        self.assertEqual(proc.call_count, 2)

    def test_mismatched_field_bytes_stop_before_kernel(self):
        with patch.object(driver.subprocess, "run", side_effect=[
            result(), result(), result(f"{IMPL}\n{CONTRACT}\n".encode()), result(FIELD_BYTES + b"\n"),
        ]) as proc:
            with self.assertRaisesRegex(BootstrapError, "bytes differ from declared SHA-256"):
                self.compile(driver.sha256(FIELD_BYTES))
        self.assertEqual(proc.call_count, 4)
