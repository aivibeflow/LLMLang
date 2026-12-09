"""Exercise the passive cold-launch resource checks without starting Cargo."""

from pathlib import Path
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import patch

from v24_cold_capacity import GIB, snapshot


class ColdCapacityTest(unittest.TestCase):
    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        self.proc, self.cgroup = root / "proc", root / "cgroups"
        self.proc.mkdir()
        self.cgroup.mkdir()
        self.output = root / "unstarted"
        (self.proc / "meminfo").write_text(f"MemAvailable: {5 * GIB // 1024} kB\n")

    def snapshot(self, free):
        with patch("v24_cold_capacity.shutil.disk_usage", return_value=SimpleNamespace(free=free)):
            info = snapshot(self.output, proc=self.proc, cgroup=self.cgroup)
        self.assertFalse(self.output.exists())
        return info

    def test_exact_floors_pass(self):
        self.assertTrue(self.snapshot(2 * GIB)["capacity_ready"])

    def test_target_shortfall_reports_without_building(self):
        self.assertEqual(self.snapshot(2 * GIB - 1)["blocked_by"], ["target volume free space below 2 GiB"])

    def test_cgroup_budget_is_checked(self):
        (self.proc / "self").mkdir()
        (self.proc / "self/cgroup").write_text("0::/delegated\n")
        group = self.cgroup / "delegated"
        group.mkdir()
        (group / "memory.max").write_text(str(6 * GIB))
        (group / "memory.current").write_text(str(2 * GIB))
        info = self.snapshot(2 * GIB)
        self.assertEqual(info["available_ram_bytes"], 4 * GIB)
        self.assertEqual(info["blocked_by"], ["available RAM below 5 GiB"])

    def test_competing_compiler_blocks(self):
        process = self.proc / "123"
        process.mkdir()
        (process / "comm").write_text("rustc\n")
        info = self.snapshot(3 * GIB)
        self.assertEqual(info["competing_processes"], [{"pid": 123, "command": "rustc"}])
        self.assertFalse(info["capacity_ready"])
