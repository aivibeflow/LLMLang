"""Run in a clean checkout, with an empty scratch path and an output path."""
from concurrent.futures import ThreadPoolExecutor
import http.client
import json
import os
from pathlib import Path
import runpy
import secrets
import shutil
import stat
import subprocess
import sys

HERE = Path(__file__).resolve().parent
BASE = "0d951a6fe7b2199a6d6c22ae6df9b24e09cb212b"
r = runpy.run_path(str(HERE.parent / "SAME-VERSION-WORKTREE-RECOVERY-01/replay.py"))
p = runpy.run_path(str(r["PRIOR"]))
git, rpc, package = r["git"], r["rpc"], r["package"]
server = r["ROOT"] / "draft/build/server/target/debug/llmlang-server"


def generation(repo):
    return r["git_state"](repo) | {"commit": git(repo, "cat-file", "commit", "HEAD").decode(),
                                   "root": git(repo, "rev-parse", "--show-toplevel").decode().strip()}


def cell(root, seed, inputs, backend, client, cut, library):
    state, repo = root / "state", root / "git"
    for path in (state, repo):
        shutil.copytree(seed / path.name, path)
    edits = inputs["edits"]
    token, fresh = secrets.token_hex(32), secrets.token_hex(32)
    point, trace = p[cut], root / "trace.jsonl"
    final = state / "packages/fixture/2.0.0"
    staged = state / "pending-package"
    rows = r["ATTEMPTS"]
    rows.clear()
    out = {"initial": generation(repo), "client": client, "backend": backend}

    def catalog():
        return r["catalog"](p, state, backend, inputs)

    def probes(session):
        rpc(session, "stale", "apply_change_set", edits["a"] | {"idempotency_key": "fresh-stale"})
        rpc(session, "changed", "apply_change_set", edits["a"] | {"expected_revision": 1})

    with p["daemon"](server, state, backend, token, library=library, trace=trace, point=point) as (proc, url):
        out["before_auth"] = [stat.S_IMODE((state / "endpoint").stat().st_mode), r["auth_status"](p, url)]
        with p["client"](client, url, token) as session, ThreadPoolExecutor(1) as pool:
            out["tools"] = session.request("tools/list")["tools"]
            for role, edit in edits.items():
                rpc(session, role, "apply_change_set", edit)
            probes(session)
            r["inspect"](session, edits)
            out["before"] = catalog()
            args = r["scope"](edits["a"])
            future = pool.submit(rpc, session, "lost", "commit_workspace", args)
            try:
                p["wait_for_checkpoint"](proc, trace, point)
                out["stop"] = json.loads(trace.read_text().splitlines()[-1])
                out["paused"] = catalog()
                out["paths"] = [staged.exists(), final.exists()]
                out["candidate"] = package(staged if staged.exists() else final)
            finally:
                proc.kill()
                out["exit"] = proc.wait(timeout=8)
            try:
                future.result(timeout=10)
            except (http.client.RemoteDisconnected, OSError, ValueError) as exc:
                rows.append(dict(step="lost", tool="commit_workspace", arguments=args,
                                 transport=type(exc).__name__))
            else:
                raise AssertionError("unexpected response")
    shutil.rmtree(repo / "fixture")
    shutil.copytree(inputs["external"]["package_path"], repo / "fixture")
    git(repo, "add", "-A", "fixture")
    git(repo, "commit", "-q", "--no-gpg-sign", "-m", "Select external B")
    out["child"] = generation(repo)
    with p["daemon"](server, state, backend, fresh) as (_, url):
        out["after_auth"] = [stat.S_IMODE((state / "endpoint").stat().st_mode),
                             r["auth_status"](p, url), r["auth_status"](p, url, token)]
        out["restart"] = catalog()
        out["staging"] = staged.exists()
        out["recovered"] = package(final) if final.exists() else None
        with p["client"](client, url, fresh) as session:
            r["inspect"](session, edits)
            for role, edit in edits.items():
                rpc(session, "retry_" + role, "apply_change_set", edit)
            probes(session)
            rpc(session, "import", "import_package", {"path": str(repo / "fixture")})
            for role in edits:
                rpc(session, "commit_" + role, "commit_workspace", r["scope"](edits[role]))
            out["end"] = catalog()
            selected, = [k for k in out["end"]["snapshots"] if k not in out["before"]["snapshots"]]
            for key in (inputs["publications"]["fixture"]["snapshot_id"], selected):
                r["spg"](session, {"snapshot_id": key})
            r["inspect"](session, edits)
            winner = "b" if selected == inputs["external"]["snapshot_id"] else "a"
            rpc(session, "last", "apply_change_set", edits[winner])
    out.update(rows=rows.copy(), after=generation(repo), closed=catalog(),
               retained=package(state / "packages/fixture/1.0.0"),
               export=package(final) if final.exists() else None, verdict=winner)
    return out


def main(scratch, output):
    assert not git(r["ROOT"], "diff", BASE, "--", "draft", str(r["PRIOR"].parent),
                   str(HERE.parent / "SAME-VERSION-WORKTREE-RECOVERY-01"))
    assert os.environ["PYTHONHASHSEED"] == "37"
    scratch.mkdir()
    library = scratch / "checkpoint.so"
    subprocess.run(["cc", "-Wall", "-Wextra", "-Werror", "-shared", "-fPIC", "-o", library,
                    r["PRIOR"].with_name("checkpoint.c"), "-ldl"], check=True)
    data = dict(source=BASE, binary=p["digest"](server), python=sys.version, git=git(HERE, "--version").decode(),
                inputs={}, cells=[])
    try:
        for backend in ("json", "sqlite"):
            seed = scratch / backend / "seed"
            inputs = data["inputs"][backend] = r["bootstrap"](p, server, seed, backend)
            for cut in ("AFTER_PENDING", "AFTER_EXPORT"):
                for client in ("bundled", "independent"):
                    root = seed.parent / (cut + "-" + client)
                    print(root, flush=True)
                    data["cells"].append(cell(root, seed, inputs, backend, client, cut, library))
                    r["write_result"](output, data)
    except Exception as exc:
        data.update(failure=str(exc), attempts=r["ATTEMPTS"])
        r["write_result"](output, data)
        raise


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
