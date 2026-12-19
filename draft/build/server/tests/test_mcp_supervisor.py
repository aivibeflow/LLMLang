"""Check release validation and retry behavior for the MCP supervisor."""

from contextlib import contextmanager
import fcntl
import json
import os
from pathlib import Path
import selectors
import subprocess
import sys
from tempfile import TemporaryDirectory
import threading
import unittest
from unittest.mock import Mock, patch

SERVER = Path(__file__).resolve().parents[1]
if str(SERVER) not in sys.path:
    sys.path.insert(0, str(SERVER))

from draft.build.server import mcp_supervisor


class ProtocolTest(unittest.TestCase):
    def test_prompts_follow_the_selected_daemon(self):
        supervisor = mcp_supervisor.Supervisor.__new__(mcp_supervisor.Supervisor)
        supervisor.current_version = Mock(return_value="v12")
        for capabilities in ({"prompts": {}}, {}):
            supervisor.child = Mock(server={"capabilities": capabilities})
            supervisor.session = "new"
            hello = supervisor.dispatch("initialize", {})
            self.assertEqual("prompts" in hello["capabilities"], "prompts" in capabilities)

    def test_supervisor_tool_error_keeps_json_text_and_metadata_in_sync(self):
        error = {"code": "UpgradeInProgress", "message": "Upgrade in progress"}
        result = mcp_supervisor.tool_result(error, is_error=True)
        self.assertTrue(result["isError"])
        self.assertNotIn("structuredContent", result)
        self.assertEqual(json.loads(result["content"][0]["text"]), error)
        self.assertEqual(result["_meta"]["llmlang/toolError"], error)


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
    def test_historical_upgrade_cannot_treat_unified_data_as_an_empty_catalog(self):
        supervisor = mcp_supervisor.Supervisor.__new__(mcp_supervisor.Supervisor)
        supervisor.command = Mock()
        for filename in ("state.pb", "pending.pb"):
            with self.subTest(filename=filename), TemporaryDirectory() as directory:
                root = Path(directory)
                mcp_supervisor.require_release_catalog(root)
                (root / filename).write_bytes(b"unified")
                for route in ((11, 12), (12, 12)):
                    with self.assertRaises(mcp_supervisor.UpgradeError) as caught:
                        supervisor.prepare_release("v12", root, route)
                    self.assertEqual(caught.exception.code, "UnsupportedUpgrade")
                supervisor.command.assert_not_called()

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


@unittest.skipUnless(sys.platform == "linux" and hasattr(os, "pidfd_open"), "requires Linux pidfds")
class StopDaemonIdentityTest(unittest.TestCase):
    @contextmanager
    def lock_holder(self, root):
        script = """
import fcntl
from pathlib import Path
import signal
import sys
import time

root = Path(sys.argv[1])

def shutdown(*_):
    (root / "endpoint").unlink()
    time.sleep(0.1)
    sys.exit(0)

with (root / "lock").open("a") as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    signal.signal(signal.SIGTERM, shutdown)
    print("ready", flush=True)
    signal.pause()
"""
        with subprocess.Popen([sys.executable, "-c", script, str(root)], stdout=subprocess.PIPE,
                              text=True) as child:
            try:
                with selectors.DefaultSelector() as selector:
                    selector.register(child.stdout, selectors.EVENT_READ)
                    self.assertTrue(selector.select(5), "lock holder did not start")
                self.assertEqual(child.stdout.readline(), "ready\n")
                stat = Path(f"/proc/{child.pid}/stat").read_text()
                # The command name is parenthesized and can contain spaces.
                start_ticks = int(stat.rsplit(")", 1)[1].split()[19])
                yield child, {
                    "url": "http://127.0.0.1:8765/mcp",
                    "pid": child.pid,
                    "token": None,
                    "store": "json",
                    "process_start_ticks": start_ticks,
                    "boot_id": Path("/proc/sys/kernel/random/boot_id").read_text().strip(),
                }
            finally:
                if child.poll() is None:
                    child.kill()
                    child.wait(timeout=5)

    def test_refuses_to_signal_pid_when_endpoint_identity_does_not_match(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            endpoint_path = root / "endpoint"
            with self.lock_holder(root) as (child, endpoint):
                stale_fields = {
                    "process_start_ticks": endpoint["process_start_ticks"] + 1,
                    "boot_id": "00000000-0000-0000-0000-000000000000",
                }
                for field, stale in stale_fields.items():
                    with self.subTest(field=field):
                        endpoint_path.write_text(json.dumps({**endpoint, field: stale}))
                        # Simulate the original process having passed the liveness
                        # check before its PID was assigned to this child.
                        with patch.object(mcp_supervisor, "endpoint_alive", return_value=True):
                            with self.assertRaises(TimeoutError):
                                mcp_supervisor.stop_daemon(root, timeout=0.1)
                        self.assertIsNone(child.poll())
                        self.assertTrue(endpoint_path.exists())

    def test_refuses_to_signal_live_legacy_endpoint_without_identity(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            endpoint_path = root / "endpoint"
            with self.lock_holder(root) as (child, endpoint):
                for field in ("process_start_ticks", "boot_id"):
                    with self.subTest(field=field):
                        legacy = dict(endpoint)
                        del legacy[field]
                        endpoint_path.write_text(json.dumps(legacy))
                        with self.assertRaises(mcp_supervisor.UpgradeError) as caught:
                            mcp_supervisor.stop_daemon(root, timeout=0.1)
                        self.assertEqual(caught.exception.code, "InvalidState")
                        self.assertIsNone(child.poll())
                        self.assertTrue(endpoint_path.exists())

    def test_matching_endpoint_stops_process_and_waits_for_catalog_lock(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            endpoint_path = root / "endpoint"
            with self.lock_holder(root) as (child, endpoint):
                endpoint_path.write_text(json.dumps(endpoint))
                mcp_supervisor.stop_daemon(root, timeout=3)
                self.assertFalse(endpoint_path.exists())
                with (root / "lock").open("rb") as lock:
                    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
                self.assertEqual(child.wait(timeout=3), 0)


if __name__ == "__main__":
    unittest.main()
