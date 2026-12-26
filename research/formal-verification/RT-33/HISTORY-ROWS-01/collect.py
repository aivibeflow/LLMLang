"""One authorized pass only. No RPC retries or implicit fallback."""
import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from boolean_replay_target import PACKAGES, SOURCE, TYPED, Subject, connect_http, daemon, verify_replay


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def main(pin, out):
    if ROOT != Path.cwd() or git("rev-parse", "HEAD") != pin or git("status", "--porcelain"):
        raise ValueError("wrong checkout")
    if not __debug__ or sys.version_info[:3] != (3, 12, 16):
        raise ValueError("wrong Python")
    manifest = json.loads((HERE / "manifest.json").read_text())
    for path, tree in manifest["inputs"].items():
        if git("rev-parse", "HEAD:" + path) != tree:
            raise ValueError(path)
    subprocess.run(["sha256sum", "--quiet", "-c", HERE / "dev/dependencies.sha256"], check=True)
    for name, path in manifest["environment"].items():
        if Path(os.environ[name]).resolve() != (ROOT / path).resolve():
            raise ValueError(name)
    executable = ROOT / manifest["binary"]
    with executable.open("rb") as binary:
        actual = hashlib.file_digest(binary, "sha256").hexdigest()
    if actual != manifest["sha256"]:
        raise ValueError("binary drift")
    subjects = json.loads(SOURCE.read_bytes())["subjects"]
    with gzip.open(out, "xt") as log:
        def emit(**kw):
            print(json.dumps(kw, separators=(",", ":")), file=log, flush=True)

        emit(pin=pin, tree=git("rev-parse", "HEAD^{tree}"), binary=actual)
        for arm in ("control", "refusal"):
            with tempfile.TemporaryDirectory() as state, daemon(str(executable), "--state-dir", state) as (url, token):
                with connect_http(url, token=token, timeout=120) as client:
                    request = client.request

                    def capture(method, **params):
                        start = time.monotonic_ns()
                        try:
                            reply = request(method, **params)
                        except Exception as exc:
                            emit(arm=arm, method=method, params=params, error=type(exc).__name__,
                                 ns=time.monotonic_ns()-start)
                            raise
                        emit(arm=arm, method=method, params=params, reply=reply, ns=time.monotonic_ns()-start)
                        return reply

                    client.request = capture

                    def tool(name, **args):
                        return client.call_tool(name, args)["structuredContent"]

                    for package in manifest["imports"]:
                        imported = tool("import_package", path=str(PACKAGES/package))
                    ws = tool("open_workspace", snapshot_id=imported["snapshot_id"])
                    wid = ws["workspace_id"]
                    edit = tool("apply_change_set", workspace_id=wid, expected_revision=ws["revision"],
                                idempotency_key="history-rows-01", operations=[manifest["operation"]])
                    rev = edit["revision"]
                    uri = f"llmlang://workspace/{wid}/verification/{rev}"

                    def preview(name, budget):
                        data = subjects[name].copy()
                        wire = data.pop("wire")
                        data.pop("payload")
                        subject = Subject(**data.pop("manifest"), **data)
                        typed = TYPED[name] if name == "first" else None
                        result = verify_replay(client, wid, rev, subject, wire, query=typed,
                                               rows=1 << len(TYPED[name].names), history_rows=budget)
                        emit(arm=arm, subject=name, typed=typed is not None, result=result)

                    preview("first", 6)
                    client.request("resources/read", uri=uri)
                    if arm == "refusal":
                        preview("zip", 5)
                    client.request("resources/read", uri=uri)
                    committed = tool("commit_workspace", workspace_id=wid, expected_revision=rev)
                    client.request("resources/read", uri=uri)
                    tool("inspect_workspace", workspace_id=wid)
                    path = Path(state)/"packages"/"stdlib"/manifest["operation"]["version"]
                    if committed["package_path"] != str(path):
                        raise ValueError("unexpected package location")
                    emit(arm=arm, package=str(path), metadata=json.loads((path/"package.json").read_bytes()),
                         runs=json.loads((path/"verification_runs.json").read_bytes()),
                         obligations=json.loads((path/"verification_obligations.json").read_bytes()))


if __name__ == "__main__":
    main(*sys.argv[1:])
