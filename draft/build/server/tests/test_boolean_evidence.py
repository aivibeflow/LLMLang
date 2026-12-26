"""Development controls, independent of archived service subjects."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import unittest

SERVER = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SERVER))
import boolean_evidence as api


class TestEvidence(unittest.TestCase):
    def test_cli_and_api(self):
        pin = api.Subject("1", *(c * 64 for c in "abcde"))
        query = api.Query(("p",), ("p", ("not", "p")))
        wire = "(declare-const p Bool)\n(assert p)\n(assert (not p))"
        self.assertEqual(query.export(), wire)
        key = hashlib.sha256(json.dumps([api.PROOF, "1", "a"*64, wire],
                                        separators=(",", ":")).encode()).hexdigest()
        proof = key.encode() + bytes([0, 1])
        req = dict(profile=api.PROFILE, evidence=api.PROOF, expected=vars(pin),
                   subject=vars(pin), wire=wire, payload=list(proof), rows=2)
        args = [sys.executable, "-B", SERVER / "mcp_client.py", "--boolean-evidence", "check", "-"]
        for raw, status in [(json.dumps(req), "unsat"), (json.dumps(dict(req, rows=1)), "limit"),
                            (json.dumps(dict(req, payload=list(proof[:-1]))), "invalid"),
                            ('{"rows":2,' + json.dumps(req)[1:], "unsupported")]:
            result = subprocess.run(args, input=raw, text=True, capture_output=True, timeout=5)
            self.assertEqual(result.returncode, int(status != "unsat"))
            self.assertEqual(json.loads(result.stdout)["status"], status)
        self.assertEqual(api.inspect(query, pin, pin, api.PROOF, proof)["status"], "unsat")
        self.assertEqual(api.inspect(query, pin, pin, api.PROOF, proof,
                                     cancelled=lambda: True)["status"], "cancelled")
        self.assertEqual(api.inspect(query, pin, pin, api.PROOF, proof,
                                     wire="(assert false)")["status"], "stale")

    def test_model_and_limits(self):
        pin = api.Subject("1", *(c * 64 for c in "abcde"))
        q = api.parse("(declare-const x Bool)(assert (=> x false))")
        for x, status in [(True, "invalid"), (False, "sat"), (0, "invalid")]:
            self.assertEqual(api.inspect(q, pin, pin, api.MODEL, {"x": x})["status"], status)
        for bad in ("(assert (and true))", "(assert missing)", "(assert true)(check-sat)",
                    "(assert true);", "(assert true)\x0b", "(declare-const true Bool)(assert true)"):
            with self.assertRaises(api.Unsupported):
                api.parse(bad)
        for bad in (" " * 8193, "(assert " + "(not " * 65 + "true" + ")" * 66,
                    "(assert true)" * 257):
            with self.assertRaises(api.Limit):
                api.parse(bad)


if __name__ == "__main__":
    unittest.main()
