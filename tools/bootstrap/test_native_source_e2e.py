"""Exercise the native conformance driver's transport and rejection gates."""

from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

from bootstrap_conformance import BootstrapError, Run
from bootstrap import native_source_e2e as native


class NativeSourceControls(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.run = Run(self.root / "run", self.root)

    def test_named_selection_and_exact_transport(self):
        selector, projector, kernel = map(Path, ("/selector", "/projector", "/kernel"))
        source = b"canonical\x00source\n"
        lsc = b"LSC\x00\x02xx"
        outputs = iter((source, lsc, b"fn main() {}\n"))
        with patch("bootstrap_conformance.subprocess.run",
                   side_effect=lambda argv, **_: subprocess.CompletedProcess(argv, 0, next(outputs), b"")) as proc:
            paths = native.native_pipeline(self.run, selector, projector, kernel, self.root,
                                           native.INTERFACE, "first")
        calls = proc.call_args_list
        self.assertEqual(calls[0].args[0], [str(selector), str(self.root), native.INTERFACE])
        self.assertEqual(calls[1].args[0], [str(projector), "project-call"])
        self.assertEqual(calls[1].kwargs["input"], source)
        self.assertEqual(calls[2].args[0], [str(kernel)])
        self.assertEqual(calls[2].kwargs["input"], lsc)
        self.assertEqual([path.read_bytes() for path in paths], [source, lsc, b"fn main() {}\n"])
        for prior, following in zip(self.run.commands, self.run.commands[1:]):
            self.assertEqual(prior["stdout_sha256"], following["stdin"]["sha256"])

    def test_projection_failure_prevents_kernel_execution(self):
        with patch("bootstrap_conformance.subprocess.run", side_effect=[
            subprocess.CompletedProcess([], 0, b"source", b""),
            subprocess.CompletedProcess([], 1, b"", b""),
        ]) as proc:
            with self.assertRaisesRegex(BootstrapError, "first-project: expected exit 0, got 1"):
                native.native_pipeline(self.run, Path("/selector"), Path("/projector"), Path("/kernel"),
                                       self.root, native.INTERFACE, "first")
        self.assertEqual(proc.call_count, 2)

    def test_named_and_unsupported_package_rejections_use_the_native_selector(self):
        package = self.root / "package"
        package.mkdir()
        (package / "manifest.json").write_text('{"profile":"llmlang.spg.tables.v15"}\n')
        selector = Path("/selector")
        result = subprocess.CompletedProcess([], 1, b"", b"rejected")
        with patch("bootstrap_conformance.subprocess.run", return_value=result) as proc:
            malformed = native.reject_bundles(self.run, selector, package, native.INTERFACE)
        self.assertEqual(proc.call_args_list[0].args[0], [str(selector), str(package), native.MISSING])
        self.assertEqual(proc.call_args_list[1].args[0], [str(selector), str(malformed), native.INTERFACE])
        self.assertNotEqual(json.loads((malformed / "manifest.json").read_text())["profile"],
                            "llmlang.spg.tables.v15")

    def test_selector_accepting_an_unsupported_package_fails_conformance(self):
        package = self.root / "package"
        package.mkdir()
        (package / "manifest.json").write_text('{"profile":"llmlang.spg.tables.v15"}\n')
        with patch("bootstrap_conformance.subprocess.run", side_effect=[
            subprocess.CompletedProcess([], 1, b"", b"missing"),
            subprocess.CompletedProcess([], 0, b"source", b""),
        ]):
            with self.assertRaisesRegex(BootstrapError, "reject-unsupported-package: expected exit 1, got 0"):
                native.reject_bundles(self.run, Path("/selector"), package, native.INTERFACE)

    def test_cli_without_native_selector_or_projector_cannot_record_pass(self):
        output = self.root / "absent-capability"
        result = subprocess.run(
            [sys.executable, "-B", "-m", "bootstrap.native_source_e2e",
             "--reader", "/reader", "--kernel", "/kernel", "--rustc", "/rustc",
             "--linker", "/linker", "--interface", native.INTERFACE, "--output", str(output)],
            check=False, capture_output=True,
            env={**os.environ, "PYTHONPATH": str(Path(native.__file__).resolve().parents[1])},
        )
        self.assertEqual((result.returncode, result.stdout), (1, b""))
        self.assertTrue(result.stderr.startswith(b"MissingNativeCapability: "))
        self.assertFalse(output.exists())
