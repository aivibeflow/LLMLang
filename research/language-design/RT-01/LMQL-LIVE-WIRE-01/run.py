"""Run the pinned LMQL bridge and capture real disposable MCP HTTP bodies."""
import argparse
import asyncio
from dataclasses import dataclass
from hashlib import sha256
from importlib.metadata import version
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
ARCHIVE = "research/language-design/RT-01/LMQL-PINNED-ROSTER-01"
ROSTER = json.loads((HERE / "roster.json").read_bytes())


def fingerprint(x):
    return sha256(json.dumps(x, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def file_id(path):
    return sha256(path.read_bytes()).hexdigest()


def save(path, data):
    path.write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")


def query(case, allowed):
    task = f"{case['scene']}. {case['task']} Current r1. Change {case['initial']} to {case['goal']}. Operation: [OP]"
    return (f"argmax(max_len=128, chunksize=1)\n{json.dumps(task)} where OP in {json.dumps(allowed)}\n"
            '" Revision: [REV]" where REV in ["r0", "r1"]\nreturn [OP, REV]')


async def make_attempts(source, assets):
    sys.path.insert(0, str(source / ARCHIVE))
    import run as original

    policy = json.loads((source / ARCHIVE / "protocol.json").read_bytes())
    assert version("lmql") == "0.7.3" and version("numpy") == "2.3.5"
    assert all(file_id(assets / name) == expected for name, expected in policy["assets"].items())
    assert file_id(source / ARCHIVE / "bridge.c") == policy["bridge_sha256"]
    cases = {x["id"]: x for x in ROSTER["cases"]}
    original.P = {**policy, "fixtures": {i: {"valid": c["roster"]["r1"], "current": "r1",
                                          "goal": c["goal"], "initial": c["initial"]} for i, c in cases.items()},
                  "broad": ROSTER["broad"]}
    original.query = lambda context, allowed: query(cases[context], allowed)
    with TemporaryDirectory(prefix="lmql-live-model-") as tmp:
        attempts, times = await original.evaluate(assets, tmp)
    return attempts, times


@dataclass
class ReadBody:
    stream: object
    record: dict

    def __enter__(self):
        self.stream.__enter__()
        return self

    def __exit__(self, *args):
        return self.stream.__exit__(*args)

    @property
    def status(self):
        return self.stream.status

    @property
    def headers(self):
        return self.stream.headers

    def read(self, *args, **kwargs):
        data = self.stream.read(*args, **kwargs)
        self.record["response_utf8"] += data.decode("utf-8")
        return data


def condition(label, attempt, case):
    from mcp_e2e import apply_request, local, scope

    start = perf_counter_ns()
    frames = []

    class Recorder(Transport):
        def _open(self, method, data, deadline):
            response = super()._open(method, data, deadline)
            if method != "POST":
                return response
            row = {"request_utf8": data.decode("utf-8"), "response_utf8": "", "http_status": response.status}
            frames.append(row)
            return ReadBody(response, row)

    transport = Recorder(CURRENT_DAEMON[0], CURRENT_DAEMON[1])
    try:
        rpc = RpcClient(transport, 30)
        session = TestSession(rpc)
        workspace = session.call("create_package", {"name": "lmql-live-" + label,
                                                    "language_version": "2.5.8.1.1"})
        ws = workspace["workspace_id"]
        key = {"workspace_id": ws}
        ref = local

        def function(alias, expression, contract):
            return {"op": "put_function", "id": alias, "signature": "() -> I64",
                    "canonical_body": "{ return " + expression + "; }", "provided_contract": contract}

        initial_ops = [
            {"op": "set_version", "version": "1.0.0", "expected_version": None},
            {"op": "put_contract", "id": "contract", "rules": [{"kind": "ensures", "predicate": "result >= 0"}]},
            function("original", str(case["initial"]), ref("contract")),
            function("retained", str(case["goal"]), ref("contract")),
            {"op": "put_interface", "id": "export", "name": "answer", "public_contract": ref("contract")},
            {"op": "bind", "interface": ref("export"), "implementation": ref("original"),
             "expected_implementation": None},
        ]
        prepared = session.call("apply_change_set", apply_request(ws, workspace["revision"], label + "-seed", initial_ops))
        before = session.call("inspect_workspace", key)
        ids = prepared["identities"]
        op, revision = attempt["operation"], attempt["revision"]
        ops = []
        if op == "replace_body":
            add = case["delta"]
            sign = "+" if add > 0 else "-"
            replacement = function("replacement", f"{case['initial']} {sign} {abs(add)}", ids["contract"])
            ops.append(replacement)
            chosen = ref("replacement")
        elif op == "pin_provider":
            chosen = ids["retained"]
        else:
            raise ValueError("unregistered operation")
        ops.append({"op": "bind", "interface": ids["export"], "implementation": chosen,
                    "expected_implementation": ids["original"]})
        requested = workspace["revision"] if revision == "r0" else prepared["revision"]
        result = session.call("apply_change_set",
                              apply_request(ws, requested, label + "-chosen", ops), succeeds=revision == "r1")
        after = session.call("inspect_workspace", key)
        if revision == "r1":
            session.call("commit_workspace", scope(result))
    finally:
        transport.close()
    return {"attempt_sha256": fingerprint(attempt), "frames": frames,
            "session_ns": perf_counter_ns() - start}


def toolchain(source, server, attempts, out):
    global RpcClient, Transport, TestSession, CURRENT_DAEMON
    sys.path.insert(0, str(source / "draft/build/server/tests"))
    from mcp_e2e import TestSession
    from mcp_client import Client as RpcClient, HttpTransport as Transport
    from mcp_test_daemon import daemon

    results = {"live": {}, "controls": {}}
    cases = {c["id"]: c for c in ROSTER["cases"]}
    with TemporaryDirectory(prefix="lmql-live-toolchain-") as data:
        with daemon(str(server), "--state-dir", data, "--state-store", "memory") as endpoint:
            CURRENT_DAEMON = ("http://" + endpoint[0] + "/mcp", endpoint[1])
            for row in attempts:
                case = cases[row["context"]]
                key = case["id"] + "-" + row["arm"]
                if row["reply"] is None or row["operation"] not in case["roster"]["r1"]:
                    results["live"][key] = {"attempt_sha256": fingerprint(row), "frames": [],
                                            "withheld": ("generation-failed" if row["reply"] is None
                                                         else "unavailable-operation")}
                else:
                    results["live"][key] = condition(key, row, case)
                save(out, results)
            for case in cases.values():
                for op in case["roster"]["r1"]:
                    for rev in ("r0", "r1"):
                        key = case["id"] + "-" + op.replace("_", "-") + "-" + rev
                        fixed = {"case": case["id"], "operation": op, "revision": rev}
                        results["controls"][key] = condition(key, fixed, case)
                        save(out, results)
    return results


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--source", type=Path, required=True)
    ap.add_argument("--assets", type=Path, required=True)
    ap.add_argument("--server", type=Path, required=True)
    ap.add_argument("--out", type=Path, required=True)
    args = ap.parse_args()
    manifest = json.loads((HERE / "environment.json").read_bytes())
    assert file_id(args.server) == manifest["rebuilt_server_sha256"]
    assert file_id(Path(os.environ["BOOGIE"])) == manifest["boogie_launcher_sha256"]
    assert file_id(Path(os.environ["Z3"])) == manifest["z3_sha256"]
    for name, expect in manifest["source_files"].items():
        assert file_id(args.source / name) == expect
    args.out.mkdir()
    start = perf_counter_ns()
    attempts, timed = asyncio.run(make_attempts(args.source, args.assets.resolve()))
    save(args.out / "model.json", {"attempts": attempts, "times": timed,
                                  "total_include_setup_ns": perf_counter_ns() - start})
    start = perf_counter_ns()
    results = toolchain(args.source, args.server.resolve(), attempts, args.out / "wire.json")
    save(args.out / "wire.json", {**results, "total_include_setup_controls_ns": perf_counter_ns() - start})


if __name__ == "__main__":
    main()
