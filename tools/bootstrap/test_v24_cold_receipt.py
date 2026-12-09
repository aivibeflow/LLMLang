"""Focused cold directory launch and receipt refusal tests."""

import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from bootstrap_conformance import BootstrapError
from clean_live_gate import ENV, V24_DIRECTORY, prove
from v24_cold_receipt import check_cold, check_directory_refusals, REFUSALS
from package_suite_receipt import EMPTY_SHA256


class ColdDirectoryTests(unittest.TestCase):
    def setUp(self):
        temporary = TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name).resolve()

    def test_unified_cli_starts_in_clean_launch_environment(self):
        script = Path(__file__).with_name("v24_unified_phase.py").resolve()
        result = subprocess.run([sys.executable, "-B", script, "--help"], cwd=self.root, env=ENV,
                                capture_output=True, text=True, check=True)
        self.assertIn("--server", result.stdout)
        self.assertEqual("", result.stderr)

    def test_publication_import_preserves_pinned_tools_precedence(self):
        script = Path(__file__).with_name("v24_unified_phase.py").resolve()
        pinned = self.root / "publisher-tools"
        pinned.mkdir()
        module = pinned / "bootstrap_conformance.py"
        module.write_bytes((script.parents[1] / module.name).read_bytes())
        package = pinned / "bootstrap"
        package.mkdir()
        for name in ("__init__.py", "seed_suite.py"):
            (package / name).write_bytes((script.parent / name).read_bytes())
        code = (
            "from v24_unified_phase import publish_step; "
            "import bootstrap_conformance; print(bootstrap_conformance.__file__)"
        )
        result = subprocess.run([sys.executable, "-B", "-c", code], cwd=self.root,
                                env=ENV | {"PYTHONPATH": f"{pinned}:{script.parent}"},
                                capture_output=True, text=True)
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertEqual(str(module), result.stdout.strip(), result.stderr)
        self.assertEqual("", result.stderr)

    def test_capacity_refuses_before_creating_run(self):
        output = self.root / "unstarted"
        plan = {"v24": {"cold_launch": {"directory_revision": V24_DIRECTORY}}}
        with patch("v24_cold_capacity.snapshot", return_value={"capacity_ready": False}):
            with self.assertRaisesRegex(BootstrapError, "deferred before Cargo"):
                prove(self.root, output, plan)
        self.assertFalse(output.exists())

    def test_cold_refuses_replayed_or_foreign_receipt(self):
        provenance = self.root / "live-capture-provenance.json"
        provenance.write_bytes(b"fresh stamp")
        stdout = self.root / "v24-unified-directory.stdout"
        for origin in ({"kind": "explicit-replay"}, {"kind": "fresh-clean-run", "receipt_sha256": "foreign"}):
            with self.subTest(origin=origin):
                stdout.write_text(json.dumps({"capture_origin": origin}), encoding="utf-8")
                with self.assertRaisesRegex(BootstrapError, "replayed or foreign"):
                    check_cold(self.root, self.root, provenance, stdout, {})

    def test_directory_refusal_requires_same_compiler_and_empty_logs(self):
        compiler = str(self.root / "measured-1-O0")
        passes = {"O0": [{"compiler": {"path": compiler}, "generation": 1}]}
        commands = []
        for label in REFUSALS:
            name = f"own-package-{label}-O0-1"
            commands.append({"name": name, "argv": [compiler, str(self.root / f"own-package-{label}/bootstrap_scalar")],
                             "exit": 1, "stdout_sha256": EMPTY_SHA256, "stderr_sha256": EMPTY_SHA256})
            for stream in ("stdout", "stderr"):
                (self.root / f"{name}.{stream}").touch()
        self.assertEqual(len(REFUSALS), check_directory_refusals(self.root, commands, passes))
        with self.assertRaisesRegex(BootstrapError, "missing directory refusal"):
            check_directory_refusals(self.root, commands[1:], passes)
        name = commands[0]["name"]
        (self.root / f"{name}.stderr").write_bytes(b"diagnostic")
        with self.assertRaisesRegex(BootstrapError, "invalid directory refusal"):
            check_directory_refusals(self.root, commands, passes)
