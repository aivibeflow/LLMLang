"""Registered live collection only. Use after publication of the exact commit."""
import json
import os
from pathlib import Path
import platform
import sqlite3
import subprocess
import sys
import tempfile
import time
from hashlib import sha256

import cryptography
from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / "draft/build/server/tests"))
import mcp_e2e as m
import premise_authority as a


def collect(out, tmp):
    server = Path(os.environ["SERVER"]).resolve()
    boogie = Path(os.environ["BOOGIE"]).resolve()
    solver = Path(os.environ["Z3"]).resolve()
    capture = HERE.parents[1] / "RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
    os.environ.update(LLMLANG_REAL_BOOGIE=str(boogie), BOOGIE=str(capture),
                      LLMLANG_BPL_CAPTURE=str(tmp), LC_ALL="C")
    out["tools"] = {p.name: sha256(p.read_bytes()).hexdigest() for p in (server, boogie, solver)}
    out["versions"] = [platform.python_version(), sqlite3.sqlite_version, cryptography.__version__]
    fixtures = json.loads((HERE / "operations.json").read_text())
    inputs = out["inputs"] = {}
    for name, ops in fixtures.items():
        row = inputs[name] = {}
        with m.server(server, tmp / name) as session:
            work = row["create"] = m.create(session, name)
            req = row["request"] = m.apply_request(work["workspace_id"], work["revision"], name, ops)
            draft = row["apply"] = session.call("apply_change_set", req)
            row["events"] = a.capture(session.client, draft["workspace_id"], draft["revision"])
        m.stop_suite_daemon(tmp / name)
    out["queries"] = {f.stem: f.read_text() for f in tmp.glob("*.bpl")}
    keys = [Ed25519PrivateKey.generate() for _ in range(3)]
    signers = {k.public_key().public_bytes_raw().hex(): k for k in keys}
    A, B, C = out["issuers"] = sorted(signers)
    logs = out["logs"] = []
    for quorum in (1, 2):
        db = tmp / f"authority-{quorum}"
        a.initialize(db, sorted(signers), quorum)
        roster = {n: a.register(db, x["events"]) for n, x in inputs.items()}
        log = []
        logs.append(log)

        def vote(n, key, approval=True, stale=False):
            claim, roles = roster[n]
            for oid in sorted(roles):
                signed = roster["chain" if n == "direct" else "direct"][0] if stale else claim
                sig = signers[key].sign(a.ballot(signed, oid, approval)).hex()
                try:
                    a.submit(db, claim, oid, key, approval, sig)
                    status = "stored"
                except InvalidSignature:
                    status = "invalid"
                log.append(["vote", n, claim, oid, key, approval, sig, status])

        def observe(phase, publish=()):
            for n, (claim, _) in roster.items():
                write = n in publish
                log.append([phase, n, claim, write, a.decide(db, claim, publish=write)])

        observe("missing", roster)
        for n in roster:
            vote(n, A, stale=True)
        observe("stale", roster)
        for n in roster:
            vote(n, B if n == "other" else A)
        observe("one")
        for n in roster:
            vote(n, C if n == "other" else B)
        observe("preview")
        observe("early", ("direct", "other"))
        a.revoke(db, A)
        log.append(["revoke", A])
        observe("withdrawn", roster)
        for n in ("direct", "chain"):
            vote(n, C)
        observe("replacement", roster)
        vote("chain", B, False)
        observe("objection", roster)
        observe("readback")


if __name__ == "__main__":
    sha, path = sys.argv[1:]
    if subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != sha or \
            subprocess.check_output(["git", "status", "--porcelain"]):
        raise SystemExit("expected a clean published commit")
    start = time.monotonic()
    data = dict(revision=sha)
    with open(path, "x") as raw, tempfile.TemporaryDirectory() as directory:
        try:
            collect(data, Path(directory))
        finally:
            m.shutdown_suite_daemons()
            data["seconds"] = time.monotonic() - start
            json.dump(data, raw, indent=2)
