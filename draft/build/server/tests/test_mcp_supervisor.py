"""Check release validation and retry behavior for the MCP supervisor."""

import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import threading
import unittest
from unittest.mock import Mock, patch

SERVER = Path(__file__).resolve().parents[1]
if str(SERVER) not in sys.path:
    sys.path.insert(0, str(SERVER))

from draft.build.server import mcp_supervisor


class ReleaseCommandTest(unittest.TestCase):
    def test_builds_the_state_dir_command_for_a_valid_release(self):
        command = mcp_supervisor.release_command(
            {"binary": "/opt/llmlang/llmlang-server", "state_format": 12}, Path("/srv/state"))
        self.assertEqual(command, ["/opt/llmlang/llmlang-server", "--state-dir", "/srv/state"])

    def test_rejects_a_relative_binary_path(self):
        with self.assertRaises(mcp_supervisor.UpgradeError) as caught:
            mcp_supervisor.release_command({"binary": "llmlang-server"}, Path("/srv/state"))
        self.assertEqual(caught.exception.code, "InvalidRelease")

    def test_rejects_the_backend_release_field(self):
        release = {"binary": "/opt/llmlang/llmlang-server", "backend": "/opt/llmlang/legacy-verifier"}
        with self.assertRaises(mcp_supervisor.UpgradeError) as caught:
            mcp_supervisor.release_command(release, Path("/srv/state"))
        self.assertEqual(caught.exception.code, "InvalidRelease")
        self.assertIn("backend", str(caught.exception))



class SharedJournalTest(unittest.TestCase):
    def test_second_supervisor_uses_the_first_supervisors_selected_release(self):
        with TemporaryDirectory() as directory:
            root = Path(directory) / "state"
            with patch.object(mcp_supervisor.Supervisor, "start_child") as start:
                first = mcp_supervisor.Supervisor(root, {"initial_version": "v11", "releases": {}})
                first.close()
                second = mcp_supervisor.Supervisor(root, {"initial_version": "v12", "releases": {}})
                second.close()

            self.assertEqual(second.current_version(), "v11")
            self.assertEqual(start.call_count, 2)
            start.assert_called_with("v11", root)


class UpgradeRetryTest(unittest.TestCase):
    def test_reuses_operation_committed_while_acquiring_lock(self):
        supervisor = mcp_supervisor.Supervisor.__new__(mcp_supervisor.Supervisor)
        supervisor.lock = threading.Lock()
        operation = {
            "operation_id": "first", "requested_version": "v12",
            "version": "v12", "idempotency_key": "retry", "status": "succeeded",
        }
        supervisor.load_journal = Mock(side_effect=[
            {"version": "v12", "pending": None, "operations": {}},
            {"version": "v12", "pending": None, "operations": {"first": operation}},
        ])
        supervisor.acquire_upgrade = Mock()
        supervisor.release_upgrade = Mock()
        supervisor.save = Mock()

        result = supervisor.upgrade({"version": "v12", "idempotency_key": "retry"})

        self.assertEqual(result["operation_id"], "first")
        supervisor.save.assert_not_called()
        supervisor.release_upgrade.assert_called_once_with()

    def test_does_not_repeat_tool_call_after_transport_timeout(self):
        supervisor = mcp_supervisor.Supervisor.__new__(mcp_supervisor.Supervisor)
        supervisor.child = Mock()
        supervisor.child.request.side_effect = TimeoutError("response timed out")
        supervisor.pending_now = Mock(return_value=False)
        supervisor.heal = Mock(return_value=True)

        request = {"name": "create_package", "arguments": {"name": "example"}}
        result = supervisor.forward("tools/call", request)

        self.assertTrue(result["isError"])
        self.assertEqual(json.loads(result["content"][0]["text"])["code"], "RequestOutcomeUnknown")
        supervisor.child.request.assert_called_once_with("tools/call", **request)


if __name__ == "__main__":
    unittest.main()
