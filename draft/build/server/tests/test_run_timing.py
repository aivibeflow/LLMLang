"""Check timing journal persistence and nested wall-time accounting."""

from contextlib import redirect_stderr
from io import StringIO
import json
import os
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from draft.build.server import run_timing


class RunTimingTest(unittest.TestCase):
    def test_records_failure_and_retains_completed_steps(self):
        with TemporaryDirectory() as directory:
            with patch.dict("os.environ", {"LLMLANG_TIMING_DIR": directory}):
                with self.assertRaisesRegex(RuntimeError, "test failure"):
                    with run_timing.run("fixture"):
                        with run_timing.step("scenario", "completed"):
                            pass
                        with run_timing.step("scenario", "failed"):
                            raise RuntimeError("test failure")
            journal, = Path(directory).glob("*.jsonl")
            rows = [json.loads(line) for line in journal.read_text().splitlines()]

        self.assertEqual([(row["step"], row.get("status")) for row in rows], [
            ("fixture", None), ("completed", "passed"), ("failed", "failed"),
            ("fixture", "failed"), ("fixture", "failed"),
        ])
        self.assertEqual(sum(rows[-1]["exclusive_ns"].values()), rows[-1]["elapsed_ns"])

    def test_interleaved_record_fails_without_changing_the_journal(self):
        # The storage row in job 160841120019 was interrupted at start_ns.
        with TemporaryDirectory() as directory:
            path = Path(directory) / "timings.jsonl"
            path.write_bytes(
                b'{"category":"start"}\n'
                b'{"category":"storage","start_ns"{"category":"mcp-stage"}\n'
                b':215434476692,"status":"aggregate"}\n'
            )
            original = path.read_bytes()
            with self.assertRaisesRegex(ValueError, r"timings.jsonl:2: Expecting"):
                run_timing.summarize(path)
            self.assertEqual(path.read_bytes(), original)

    def test_incomplete_journal_cannot_receive_a_summary(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "timings.jsonl"
            for data, reason in [
                (b'{"category":"start"}', "unterminated"),
                (b'{"category":"start"}\n', "missing suite"),
                (b'null\n', "expected a timing record"),
            ]:
                with self.subTest(reason=reason):
                    path.write_bytes(data)
                    with self.assertRaisesRegex(ValueError, reason):
                        run_timing.summarize(path)
                    self.assertEqual(path.read_bytes(), data)

    def test_broken_journal_fails_success_and_preserves_command_failure(self):
        with TemporaryDirectory() as directory, patch.dict(os.environ, {
            "LLMLANG_TIMING_DIR": directory, run_timing.JOURNAL: "outer",
        }):
            with self.assertRaisesRegex(ValueError, r"[.]jsonl:2:"):
                with run_timing.run("success"):
                    with open(os.environ[run_timing.JOURNAL], "ab") as journal:
                        journal.write(b'{\n')
            self.assertEqual(os.environ[run_timing.JOURNAL], "outer")
            errors = StringIO()
            with redirect_stderr(errors), self.assertRaises(SystemExit) as failure:
                with run_timing.run("failure"):
                    with open(os.environ[run_timing.JOURNAL], "ab") as journal:
                        journal.write(b'{\n')
                    raise SystemExit(17)
            self.assertEqual(failure.exception.code, 17)
            self.assertIn("Cannot summarize timing report", errors.getvalue())
            self.assertEqual(os.environ[run_timing.JOURNAL], "outer")

    def test_accounts_for_overlapping_steps_once(self):
        with TemporaryDirectory() as directory:
            path = Path(directory) / "fixture.jsonl"
            path.touch()
            for category, name, start, elapsed in [
                ("suite", "fixture", 100, 100),
                ("mcp", "commit_workspace", 105, 90),
                ("mcp-stage", "commit_workspace/verify revision", 115, 65),
                ("generator", "function obligations", 116, 3),
                ("solver", "Boogie and Z3", 120, 40),
                ("solver", "Boogie and Z3", 150, 25),
            ]:
                run_timing.write(path, {
                    "category": category, "step": name, "start_ns": start,
                    "elapsed_ns": elapsed, "status": "passed",
                })
            run_timing.summarize(path)
            summary = json.loads(path.read_text().splitlines()[-1])

        self.assertEqual(summary["exclusive_ns"], {
            "other": 10, "mcp/commit_workspace": 25, "solver/Boogie and Z3": 55,
            "mcp-stage/commit_workspace/verify revision": 7,
            "generator/function obligations": 3,
        })
        self.assertEqual(summary["steps"]["solver/Boogie and Z3"], {"count": 2, "elapsed_ns": 65})
        self.assertEqual(summary["steps"]["mcp-stage/commit_workspace/verify revision"],
                         {"count": 1, "elapsed_ns": 65})
