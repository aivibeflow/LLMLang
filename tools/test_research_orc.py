"""Exercise RT-13 input pinning independently of the PR's commit history and LLVM."""

import importlib.util
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch


ROOT = Path(__file__).resolve().parents[1]
STUDY = ROOT / "research/compiler-and-translation/RT-13/MODE-ORC-REGISTERED-ORIGINS-01"
SPEC = importlib.util.spec_from_file_location("orc_replay", STUDY / "check.py")
orc = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(orc)


class ORCReplayTests(unittest.TestCase):
    def test_registry_is_historical_but_replay_sources_are_exact(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)

            def git(*args):
                return subprocess.check_output(["git", "-C", root, *args], text=True).strip()

            source = orc.ORC / "orc.cpp"
            registry = b'{"version":1}\n'
            for path, payload in [(orc.REGISTRY, registry), (source, b"source\n")]:
                (root / path).parent.mkdir(parents=True)
                (root / path).write_bytes(payload)
            git("init", "-q")
            git("add", "--", str(orc.REGISTRY), str(source))
            git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.org",
                "-c", "commit.gpgsign=false", "commit", "-qm", "Pinned inputs")
            with patch.object(orc, "BASE", git("rev-parse", "HEAD")):
                (root / orc.REGISTRY).write_bytes(b'{"version":2}\n')
                self.assertEqual(orc.pin_input(root, orc.REGISTRY), {
                    "git_blob": git("rev-parse", f"HEAD:{orc.REGISTRY}"), **orc.fingerprint(registry)
                })
                self.assertEqual(orc.pin_input(root, source)["bytes"], 7)
                (root / source).write_bytes(b"edited\n")
                with self.assertRaisesRegex(ValueError, "changed ORC replay input"):
                    orc.pin_input(root, source)

    def test_archived_registration_sessions_match_the_observations(self):
        result = subprocess.check_output([sys.executable, "-B", STUDY / "compare.py",
                                          STUDY / "replay-37.json", STUDY / "replay-91.json"])
        self.assertEqual(result, (STUDY / "evidence.json").read_bytes())
