"""Exercise only supported package operations. Record the ordinary transport payloads."""

import json
import os
import shutil
import sys
import tempfile
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
import mcp_e2e as m


def collect(temp, out):
    server = Path(os.environ["SERVER"])
    solver = Path(shutil.which("z3"))
    boogie = Path(shutil.which("boogie"))
    selector = temp / "checker"
    selector.symlink_to(solver)
    capture = HERE.parents[1] / "RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
    os.environ.update(
        Z3=str(selector),
        BOOGIE=str(capture),
        LLMLANG_REAL_BOOGIE=str(boogie),
        LLMLANG_BPL_CAPTURE=str(temp),
        LC_ALL="C",
    )
    out["tools"] = {p.name: sha256(p.read_bytes()).hexdigest() for p in (server, solver, boogie)}

    def call(key, tool, args, ok=True):
        event = out[key] = dict(tool=tool, args=args)
        event["result"] = client.call(tool, args, succeeds=ok)
        return event["result"]

    def publish(prefix, value):
        work = call(
            prefix + "create",
            "create_package",
            dict(name="issuer_fixture", language_version="0.1.0.0.0"),
        )
        draft = call(
            prefix + "apply",
            "apply_change_set",
            m.apply_request(
                work["workspace_id"],
                work["revision"],
                "single-exact-call",
                m.first_operations(value, value),
            ),
        )
        call(prefix + "preview", "verify_workspace", m.scope(draft))
        return call(prefix + "publish", "commit_workspace", m.scope(draft))

    with m.server(server, temp / "alternate") as client:
        alt = publish("alt_", 43)
    with m.server(server, temp / "primary") as client:
        out["surface"] = client.request("tools/list")
        first = publish("", 42)
        addr = dict(snapshot_id=first["snapshot_id"])
        call("original", "inspect_spg", addr)
        call("conflict", "import_package", dict(path=alt["package_path"]), False)
        old = call("open", "open_workspace", addr)
        new = call(
            "edit",
            "apply_change_set",
            m.apply_request(
                old["workspace_id"],
                old["revision"],
                "version-only",
                [dict(op="set_version", version="1.0.1", expected_version="1.0.0")],
            ),
        )
        call("stale", "commit_workspace", m.scope(old), False)
        selector.unlink()
        call("missing", "commit_workspace", m.scope(new), False)
        selector.symlink_to(solver)
        final = call("restore", "commit_workspace", m.scope(new))
        call("current", "inspect_spg", dict(snapshot_id=final["snapshot_id"]))
        call("history", "inspect_spg", addr)
    out["queries"] = {p.stem: p.read_text() for p in temp.glob("*.bpl")}


if __name__ == "__main__":
    data = {}
    with tempfile.TemporaryDirectory() as scratch:
        try:
            collect(Path(scratch), data)
        finally:
            m.shutdown_suite_daemons()
            Path(sys.argv[1]).write_text(json.dumps(data, sort_keys=True, indent=2) + "\n")
