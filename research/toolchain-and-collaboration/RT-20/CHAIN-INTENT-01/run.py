"""Observe the maintained MCP daemon in six independent disposable repositories."""
import json
from pathlib import Path
import runpy
import secrets
from tempfile import TemporaryDirectory
from types import SimpleNamespace

HERE = Path(__file__).resolve().parent
server = HERE.parents[3] / "draft/build/server/target/debug/llmlang-server"
ref = SimpleNamespace(**runpy.run_path(str(HERE.parent / "ORDINARY-CALLER-REVISION-COMMIT-01/run.py")))
prior = ref.prior
local = ref.local


def capture(path):
    return {file.stem: json.loads(file.read_bytes()) for file in sorted(path.glob("*.json"))}


def scenario(client, state, repo, case, out):
    def checkpoint():
        return dict(git=ref.git_state(repo), pending=prior.read_catalog(state, "sqlite", "pending"),
                    catalog=ref.digest(json.dumps(prior.read_catalog(state, "sqlite", "state"),
                                                  sort_keys=True).encode()),
                    exports=prior.package_inventory(state / "packages"))

    def request(name, args):
        reply = client.client.call_tool(name, args)
        data = json.loads(reply["content"][0]["text"])
        assert reply.get("structuredContent", data) == data
        ok = not reply.get("isError", False)
        out[name] = dict(args=args, ok=ok, result=data)
        if not ok and "permission" in str(data).lower():
            raise RuntimeError(data)
        return ok, data

    tools = client.request("tools/list")
    out["tools"] = {t["name"]: t["inputSchema"] for t in tools["tools"]}
    assert not tools.get("nextCursor")
    base = client.call("create_package", {"name": ref.PACKAGE, "language_version": "0.1.0.0.0"})
    ops = ref.first_operations(result=37, promised=37)
    ops.insert(4, ref.implementation("wrap", ref.call_expression(local("main"), local("contract")), local("contract")))
    ops[-1]["implementation"] = local("wrap")
    changed = ref.edit(client, base, "base", ops)
    ids = changed["identities"]
    ref.verify(client, changed, ref.chosen_edge(ids))
    snap = ref.publication(client, changed)
    ref.tracked_package(repo, Path(snap["package_path"]))
    out["base"] = dict(operations=ops, identities=ids, snapshot=snap["snapshot_id"],
                       tables=capture(repo / ref.PACKAGE))
    active = client.call("open_workspace", {"snapshot_id": snap["snapshot_id"]})
    hashes = {name: prior.read_object(client,
              f"llmlang://snapshot/{snap['snapshot_id']}/object/functions/{ids[name]}")["content_hash"]
              for name in ("add", "main", "wrap")}
    ops = ref.second_operations(ids, hashes)
    ops[1]["rules"][0]["predicate"] = "result == 38"
    ops[2]["canonical_body"] = [["return", ["i64", 38]]]
    c = local("contract_v2")
    call = ref.call_expression(local("main_v2"), c)
    ops.insert(4, dict(ref.implementation("wrap_v2", call, c), previous=ids["wrap"], expected_hash=hashes["wrap"]))
    ops[-1].update(implementation=local("wrap_v2"), expected_implementation=ids["wrap"])
    if case == "subset":
        ops.pop()
    if case in ("subset", "dangling"):
        ops.pop(4)
    if case == "extra":
        ops.append(ref.implementation("extra", ref.call_expression(local("wrap_v2"), c), c))
    if case == "incompatible":
        call["required_contract_hash"] = ids["contract"]
    if case == "dynamic":
        call["dynamic_targets"] = [ids["main"], call.pop("callee_impl_hash")]
    out["before"] = checkpoint()
    ok, edit = request("apply_change_set", ref.apply_request(active["workspace_id"], 0, case, ops))
    if ok:
        out["edges"] = ref.typed_calls(client, edit)
        request("verify_workspace", ref.scope(edit))
        out["precommit"] = checkpoint()
        published, result = request("commit_workspace", ref.scope(edit))
        if published:
            out["export"] = capture(Path(result["package_path"]))
    out["after"] = checkpoint()


def run():
    result = dict(binary=prior.digest(server), cases={})
    for case in ("full", "subset", "extra", "dangling", "incompatible", "dynamic"):
        with TemporaryDirectory() as temp:
            state, repo = Path(temp) / "state", Path(temp) / "repo"
            repo.mkdir()
            ref.GIT(repo, "init", "-q", "-b", "fixture")
            token = secrets.token_urlsafe(32)
            with prior.daemon(server, state, "sqlite", token) as (_, endpoint):
                with prior.client("bundled", endpoint, token) as client:
                    scenario(client, state, repo, case, result["cases"].setdefault(case, {}))
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    run()
