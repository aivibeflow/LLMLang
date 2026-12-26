"""Collect only on a confirmed revision. Run one fresh server per scenario."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SERVER = ROOT / "draft/build/server"
sys.path[:0] = [str(SERVER), str(SERVER/"tests")]
from mcp_client import connect_http
from mcp_test_daemon import daemon
from stdlib_io_packages import next_declarations, NEXT_SIGNATURE


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def run(revision, executable):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    if git("rev-parse", "HEAD") != revision or git("status", "--porcelain"):
        raise ValueError("expected clean published checkout")
    cases = json.loads((HERE/"cases.json").read_text())
    binary = sha(executable)
    for name in ("growth","drop","repeat","unsupported","mixed","ordinary"):
        with tempfile.TemporaryDirectory() as state, daemon(
                executable, "--state-dir", state, "--state-store", "json") as (url, token):
            with connect_http(url, token=token, timeout=60) as client:
                catalog = Path(state)/"state.json"
                target = Path(state)/"packages"/"stdlib"/name
                def call(tool, **args):
                    row = dict(revision=revision, binary=binary, case=name, tool=tool,
                               arguments=args, before=sha(catalog) if catalog.exists() else None)
                    start = time.monotonic_ns()
                    try:
                        reply = client.call_tool(tool, args)
                        row["reply"] = reply
                        if reply["isError"]:
                            return json.loads(reply["content"][0]["text"]).get("verification", {})
                        return reply["structuredContent"]
                    except Exception as exc:
                        row["failure"] = type(exc).__name__
                        raise
                    finally:
                        row.update(ns=time.monotonic_ns()-start,
                                   after=sha(catalog) if catalog.exists() else None,
                                   published=target.exists())
                        if target.exists():
                            row["package"] = {p.stem:json.loads(p.read_text()) for p in
                                              sorted(target.glob("*.json")) if ".index." not in p.name}
                        print(json.dumps(row), flush=True)
                ws = call("create_package", name="stdlib", language_version="2.5.8.1.1")
                wid = ws["workspace_id"]
                source = cases[name if name in ("drop","repeat","unsupported") else "baseline"]
                ops = [{"op":"set_version","version":name,"expected_version":None},
                       *next_declarations(source["canonicalBody"])]
                added = call("apply_change_set", workspace_id=wid, expected_revision=0,
                             idempotency_key="author", operations=ops)
                def invoke(tool, revision, pin=None):
                    args = dict(workspace_id=wid, expected_revision=revision)
                    if pin is not None:
                        args["event_inventory"] = pin
                    return call(tool+"_workspace", **args)
                call("inspect_spg", workspace_id=wid)
                if name == "ordinary":
                    invoke("verify", 1)
                    invoke("commit", 1)
                    continue
                if name == "mixed":
                    call("apply_change_set", workspace_id=wid, expected_revision=1, idempotency_key="mix",
                         operations=[dict(op="put_contract", id="other",
                                          rules=[dict(kind="ensures",predicate="result == 17")]),
                                     dict(op="put_function",id="scalar",signature="() -> I32",
                                          provided_contract={"local":"other"},
                                          canonical_body=cases[name]["canonicalBody"])])
                    call("inspect_spg", workspace_id=wid)
                    invoke("verify", 2, "inspect")
                    invoke("commit", 2, "0"*64)
                    continue
                start = invoke("verify", 1, "inspect")
                key = start.get("event_inventory", {}).get("digest", "0"*64)
                if name != "growth":
                    invoke("commit", 1, key)
                    continue
                invoke("commit", 1, "0"*64)
                call("apply_change_set", workspace_id=wid, expected_revision=1, idempotency_key="add",
                     operations=[dict(op="put_function",id="extra",signature=NEXT_SIGNATURE,
                                      provided_contract=added["identities"]["next_contract"],
                                      canonical_body=cases["addition"]["canonicalBody"])])
                call("inspect_spg", workspace_id=wid)
                invoke("commit", 1, key)
                invoke("commit", 2, key)
                current = invoke("verify", 2, "inspect")
                invoke("commit", 2, current["event_inventory"]["digest"])
    if sha(executable) != binary:
        raise ValueError("server changed")


if __name__ == "__main__":
    run(*sys.argv[1:])
