"""One registered collection after publication. All authority keys are ephemeral."""
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import sqlite3
import subprocess
import sys
import tempfile
import time

import cryptography
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[3] / "draft/build/server/tests"))
import mcp_e2e as m
import issuer_admission as admin


def exercise(root, server, result, threshold, cold):
    inputs = json.loads((HERE / "cases.json").read_text())
    private = [Ed25519PrivateKey.generate() for _ in range(3)]
    signers = {key.public_key().public_bytes_raw().hex(): key for key in private}
    a, b, c = sorted(signers)
    result["policy"] = admin.initialize(root, sorted(signers), threshold)
    result["restart"] = cold
    log = result["events"] = []
    published = {}

    def connect(restart=False):
        if restart:
            m.stop_suite_daemon(root)
        return m.server(server, root, state_store="json")

    def call(name, args):
        event = [name, args]
        log.append(event)
        reply = client.client.call_tool(name, args)
        body = json.loads(reply["content"][0]["text"])
        if not reply["isError"] and body != reply["structuredContent"]:
            raise ValueError("different MCP payloads")
        event.extend([reply["isError"], body])
        return body

    def sign(subject, role, issuer, approve):
        sig = signers[issuer].sign(admin.ballot(subject, role, approve)).hex()
        admin.submit(root, subject, role, issuer, approve, sig)
        log.append(["vote", admin.digest(subject), role, issuer, approve, sig])

    def build(snapshot):
        reply = call("build_package", dict(snapshot_id=snapshot, target="linux-x86_64"))
        if "artifact" in reply:
            log.append(["artifact", sha256(Path(reply["artifact"]).read_bytes()).hexdigest()])

    for name in ("single", "dependent", "control", "objected", "stale", "pending"):
        with connect() as client:
            log.append(["preview-pid", m.SUITE_DAEMONS[str(root.resolve())]["pid"]])
            work = call("create_package", dict(name=name, language_version="0.1.0.0.0"))
            draft = call("apply_change_set", m.apply_request(
                work["workspace_id"], work["revision"], name, inputs["packages"][name]))
            scope = m.scope(draft)
            initial = call("verify_workspace", scope)
            subject = initial["issuer_admission"]["subject"]
            leaf = draft["identities"]["add"]
            obligations = subject["source"]["tables"]["verification_obligations"]
            for role in subject["roles"]:
                shared = name in ("single", "dependent", "pending") and obligations[role]["caller_impl_hash"] == leaf
                sign(subject, role, a if shared else b, True)
                sign(subject, role, c, True)
            if name == "objected":
                sign(subject, subject["roles"][0], b, False)
            call("verify_workspace", scope)
            if name == "stale":
                draft = call("apply_change_set", m.apply_request(
                    draft["workspace_id"], draft["revision"], "edit", inputs["edit"]))
                scope = m.scope(draft)
            if name == "pending":
                admin.revoke(root, a)
                log.append(["revoke", a])
        with connect(cold) as client:
            log.append(["commit-pid", m.SUITE_DAEMONS[str(root.resolve())]["pid"]])
            commit = call("commit_workspace", scope)
            if "snapshot_id" in commit:
                sid = published[name] = commit["snapshot_id"]
                uri = f'llmlang://workspace/{scope["workspace_id"]}/verification/{scope["expected_revision"]}'
                log.append(["resource", uri, m.read_object(client, uri)])
                call("inspect_spg", dict(snapshot_id=sid))
                build(sid)
            call("inspect_spg", {})
            log.append(["packages", sorted(str(p.relative_to(root)) for p in
                                          (root / "packages").rglob("package.json"))])
    for restart in (False, True):
        with connect(restart) as client:
            log.append(["readback-pid", m.SUITE_DAEMONS[str(root.resolve())]["pid"]])
            for name in ("single", "dependent", "control"):
                build(published[name])
            call("inspect_spg", {})
    m.stop_suite_daemon(root)
    with admin.transaction(root) as (db, _):
        result["votes"] = db.execute("SELECT * FROM votes ORDER BY rowid").fetchall()
        result["revoked"] = db.execute("SELECT * FROM revoked ORDER BY rowid").fetchall()


def run(sha, path):
    if subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() != sha or \
            subprocess.check_output(["git", "status", "--porcelain"]):
        raise SystemExit("expected clean published protocol SHA")
    server = Path(os.environ["SERVER"]).resolve()
    boogie = Path(os.environ["BOOGIE"]).resolve()
    z3 = Path(os.environ["Z3"]).resolve()
    capture = HERE.parents[1] / "RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
    if "LLMLANG_FIXED_TOOLCHAIN_CACHE" in os.environ:
        raise SystemExit("unset native cache")
    data = dict(revision=sha, trials=[], versions=[platform.python_version(), cryptography.__version__,
                sqlite3.sqlite_version], tools={p.name: sha256(p.read_bytes()).hexdigest()
                                              for p in (server, boogie, z3)})
    start = time.monotonic()
    with tempfile.TemporaryDirectory() as temp, open(path, "x") as raw:
        os.environ.update(BOOGIE=str(capture), LLMLANG_REAL_BOOGIE=str(boogie),
                          LLMLANG_BPL_CAPTURE=temp, LC_ALL="C")
        try:
            for threshold in (1, 2):
                for restart in (False, True):
                    trial = {}
                    data["trials"].append(trial)
                    exercise(Path(temp) / f"trial-{threshold}-{int(restart)}", server,
                             trial, threshold, restart)
        finally:
            try:
                m.shutdown_suite_daemons()
            finally:
                data["seconds"] = time.monotonic() - start
                data["queries"] = {p.stem: p.read_text() for p in Path(temp).glob("*.bpl")}
                json.dump(data, raw, indent=2)


if __name__ == "__main__":
    run(*sys.argv[1:])
