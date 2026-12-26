"""Development integration test. Build llmlang-server with issuer-admission."""
import os
from pathlib import Path
import tempfile
import unittest

import mcp_e2e as m


@unittest.skipUnless(os.getenv("ISSUER_SERVER"), "set ISSUER_SERVER to opt-in server")
class Publication(unittest.TestCase):
    def test_revoke(self):
        import issuer_admission as owner
        from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

        with tempfile.TemporaryDirectory() as directory:
            state = Path(directory) / "private"
            key = Ed25519PrivateKey.generate()
            issuer = key.public_key().public_bytes_raw().hex()
            owner.initialize(state, [issuer], 1)
            exe = Path(os.environ["ISSUER_SERVER"])
            try:
                with m.server(exe, state, state_store="json") as client:
                    work = m.create(client, "admission_dev")
                    ops = m.first_operations(19, 19)[:-1]
                    ops[4]["name"] = "admission_dev.value"
                    draft = client.call("apply_change_set", m.apply_request(
                        work["workspace_id"], work["revision"], "dev", ops))
                    scope = m.scope(draft)
                    preview = client.call("verify_workspace", scope)
                    self.assertEqual(preview["report"]["report"]["status"], "VERIFIED")
                    decision = preview["issuer_admission"]
                    self.assertFalse(decision["closed"])
                    subject = decision["subject"]
                    self.assertEqual(len(subject["roles"]), 2)
                    for role in subject["roles"]:
                        bad = client.call("commit_workspace", scope, succeeds=False)
                        self.assertEqual(bad["code"], "AdmissionDenied")
                        self.assertFalse(list((state / "packages").rglob("package.json")))
                        sig = key.sign(owner.ballot(subject, role, True)).hex()
                        owner.submit(state, subject, role, issuer, True, sig)
                    with owner.transaction(state) as (db, _):
                        busy = client.call("commit_workspace", scope, succeeds=False)
                        self.assertEqual(busy["code"], "IoError")
                        self.assertEqual(busy["verification"]["report"]["report"]["status"], "VERIFIED")
                    self.assertEqual(client.call("inspect_spg", {})["packages"], [])
                    with owner.transaction(state) as (db, _):
                        db.execute("UPDATE votes SET signature=? WHERE role=?", ("00" * 64, role))
                    corrupt = client.call("commit_workspace", scope, succeeds=False)
                    self.assertEqual(corrupt["code"], "AdmissionDenied")
                    self.assertEqual(client.call("inspect_spg", {})["packages"], [])
                    with owner.transaction(state) as (db, _):
                        db.execute("UPDATE votes SET signature=? WHERE role=?", (sig, role))
                    result = client.call("commit_workspace", scope)
                    self.assertEqual(result["issuer_admission"]["claim"], decision["claim"])
                    build = dict(snapshot_id=result["snapshot_id"], target="linux-x86_64")
                    self.assertEqual(client.call("build_package", build)["verification_status"], "unchecked")
                    owner.revoke(state, issuer)
                    self.assertEqual(client.call("build_package", build, succeeds=False)["code"], "AdmissionDenied")
                m.stop_suite_daemon(state)
                with m.server(exe, state, state_store="json") as cold:
                    self.assertEqual(cold.call("build_package", build, succeeds=False)["code"], "AdmissionDenied")
                    self.assertEqual(cold.call("inspect_spg", dict(snapshot_id=result["snapshot_id"]))["name"],
                                     "admission_dev")
            finally:
                m.shutdown_suite_daemons()


if __name__ == "__main__":
    unittest.main()
