"""One ordered series. No verdict logic or retry."""
from contextlib import contextmanager
from hashlib import file_digest
from pathlib import Path
from tempfile import TemporaryDirectory
import gzip
import json
import os
import runpy
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BUILD = ROOT / "research/toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01"
sys.path[:0] = [str(ROOT / "draft/build/server" / d) for d in ("tests", ".")]
from mcp_test_daemon import daemon
from setup_check import environment, private, check
from mcp_e2e import connect_http, apply_request, scope

OBSERVE = runpy.run_path(str(HERE.parent / "BACKEND-INTEGER-REUSE-01/capture.py"))["setup_observers"]
V1 = HERE.parent / "FORWARDED-PUBLIC-DOMAIN-01"
PIN = json.loads((HERE / "setup.json").read_bytes())
F = json.loads((V1 / "inputs.json").read_bytes())
B = json.loads((BUILD / "qualified-build.json").read_bytes())


def digest(p):
    with Path(p).open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


OPS = json.loads((V1 / "operations.json").read_bytes())


for version in OPS.values():
    for changes in version.values():
        for op in changes:
            if "canonicalBody" in op:
                op["canonical_body"] = op.pop("canonicalBody")


def save():
    tmp = output.with_suffix(".part")
    tmp.write_bytes(gzip.compress(json.dumps(data, sort_keys=True).encode(), compresslevel=1, mtime=0))
    tmp.replace(output)


@contextmanager
def session(root, name, env):
    state = root / name
    state.mkdir(mode=0o700)
    record = dict(before=private(state))
    data["sessions"].append(record)
    save()
    check(record["before"])
    assert record["before"]["owner"] == PIN["before"]["owner"]
    with daemon(B["binary"]["path"], "--state-store", "json", "--state-dir", state,
                env=env) as (url, token):
        with connect_http(url, token=token, timeout=90) as client:
            record["protocol"] = client.server["protocolVersion"]
            save()
            assert record["protocol"] == PIN["protocol"]
            yield client, state
    record.update(daemon_exit=0, after=private(state))
    save()
    assert record["after"]["mode"] == "0o700"
    assert record["after"]["owner"] == record["after"]["euid"] == record["before"]["owner"]


def phase(session_pair, row, lane, streams, dep=None):
    client, state = session_pair
    v = row[0]
    role = "consumer" if dep else "provider"
    target = state / "packages" / F[role] / v
    events = []
    data["cases"].append(dict(version=v, lane=lane, state=str(state), events=events))

    def rpc(method, request):
        old = {p: p.stat().st_size for p in streams.iterdir()}
        e = dict(method=method, request=request, existed=target.exists())
        events.append(e)
        save()
        start = time.monotonic_ns()
        try:
            raw = client.call_tool(method, request)
            e["raw"] = raw
            return raw.get("structuredContent") or json.loads(raw["content"][0]["text"])
        finally:
            e["elapsed_ns"] = time.monotonic_ns() - start
            e["streams"] = {p.name: p.read_bytes()[old.get(p, 0):].decode()
                            for p in streams.iterdir() if p.stat().st_size > old.get(p, 0)}
            e["exists"] = target.exists()
            if target.is_dir():
                e["package"] = {p.name: p.read_text() for p in target.glob("*.json")}
            save()

    if dep:
        imported = rpc("import_package", {"path": dep["package_path"]})
        assert imported["snapshot_id"] == dep["snapshot_id"]
    w = rpc("create_package", dict(name=F[role], language_version=F["language"]))
    edit = rpc("apply_change_set", apply_request(w["workspace_id"], w["revision"],
                                                role + v, OPS[v][role]))
    revision = scope(edit)
    if dep:
        view = dict(workspace_id=w["workspace_id"])
        rpc("inspect_spg", view)
        rpc("verify_workspace", revision)
        rpc("verify_workspace", revision)
        rpc("inspect_spg", view)
    return rpc("commit_workspace", revision)


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()


if __name__ == "__main__":
    _, revision, label, dest = sys.argv
    output = Path(dest)
    assert __debug__ and label in ("first", "clean") and not output.exists()
    assert git("rev-parse", "HEAD") == revision and not git("status", "--porcelain")
    tree = git("rev-parse", "HEAD:draft")
    assert tree == git("rev-parse", B["revision"] + ":draft") == "42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea"
    assert B["exit"] == 0 and digest(BUILD / "qualification.json") == B["qualification_sha256"]
    tools = {"server": B["binary"], **{k: B["tools"][k] for k in ("boogie", "z3", "dotnet")}}
    hashes = {k: digest(v["path"]) for k, v in tools.items()}
    assert hashes == {k: v["sha256"] for k, v in tools.items()}
    assert digest(HERE / "setup_check.py") == PIN["script"]
    actual = environment()
    assert actual == PIN["tools"] and sys.version == PIN["python"]
    data = dict(sessions=[], tools=actual, python=sys.version, setup=digest(HERE / "setup.json"),
                label=label, revision=revision, draft=tree, hashes=hashes, cases=[],
                operations=digest(V1 / "operations.json"),
                inputs=digest(V1 / "inputs.json"), build=digest(BUILD / "qualified-build.json"))
    save()
    with TemporaryDirectory() as d:
        root = Path(d)
        proxy, solvers, streams = OBSERVE(root, Path(tools["boogie"]["path"]),
                                          {"fixed": Path(tools["z3"]["path"])})
        data["observers"] = [proxy.read_text(), solvers["fixed"].read_text()]
        env = dict(os.environ, BOOGIE=str(proxy), Z3=str(solvers["fixed"]), LC_ALL="C")
        with session(root, "warm", env) as warm:
            for row in F["versions"]:
                with session(root, "author" + row[0], env) as author:
                    dep = phase(author, row, "author", streams)
                phase(warm, row, "warm", streams, dep)
                with session(root, "fresh" + row[0], env) as fresh:
                    phase(fresh, row, "fresh", streams, dep)
    data["complete"] = True
    save()
