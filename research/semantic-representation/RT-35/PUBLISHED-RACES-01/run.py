"""Two local clients, published providers and downstream consumers."""
import argparse
import gzip
import json
import platform
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(HERE.parent / "LOCAL-DISCOVERY-DEPENDENCY-01"))
import check as m
from check import (bind, discover, edit, inspect, local, new, pin, publish,
                   scope, server, shutdown_suite_daemons, version, wire, digest)

BASE = "45563ba0408379ec63b2430055c9bbe4d0b5189b"
EXACT = ("x86_64", "linux")


def trials(client, writer, r):
    r["tools_list"] = client.request("tools/list")["tools"]
    first, ids = m.provider_initial(writer, r)
    app = new(client, r, "app", "lookup_app")
    app = edit(client, r, "pin1", app, [pin("1")])

    def score(v):
        matches = discover(client, r, "lookup" + v, app)["matches"]
        return next((x["impl_hash"] for x in matches
                     if x["interface_name"] == m.PROVIDER + ".score"), None)

    def branch(label, release):
        return wire(client, r, label, "open_workspace", {"snapshot_id": release["snapshot_id"]})

    cached = score("1")
    for i in range(2, 6):
        v = str(i)
        old = branch(v + "_open", first)
        bound = 43 if i == 5 else 41
        rows = [("x86_64", "", "second" if i >= 4 else "first", "first"),
                ("", "", "first" if i == 4 else "second", "second")]
        if i == 3:
            rows.append(("", "linux", "second", None))
        ops = [version(v, "1"), m.contract("required", f"result >= {bound}"),
               m.interface("updated", "score", "required")]
        ops.extend(bind(local("updated"), ids[name], (a, o), ids.get(prev))
                   for a, o, name, prev in rows)
        if i == 3:
            ops.append({"op": "put_export", "interface": local("updated"),
                        "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_score"}})
        work = edit(writer, r, v + "_change", old, ops)
        api = work["identities"]["updated"]
        inspect(client, r, v + "_before", work)
        edit(client, r, v + "_stale", old, [bind(ids["score"], cached, EXACT)], success=False)
        edit(client, r, v + "_prior", work, [bind(api, cached, EXACT, cached)], success=False)
        edit(client, r, v + "_missing", work, [bind(api, "0"*64, EXACT)], success=False)
        inspect(client, r, v + "_after", work)
        active = publish(writer, r, v, work)
        if i == 3:
            wire(client, r, "tie_build", "build_package", {"snapshot_id": active["snapshot_id"],
                 "target": m.TARGET, "artifact_kind": "c_shared"}, success=False)
        previous = app
        app = edit(writer, r, "pin" + v, app, [pin(v, str(i-1))])
        discover(client, r, v + "_obsolete", previous, success=False)
        fresh = score(v)
        candidate = cached if (any(ids[n] == cached for _, _, n, _ in rows)
                               and 41 >= bound) else None
        for j, selected in enumerate([fresh, cached, candidate, cached if i == 5 else None]):
            if not selected:
                continue
            key = v + str(j)
            start = branch(key + "_open", first if j == 1 else active)
            interface = ids["score"] if j == 1 else api
            staged = edit(client, r, key + "_bind", start, [
                version(key, "1" if j == 1 else v), bind(interface, selected, EXACT)])
            if j == 3:
                wire(client, r, key + "_reject", "commit_workspace", scope(staged), success=False)
                inspect(client, r, key + "_draft", staged)
                continue
            final = key + "0"
            changed = edit(writer, r, key + "_advance", staged, [version(final, key)])
            wire(client, r, key + "_late", "commit_workspace", scope(staged), success=False)
            saved = publish(client, r, key, changed)
            directory = Path(saved["package_path"])
            r.setdefault("proofs", {})[key] = {
                table: json.loads((directory / f"verification_{table}.json").read_text())
                for table in ("runs", "obligations")}
            consumer = new(client, r, key + "_new", "consumer_" + key)
            consumer = edit(client, r, key + "_pin", consumer, [pin(final)])
            m.application(client, r, "app" + key, consumer)
        inspect(client, r, v + "_retained", first)
    assert len(r["calls"]) <= 300


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    executable = args.server.resolve(strict=True)
    subprocess.run(["git", "diff", "--exit-code", BASE, "--", "draft"],
                   cwd=ROOT, check=True, capture_output=True)
    receipt = {"baseline": BASE, "platform": platform.platform(),
               "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip(),
               "server_sha256": digest(executable), "calls": [], "native": {},
               "tools": {name: subprocess.check_output([name, "--version"], text=True).splitlines()[0]
                         for name in ("rustc", "cargo", "z3")},
               "input_sha256": {name: digest(HERE / name) for name in ("protocol.md", "run.py")}}
    try:
        with TemporaryDirectory(prefix="rt35-exact-dependency-", dir=ROOT.parent) as path:
            with server(executable, Path(path), timeout=90) as client:
                with server(executable, Path(path), timeout=90) as writer:
                    trials(client, writer, receipt)
    except BaseException as error:
        receipt["interruption"] = repr(error)
        raise
    finally:
        try:
            shutdown_suite_daemons()
        finally:
            with args.output.open("wb") as output:
                with gzip.GzipFile(fileobj=output, mode="wb", filename="", mtime=0) as archive:
                    archive.write(json.dumps(receipt, sort_keys=True, indent=2).encode() + b"\n")


if __name__ == "__main__":
    main()
