"""Two ordinary MCP clients racing a guarded contract update and an author decision."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import gzip
from itertools import product
import json
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Barrier
from time import monotonic_ns

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(HERE.parent / "PROVIDER-REVISION-BINDING-01"), str(ROOT / "draft/build/server/tests")]
import check as f
from mcp_e2e import server, shutdown_suite_daemons, apply_request, scope

BASE = "24d7c4f40ab8f71474a4c612d620f93cd7967720"
APPLY = "apply_change_set"
QUERY = "find_functions_by_parameter_types"
TABLES = {
    "shadow": (42, ["arch", "new_fallback"]),
    "tie": (42, ["new_fallback", "arch", "os"]),
    "weak": (43, ["new_fallback", "arch"]),
}
AXES = [f.AXIS[i] for i in [3, 1, 2]]


def version(v, old=None):
    return {"op": "set_version", "version": v, "expected_version": old}


def study(reader, writer, r):
    r["tools_list"] = reader.request("tools/list")["tools"]
    calls = r["calls"]

    def rpc(role, label, tool, args):
        actor = reader if role == "reader" else writer
        start = monotonic_ns()
        reply = actor.client.call_tool(tool, args)
        stop = monotonic_ns()
        calls.append(
            dict(role=role, label=label, method=tool, arguments=args, reply=reply, start=start, stop=stop)
        )
        if "structuredContent" in reply:
            return reply["structuredContent"]
        return json.loads(reply["content"][0]["text"])

    def apply(role, label, w, ops):
        return rpc(role, label, APPLY, apply_request(w["workspace_id"], w["revision"], label, ops))

    def see(label, subject):
        return rpc("reader", label, "inspect_spg", subject)

    def query(label, subject):
        result = rpc("reader", label, QUERY, dict(scope=subject, parameters=[], target="linux-x86_64"))
        if "matches" not in result:
            return result
        hits = [row for row in result["matches"] if row.get("interface_name") == f.QUALIFIED]
        assert len(hits) <= 1
        return {"matches": hits}

    def save(label, w):
        out = rpc("reader", label, "commit_workspace", scope(w))
        if "snapshot_id" not in out:
            see(label + "_refused", {"workspace_id": w["workspace_id"]})
            return
        ref = {"snapshot_id": out["snapshot_id"]}
        see(label + "_graph", ref)
        if not query(label + "_lookup", ref)["matches"]:
            rpc(
                "reader",
                label + "_build",
                "build_package",
                dict(**ref, target="linux-x86_64", artifact_kind="c_shared"),
            )
        return ref

    w = rpc("writer", "create", "create_package", dict(name=f.NAME, language_version="2.5.8.1.1"))
    ops = [
        version("1"),
        *(op for k, v in f.VALUES.items() for op in f.provider(k, v)),
        *f.interface("base", 40, export=True),
    ]
    original = ["fallback", "arch"]
    ops.extend(f.bind(f.local("base"), f.local(k), a) for k, a in zip(original, AXES))
    base = apply("writer", "initial", w, ops)
    ids = base["identities"]
    values = {ids[k]: v for k, v in f.VALUES.items()}
    snap = save("base", base)

    def change(tag, limit, rows, prior):
        return [
            *f.interface(tag, limit, export=True),
            *(
                f.bind(f.local(tag), ids[n], AXES[j], ids[prior[j]] if j < len(prior) else None)
                for j, n in enumerate(rows)
            ),
        ]

    for i, (case, policy, order) in enumerate(
        product(TABLES, ["fresh", "retained", "candidate"], ["bind", "edit", "parallel"])
    ):
        key = f"c{i:02d}_"
        bound, rows = TABLES[case]
        old = query(key + "cache", snap)["matches"][0]["impl_hash"]
        draft = rpc("reader", key + "open", "open_workspace", snap)
        work = apply(
            "writer",
            key + "prepare",
            draft,
            [version(str(10 + i), "1"), *change("active", bound, rows, original)],
        )
        api = work["identities"]["active"]
        subject = {"workspace_id": work["workspace_id"]}
        graph = see(key + "before", subject)
        hits = query(key + "lookup", scope(work))["matches"]
        live = hits[0]["impl_hash"] if hits else None
        members = {x["implHash"] for x in graph["tables"]["bindings"].values()}
        chosen = {
            "retained": old,
            "candidate": old if old in members and values[old] >= bound else None,
            "fresh": live if live and values[live] >= bound else None,
        }[policy]
        forced = not chosen and case == "weak"
        r["decisions"].append(
            dict(
                cell=key,
                case=case,
                policy=policy,
                order=order,
                selected=chosen,
                active=scope(work),
                observed=live,
                cached=old,
                forced=forced,
            )
        )
        apply("reader", key + "stale", draft, [f.bind(ids["base"], old, f.TARGET)])
        apply("reader", key + "conflict", work, [f.bind(api, old, f.TARGET, old)])
        see(key + "guarded", subject)
        detached = policy == "retained"
        start = rpc("reader", key + "fork", "open_workspace", snap) if detached else work

        def submit():
            if not chosen and not forced:
                return query(key + "hold", scope(work))
            ops = [version(str(100 + i), "1")] if detached else []
            ops.append(f.bind(ids["base"] if detached else api, chosen or old, f.TARGET))
            return apply("reader", key + "bind", start, ops)

        def revise():
            new = ["new_fallback", "new_fallback"] + (["exact"] if len(rows) == 3 else [])
            return apply("writer", key + "edit", work, change("later", 44, new, rows))

        if order == "parallel":
            gate = Barrier(2, timeout=15)

            def ready(job):
                gate.wait()
                return job()

            with ThreadPoolExecutor(2) as pool:
                a, b = [pool.submit(ready, job) for job in [submit, revise]]
                submitted, edited = a.result(), b.result()
        elif order == "edit":
            edited, submitted = revise(), submit()
        else:
            submitted, edited = submit(), revise()
        current = edited if "identities" in edited else submitted
        see(key + "after", subject)
        query(key + "current", scope(current))
        rpc("reader", key + "late", "commit_workspace", scope(work))
        save(key + "save", current)
        if detached:
            save(key + "detached", submitted)
        see(key + "retained", snap)
        assert len(calls) <= 800


def main():
    p = argparse.ArgumentParser()
    p.add_argument("server", type=Path)
    p.add_argument("store", choices=["memory", "json", "sqlite"])
    p.add_argument("out", type=Path)
    a = p.parse_args()
    exe = a.server.resolve(strict=True)
    subprocess.run(["git", "diff", "--exit-code", BASE, "--", "draft"], cwd=ROOT, check=True)
    receipt = dict(
        baseline=BASE,
        head=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
        store=a.store,
        server=f.sha(exe),
        host=platform.platform(),
        calls=[],
        decisions=[],
        inputs={path.name: f.sha(path) for path in [HERE / "protocol.md", HERE / "run.py", Path(f.__file__)]},
        tools={
            t: subprocess.check_output([t, "--version"], text=True).splitlines()[0]
            for t in ["rustc", "cargo", "z3"]
        },
    )
    try:
        with TemporaryDirectory(dir=ROOT.parent) as d:
            try:
                with server(exe, Path(d), state_store=a.store, timeout=90) as reader, server(
                    exe, Path(d), state_store=a.store, timeout=90
                ) as writer:
                    study(reader, writer, receipt)
            finally:
                shutdown_suite_daemons()
    except BaseException as error:
        receipt["interruption"] = repr(error)
        raise
    finally:
        a.out.write_bytes(gzip.compress(json.dumps(receipt, sort_keys=True).encode(), mtime=0))
        print(a.store, len(receipt["calls"]), len(receipt["decisions"]))


if __name__ == "__main__":
    main()
