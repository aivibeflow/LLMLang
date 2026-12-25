"""Matched full and subset chain histories, using only public MCP mutations."""
from contextlib import contextmanager
import gzip
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
n = SimpleNamespace(**runpy.run_path(str(HERE.parent / "NARROWED-CONTRACT-RECOVERY-01/run.py")))
n.GIT.update(runpy.run_path(str(n.R12 / "replay.py")))
n.MCP.update(runpy.run_path(str(n.RT19 / "run.py")))
server = n.ROOT / "draft/build/server/target/debug/llmlang-server"
fixture = HERE.parents[1] / "RT-20/CHAIN-INTENT-01/raw.json"
cases = json.loads(fixture.read_bytes())["cases"]
package = "ordinary_caller_revision"
apply, commit, imp, verify = "apply_change_set", "commit_workspace", "import_package", "verify_workspace"
view = n.GIT["git_view"]


@contextmanager
def client(state, log):
    launch, token = n.daemon(server, state)
    with launch as (_, url), n.MCP["client"]("independent", url, token) as api:
        def call(name, args):
            wire = api.request("tools/call", name=name, arguments=args)
            log.append(dict(tool=name, args=args, wire=wire))
            data = json.loads(wire["content"][0]["text"])
            assert wire.get("structuredContent", data) == data
            return data
        yield api, call


def edit(w, case):
    ops = cases["full"]["base"]["operations"] if case == "base" else cases[case][apply]["args"]["operations"]
    return dict(workspace_id=w, expected_revision=0, idempotency_key=case, operations=ops)


def payload(folder):
    return {str(p.relative_to(folder)): n.GIT["encode"](p.read_bytes())
            for p in sorted(folder.rglob("*")) if p.is_file()}


def track(repo, published, release):
    dest = repo / "payload/pkg"
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(published["package_path"], dest)
    (repo / "payload/release.json").write_text(str(release) + "\n")
    n.GIT["commit"](repo, f"Release {release}")
    result = n.GIT["git_objects"](repo)
    for path, row in result["files"].items():
        row["bytes_b64" if path.endswith(".json") else "binary"] = n.GIT["encode"]((repo / path).read_bytes())
    return result


def observe(state, w, repo):
    return dict(git=view(repo), catalog=n.catalog(state, w),
                staged=payload(state / "pending-package"),
                final=payload(state / "packages" / package / "2.0.0"),
                pending=n.MCP["read_catalog"](state, "sqlite", "pending"))


def run(root, out):
    lib = root / "observer.so"
    subprocess.run(["cc", "-shared", "-fPIC", "-o", lib, n.RT19 / "checkpoint.c", "-ldl"], check=True)
    out["digests"] = [n.sha256(p.read_bytes()).hexdigest() for p in (server, lib, fixture)]
    seed, repo = root / "seed", root / "parent"
    repo.mkdir()
    n.git(repo, "init", "-q", "-b", "main", "--object-format=sha1")
    with client(seed, out["setup"]) as (api, call):
        out["tools"] = api.request("tools/list")
        first = call("create_package", dict(name=package, language_version="0.1.0.0.0"))["workspace_id"]
        call(apply, edit(first, "base"))
        scope = dict(workspace_id=first, expected_revision=1)
        call(verify, scope)
        base = call(commit, scope)
        w = call("open_workspace", dict(snapshot_id=base["snapshot_id"]))["workspace_id"]
    out["parent"] = track(repo, base, 1)
    child = shutil.copytree(repo, root / "child")
    scope = dict(workspace_id=w, expected_revision=1)
    with client(shutil.copytree(seed, root / "subset"), out["setup"]) as (_, call):
        call(apply, edit(w, "subset"))
        call(verify, scope)
        b = call(commit, scope)
    out["child"] = track(child, b, 2)
    for method, phases in [(apply, n.APPLY), (commit, n.COMMIT), (imp, n.IMPORT)]:
        for phase in phases:
            point = method + "/" + phase
            print(point, flush=True)
            arm = dict(point=point, before=[], after=[])
            out["cells"].append(arm)
            folder = root / str(len(out["cells"]))
            state = shutil.copytree(seed, folder / "state")
            local = shutil.copytree(repo, folder / "repo")
            arm["root"] = str(local)
            arm["start"] = observe(state, w, local)
            path = dict(path=str(local / "payload/pkg"))
            request = edit(w, "full")
            if method != apply:
                with client(state, arm["before"]) as (_, call):
                    call(apply, request)
                    call(verify, scope)
            if method == imp:
                n.git(local, "pull", "--ff-only", "-q", str(child), "main")
            arm["args"] = {apply: request, commit: scope, imp: path}[method]
            stopped = n.stop_at(server, state, w, lib, point, arm["args"])
            # The prior study's final path differs. Capture both actual paths after exit.
            arm["stop"] = {k: v for k, v in stopped.items() if k != "files"}
            arm["killed"] = observe(state, w, local)
            if method != imp:
                n.git(local, "pull", "--ff-only", "-q", str(child), "main")
            with client(state, arm["after"]) as (_, call):
                arm["restart"] = observe(state, w, local)
                call(imp, path)
                call(apply, request)
                if method == apply:
                    call(verify, scope)
                call(commit, scope)
                final = arm["end"] = observe(state, w, local)
                for sid in final["catalog"]["snapshots"]:
                    call("inspect_spg", dict(snapshot_id=sid))
            arm["closed"] = view(local)


if __name__ == "__main__":
    raw = dict(setup=[], cells=[])
    with tempfile.TemporaryDirectory() as tmp:
        try:
            run(Path(tmp), raw)
        finally:
            Path(sys.argv[1]).write_bytes(gzip.compress(json.dumps(raw).encode(), mtime=0))
