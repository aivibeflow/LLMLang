"""Optional real staged graph/revision projection with exact ordinary apply bodies."""
import argparse
from hashlib import sha256, file_digest
import json
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import oracle

SERVER_SHA = "4db46b163b456f0af4154825b237afbb8225e19a2f7f2b74482ddfa4d59e3eaf"
BODY = ("binding", "call", "order", "delta")


def msg_digest(obj):
    return sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def text_digest(raw):
    return sha256(raw.encode()).hexdigest()


def encode(snapshot):
    bind, call, order, delta = (snapshot[k] for k in BODY)
    return ((1 if bind == "A" else 2) * 1000 + ("selected", "P", "A").index(call) * 100
            + (50 if order == "RL" else 0) + delta + 20)


class ReadBody:
    def __init__(self, stream, record):
        self.stream, self.record = stream, record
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
        raw = self.stream.read(*args, **kwargs)
        self.record["response"] += raw.decode()
        return raw


def edit(source, binary, raw):
    sys.path.insert(0, str(source / "draft/build/server/tests"))
    from mcp_e2e import TestSession, apply_request, local, scope
    from mcp_client import Client, HttpTransport
    from mcp_test_daemon import daemon

    frames = []

    class Transport(HttpTransport):
        def _open(self, method, data, deadline):
            response = super()._open(method, data, deadline)
            if method == "POST":
                entry = {"request": data.decode(), "status": response.status, "response": ""}
                frames.append(entry)
                return ReadBody(response, entry)
            return response

    def put(name, code, spec):
        return {"op":"put_function", "id":name, "signature":"() -> I64",
                "canonical_body": "{ return %d; }" % code, "provided_contract": spec}

    def bind(export, target, current):
        return {"op":"bind", "interface":export, "implementation":target, "expected_implementation":current}

    outputs = {}
    for case in oracle.ROSTER["heldout"]:
        cid = case["id"]
        accepted = [(i, row) for i, row in enumerate(raw["records"][cid]["independent/schema"]["rows"])
                    if oracle.check(cid, row["reply"]) == "accepted"]
        if not accepted:
            outputs[cid] = {"not_submitted": "no accepted registered slot"}
            continue
        slot, record = accepted[0]
        stages = oracle.parse(record["reply"])["stages"]
        initial = dict(zip(BODY, case["initial"], strict=True))
        frames.clear()
        start = perf_counter_ns()
        with TemporaryDirectory(prefix="sglang-actual-projection-") as temp:
            with daemon(str(binary), "--state-dir", temp, "--state-store", "memory") as (url, token):
                transp = Transport(url, token)
                try:
                    client = TestSession(Client(transp, 30))
                    root = client.call("create_package", {"name":"sglang-live-" + cid,
                                                          "language_version":"2.5.8.1.1"})
                    ws = root["workspace_id"]
                    key = {"workspace_id":ws}
                    seed = [
                        {"op":"set_version", "version":"1.0.0", "expected_version":None},
                        {"op":"put_contract", "id":"spec",
                         "rules":[{"kind":"ensures", "predicate":"result >= 0"}]},
                        {"op":"put_interface", "id":"export", "name":"snapshot", "public_contract":local("spec")},
                        put("initial", encode(initial), local("spec")),
                        bind(local("export"), local("initial"), None),
                    ]
                    prep = client.call("apply_change_set", apply_request(ws, 0, cid + "-seed", seed))
                    before = client.call("inspect_workspace", key)
                    ids = prep["identities"]
                    prior = ids["initial"]
                    for i, stage in enumerate(stages, start=1):
                        alias = f"stage{i}"
                        ops = [put(alias, encode(stage), ids["spec"]), bind(ids["export"], local(alias), prior)]
                        if i == 1:
                            error = client.call("apply_change_set",
                                apply_request(ws, 0, cid + "-stale", ops), succeeds=False)
                            assert error["code"] == "StaleRevision"
                            assert client.call("inspect_workspace", key) == before
                        after = client.call("apply_change_set", apply_request(ws, i, cid + "-" + alias, ops))
                        actual = client.call("inspect_workspace", key)
                        export, = actual["exports"]
                        assert actual["revision"] == i + 1 and export["impl_hash"] == after["identities"][alias]
                        assert export["interface_hash"] == ids["export"]
                        prior = export["impl_hash"]
                    commit = client.call("commit_workspace", scope(after))
                    assert commit["snapshot_id"]
                finally:
                    transp.close()
        prepared = []
        for frame in frames:
            request = json.loads(frame["request"])
            adjusted = dict(frame, request_sha256=text_digest(frame["request"]),
                            response_original_sha256=text_digest(frame["response"]))
            body = frame["response"]
            if request.get("params", {}).get("name") == "commit_workspace":
                out, count = re.subn(r'/[^"\\\s]+/sglang-actual-projection-[A-Za-z0-9_]+(?=/packages/)',
                                     '/disposable-study', body)
                assert count == 2
                adjusted["response"] = out
                adjusted["projection"] = "temporary package_path prefix only"
            assert "/tmp/" not in adjusted["response"]
            adjusted["response_published_sha256"] = text_digest(adjusted["response"])
            prepared.append(adjusted)
        outputs[cid] = {"slot":slot, "attempt_sha256":msg_digest(record), "frames":prepared,
                        "total_with_setup_ns":perf_counter_ns()-start}
    return outputs


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--source", type=Path, required=True)
    p.add_argument("--server", type=Path, required=True)
    p.add_argument("record", type=Path)
    a = p.parse_args()
    with a.server.open("rb") as f:
        assert file_digest(f, "sha256").hexdigest() == SERVER_SHA
    evidence = json.loads(a.record.read_bytes())
    assert evidence["seed"] == 37 and not evidence["development"]
    print(json.dumps(edit(a.source, a.server, evidence), sort_keys=True, separators=(",", ":")))
