"""Development test against a real MCP daemon and fresh local signing keys."""
from copy import deepcopy
import os
from pathlib import Path
import sqlite3
import tempfile
import unittest

import mcp_e2e as m


@unittest.skipUnless(os.getenv("SERVER"), "set SERVER to a built llmlang-server")
class Authority(unittest.TestCase):
    def test_publication(self):
        from cryptography.exceptions import InvalidSignature
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
        import premise_authority as authority

        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            try:
                with m.server(Path(os.environ["SERVER"]), root / "state") as session:
                    work = m.create(session, "owner_development")
                    draft = session.call("apply_change_set", m.apply_request(
                        work["workspace_id"], work["revision"], "dev", m.first_operations(17, 17)))
                    events = authority.capture(session.client, draft["workspace_id"], draft["revision"])
            finally:
                m.shutdown_suite_daemons()
            key = Ed25519PrivateKey.generate()
            issuer = key.public_key().public_bytes_raw().hex()
            path = root / "owner.db"
            authority.initialize(path, [issuer], 1)
            claim, roles = authority.register(path, events)
            self.assertEqual(len(roles), 2)
            broken = deepcopy(events)
            broken[0][2]["run_ids"].pop()
            with self.assertRaises(ValueError):
                authority.register(path, broken)
            first, second = roles
            sig = key.sign(authority.ballot(claim, first, True)).hex()
            with self.assertRaises(InvalidSignature):
                authority.submit(path, claim, second, issuer, True, sig)
            authority.submit(path, claim, first, issuer, True, sig)
            with self.assertRaises(sqlite3.IntegrityError):
                authority.submit(path, claim, first, issuer, True, sig)
            self.assertFalse(authority.decide(path, claim, publish=True)["history"])
            authority.submit(path, claim, second, issuer, True,
                             key.sign(authority.ballot(claim, second, True)).hex())
            saved = authority.decide(path, claim, publish=True)
            rid = saved["published"]
            self.assertTrue(saved["history"][rid]["active"])
            authority.revoke(path, issuer)
            inactive = authority.decide(path, claim, publish=True)
            self.assertIsNone(inactive["published"])
            self.assertFalse(inactive["history"][rid]["active"])
            self.assertEqual(inactive["history"][rid]["receipt"], saved["history"][rid]["receipt"])
            with self.assertRaises(ValueError):
                authority.submit(path, claim, first, issuer, True, sig)


if __name__ == "__main__":
    unittest.main()
