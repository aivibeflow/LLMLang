"""Check exact transport and fail-closed behavior of the package replay."""

from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from bootstrap import package_replay as replay


class ReplayControls(unittest.TestCase):
    def test_replay_passes_pinned_bytes_in_order_and_returns_kernel_stdout(self):
        package = replay.FIXTURE / "scalar_bridge_fixture"
        responses = [
            subprocess.CompletedProcess([], 0, b"", b""),
            subprocess.CompletedProcess([], 0, b"", b""),
            subprocess.CompletedProcess([], 0, b"pub fn scalar() {}\n", b""),
        ]
        reader, kernel = Path("/reader"), Path("/kernel")
        indexes = []
        artifacts = iter(responses)

        def run_child(argv, **_options):
            if argv[0] == reader:
                indexes.append(argv[2].read_bytes())
            return next(artifacts)

        with patch.object(replay.subprocess, "run", side_effect=run_child) as run:
            self.assertEqual(replay.replay(package, reader, kernel), responses[-1].stdout)
        self.assertEqual([call.args[0][:2] for call in run.call_args_list],
                         [[reader, "functions"], [reader, "function_signatures"], [kernel]])
        self.assertEqual(indexes, [(package / f"{table}.index.json").read_bytes() for table in replay.TABLES])
        self.assertEqual([call.kwargs["input"] for call in run.call_args_list],
                         [(package / f"{table}.dump").read_bytes() for table in replay.TABLES]
                         + [(replay.FIXTURE / "compute.ls1").read_bytes()])

    def test_reader_failure_prevents_kernel_execution(self):
        package = replay.FIXTURE / "scalar_bridge_fixture"
        with patch.object(replay.subprocess, "run", return_value=subprocess.CompletedProcess(
            [], 1, b"", b"",
        )) as run:
            with self.assertRaisesRegex(replay.ReplayError, "^ReaderFailed: functions: exited with status 1$"):
                replay.replay(package, Path("/reader"), Path("/kernel"))
        self.assertEqual(run.call_count, 1)

    def test_kernel_rejection_cannot_release_partial_rust(self):
        with patch.object(replay.subprocess, "run", return_value=subprocess.CompletedProcess(
            [], 1, b"partial", b"",
        )):
            with self.assertRaisesRegex(replay.ReplayError, "^KernelFailed: unexpected output$"):
                replay.invoke("KernelFailed", [Path("/kernel")], b"LS1", silent=False)

    def test_unpinned_package_never_reaches_reader(self):
        with tempfile.TemporaryDirectory() as directory, patch.object(replay.subprocess, "run") as run:
            with self.assertRaisesRegex(replay.ReplayError, f"^{replay.PACKAGE_MISMATCH}$"):
                replay.replay(Path(directory), Path("/reader"), Path("/kernel"))
        run.assert_not_called()
