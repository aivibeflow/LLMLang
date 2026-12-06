"""Check release manifest validation for the MCP supervisor."""

from pathlib import Path
import sys
import unittest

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


if __name__ == "__main__":
    unittest.main()
