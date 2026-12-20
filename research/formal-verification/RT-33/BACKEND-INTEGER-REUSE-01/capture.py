"""Exercise stock scalar verification on paired fresh and A-seeded catalogs."""

from argparse import ArgumentParser
from contextlib import contextmanager
from hashlib import file_digest
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_bytes())
FIX = json.loads((HERE / "fixtures.json").read_bytes())
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))

from associated_operations_target import function, publish_as, version
from mcp_e2e import apply_request, local, published_verification_runs, scope, server, stop_suite_daemon, shutdown_suite_daemons
from state_exclusive_call_target import projected_record


def digest(path):
    with Path(path).open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def setup_observers(root, boogie, solver_paths):
    streams = root / "streams"
    streams.mkdir()
    observer_dir = root / "boogie"
    observer_dir.mkdir()
    (observer_dir / ".store").symlink_to(boogie.parent / ".store", target_is_directory=True)
    proxy = observer_dir / "boogie"
    logs = shlex.quote(str(streams))
    proxy.write_text(
        '#!/bin/sh\n'
        'if test -f obligations.bpl; then\n'
        f'  cp obligations.bpl {logs}/boogie-$$.bpl || exit 8\n'
        f'  printf "%s\\n" "$@" > {logs}/boogie-$$.argv || exit 8\n'
        'fi\n'
        f'exec {shlex.quote(str(boogie))} "$@"\n'
    )
    proxy.chmod(0o700)
    wrappers = {}
    for name, solver in solver_paths.items():
        wrapper = wrappers[name] = root / ("solver-" + name)
        actual = shlex.quote(str(solver))
        wrapper.write_text(
            '#!/bin/sh\n'
            'for arg do\n'
            '  if test "$arg" = "-in"; then\n'
            f'    tee {logs}/z3-$$.smt2 | {actual} "$@"\n'
            '    exit "$?"\n'
            '  fi\n'
            'done\n'
            f'exec {actual} "$@"\n'
        )
        wrapper.chmod(0o700)
    return proxy, wrappers, streams


class Log:
    def __init__(self, client, streams):
        self.client = client
        self.streams = streams
        self.entries = []

    def call(self, name, request):
        before = {path: path.stat().st_size for path in self.streams.iterdir()}
        result = self.client.client.call_tool(name, request)
        output = result.get("structuredContent")
        if output is None:
            output = json.loads(result["content"][0]["text"])
        files = {"bpl": [], "argv": [], "smt2": []}
        for path in sorted(self.streams.iterdir()):
            start = before.get(path, 0)
            if path.stat().st_size == start:
                continue
            files[path.suffix[1:]].append(path.read_bytes()[start:].decode("utf-8"))
        entry = {"tool": name, "request": request, "response": output,
                 "error": result.get("isError", False), "toolInputs": files}
        self.entries.append(entry)
        if name == "commit_workspace" and output.get("package_path"):
            entry["publishedRuns"] = list(published_verification_runs(output["package_path"]))
        return output

    def apply(self, workspace, name, ops):
        return self.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"], name, ops))

    def inspect(self, workspace):
        return self.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})


def contract(name, rules):
    return {"op": "put_contract", "id": name,
            "rules": [{"kind": kind, "predicate": value} for kind, value in rules.items()]}


def author(log, label, arm):
    fixture = FIX[arm["family"]]
    workspace = log.call("create_package", {"name": fixture["package"], "language_version": FIX["edition"]})
    if arm["family"] == "call":
        first = log.apply(workspace, "provider", [
            version(label.replace("_", "-")), contract("provided", fixture["provided"]),
            contract("same_required", fixture["same_required"]), contract("weak_required", fixture["weak_required"]),
            function("callee", fixture["signature"], fixture[arm["provider"]]["canonicalBody"], local("provided")),
        ])
        if "identities" not in first:
            return None
        ids = first["identities"]
        body = fixture["caller"]["canonicalBody"].replace("@callee@", ids["callee"]).replace(
            "@required@", ids[arm["required"]])
        return log.apply(first, "caller", [
            function("caller", fixture["signature"], body, ids["provided"]),
            *publish_as("caller", contract=ids["provided"]),
        ])
    arch, os_name = arm["arch"], arm["os"]
    interface, binding = publish_as("size", contract=local("goal"))
    fields = [(field["name"], field["type"]) for field in fixture[arm["fields"]]]
    return log.apply(workspace, "layout", [
        version(label.replace("_", "-")), *projected_record("record", fixture["package"] + ".Padded", fields),
        contract("goal", fixture["provided"]),
        function("size", fixture["signature"], fixture["source"]["canonicalBody"], local("goal")) | {
            "arch": arch, "os": os_name},
        interface, binding | {"arch": arch, "os": os_name},
    ])


def verify_and_commit(log, edited):
    log.inspect(edited)
    log.call("verify_workspace", scope(edited))
    log.inspect(edited)
    log.call("verify_workspace", scope(edited))
    log.call("commit_workspace", scope(edited))


def exercise(client, streams, label, arm, out):
    log = Log(client, streams)
    out["transcript"] = log.entries
    edited = author(log, label, arm)
    if edited is not None and "identities" in edited:
        verify_and_commit(log, edited)


def fixed_revision(executable, scratch, proxy, wrappers, streams, label, arm, comparison):
    target = scratch / label
    mode = comparison["solver"]
    common = {"BOOGIE": str(proxy), "LC_ALL": "C"}
    with patch.dict(os.environ, common | {"Z3": str(wrappers["z3_a"])}):
        with server(executable, target, state_store="json", timeout=45) as client:
            old = Log(client, streams)
            edited = author(old, "tool_fixed", arm)
            old.inspect(edited)
            old.call("verify_workspace", scope(edited))
            comparison["training"] = old.entries
        stop_suite_daemon(target)
    with patch.dict(os.environ, common | {"Z3": str(wrappers[mode])}):
        with server(executable, target, state_store="json", timeout=45) as client:
            warm = Log(client, streams)
            comparison["same_catalog"]["transcript"] = warm.entries
            verify_and_commit(warm, edited)
        stop_suite_daemon(target)
        run_catalog(executable, scratch / ("fresh-" + label), streams, "tool_fixed", arm, comparison["fresh"],
                    stop=True)


def run_catalog(executable, path, streams, label, arm, out, *, stop):
    try:
        with server(executable, path, state_store="json", timeout=45) as client:
            exercise(client, streams, label, arm, out)
    except Exception as error:
        out["captureError"] = f"{type(error).__name__}: {error}"
    finally:
        if stop:
            stop_suite_daemon(path)


def capture(args):
    solver_paths = {key: getattr(args, key).resolve(strict=True) for key in ("z3_a", "z3_b", "z3_c")}
    boogie = args.boogie.resolve(strict=True)
    executable = args.server.resolve(strict=True)
    tool_paths = solver_paths | {"server": executable, "boogie": boogie,
                                 "boogie_driver": next((boogie.parent / ".store").rglob("BoogieDriver.dll"))}
    observed_tools = {key: digest(path) for key, path in tool_paths.items()}
    assert observed_tools == {key: PLAN["tools"][key] for key in tool_paths}
    assert sys.version_info[:3] == (3, 12, 14)
    baseline = PLAN["baseline"]
    for path, key in (("draft/src/server", "serverTree"), ("draft/src/library", "libraryTree"),
                      ("draft/build/server/Cargo.lock", "cargoLockBlob")):
        assert subprocess.check_output(["git", "-C", ROOT, "rev-parse", f"{baseline}:{path}"],
                                       text=True).strip() == PLAN[key]
    subprocess.run(["git", "-C", ROOT, "diff", "--exit-code", baseline, "--", "draft/src", "draft/build/server",
                    "draft/build/library"], check=True)
    result = {"baseline": baseline, "registration": args.registration, "seed": os.environ["PYTHONHASHSEED"],
              "tools": observed_tools, "protocolSha256": digest(HERE / "protocol.json"),
              "fixturesSha256": digest(HERE / "fixtures.json"), "captureSha256": digest(__file__), "arms": {}}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=args.output.parent, prefix="backend-") as tmp:
        scratch = Path(tmp)
        proxy, wrappers, streams = setup_observers(scratch, boogie, solver_paths)
        catalog = {family: scratch / ("shared-" + family) for family in ("call", "layout")}
        result["wrappers"] = {name: {"sha256": digest(path), "source": path.read_text()}
                              for name, path in (wrappers | {"boogie": proxy}).items()}
        try:
            for label in PLAN["order"]:
                arm = PLAN["arms"][label]
                mode = {"tool_b": "z3_b", "tool_c": "z3_c", "fixed_b": "z3_b", "fixed_c": "z3_c"}.get(label, "z3_a")
                if arm.get("fixedRevision"):
                    comparison = result["arms"][label] = {"same_catalog": {}, "fresh": {}, "solver": mode}
                    fixed_revision(executable, scratch, proxy, wrappers, streams, label, arm, comparison)
                    continue
                target = catalog[arm["family"]]
                if mode != "z3_a":
                    stop_suite_daemon(target)
                paths = {"BOOGIE": str(proxy), "Z3": str(wrappers[mode]), "LC_ALL": "C"}
                comparison = result["arms"][label] = {"same_catalog": {}, "fresh": {}, "solver": mode}
                with patch.dict(os.environ, paths):
                    run_catalog(executable, target, streams, label, arm, comparison["same_catalog"], stop=False)
                    run_catalog(executable, scratch / ("fresh-" + label), streams, label, arm, comparison["fresh"],
                                stop=True)
        finally:
            shutdown_suite_daemons()
            args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    for name in ("server", "boogie", "z3_a", "z3_b", "z3_c", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("registration")
    capture(parser.parse_args())
