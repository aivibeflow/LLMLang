"""Measure acknowledged cancellation notices at the ordinary MCP boundary."""
from argparse import ArgumentParser
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import runpy
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Event
import time
from unittest.mock import patch
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
ROOT = Path("research/formal-verification/RT-33")
PRIOR = ROOT / "RECORD-CLAIM-REUSE-01"
TESTS = Path("draft/build/server/tests")
VERIFY_ID = 700
NOTICE = "notifications/cancelled"


def digest(raw):
    return sha256(raw).hexdigest()


def send(route, message, sent=None):
    endpoint, headers = route
    assert endpoint.scheme == "http" and endpoint.hostname == "127.0.0.1"
    connection = HTTPConnection(endpoint.hostname, endpoint.port, timeout=10)
    try:
        connection.request("POST", endpoint.path, body=json.dumps({"jsonrpc": "2.0", **message}),
                           headers=headers | {"Content-Type": "application/json"})
        if sent is not None:
            sent.set()
        response = connection.getresponse()
        body = response.read()
        return response.status, json.loads(body) if body else None
    finally:
        connection.close()


def gate_file(path):
    deadline = time.monotonic() + 5
    while time.monotonic() < deadline:
        if path.is_file():
            value = path.read_text()
            if value:
                return value
        time.sleep(0.005)
    raise TimeoutError("no actual solver response found")


def normalized(log):
    rows = []
    for line in log.read_text().splitlines():
        data = json.loads(line)
        wire = [text for text in data["wire"] if not text.startswith("(set-option :timeout ")]
        rows.append({"wire": wire, "response": data["response"]})
    return rows


def rows_of(answer):
    report = answer["report"]["report"]
    return {"status": report["status"],
            "rows": sorted([row["kind"], row["status"]] for row in report["record_result_checks"])}


def once(args, helper, scratch, label, operation, arm):
    from mcp_e2e import server, stop_suite_daemon

    scratch.mkdir()
    state = scratch / "state"
    wrapper = scratch / "z3"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(HERE / "backend.py")]) + ' "$@"\n')
    wrapper.chmod(0o700)
    env = {"Z3": str(wrapper), "LLMLANG_NOTICE_TEST": str(scratch), "LLMLANG_NOTICE_Z3": str(args.z3)}
    try:
        with patch.dict(os.environ, env), server(args.server, state, state_store="sqlite") as session:
            return run_route(helper, session, scratch, label, operation, arm)
    finally:
        (scratch / "release").touch()
        stop_suite_daemon(state)


def run_route(helper, session, scratch, label, operation, arm):
    from mcp_e2e import published_verification_runs, scope

    work = helper["author"](session, label, "1")
    request = scope(work)
    transport = session.client._transport
    assert transport._headers.get("Mcp-Session-Id")
    route = urlsplit(transport._url), dict(transport._headers)
    message = {"method": "tools/call", "id": VERIFY_ID,
               "params": {"name": operation, "arguments": request}}
    notify_id = VERIFY_ID if arm == "target" else VERIFY_ID + 1
    body = {"method": NOTICE, "params": {"requestId": notify_id, "reason": "controlled research cancellation"}}
    with ThreadPoolExecutor(max_workers=2) as threads:
        request_future = threads.submit(send, route, message)
        notice_future = None
        try:
            held = gate_file(scratch / "held")
            assert held == ("sat" if label == "wrong" else "unsat")
            assert not request_future.done()
            if arm != "plain":
                delivered = Event()
                notice_future = threads.submit(send, route, body, delivered)
                assert delivered.wait(2)
            Event().wait(0.35)
            complete_before_release = request_future.done()
            ack_before_release = notice_future.done() if notice_future else None
        finally:
            (scratch / "release").touch()
        code, response = request_future.result(timeout=12)
        notice = notice_future.result(timeout=12) if notice_future else None
    assert code == 200 and response["id"] == VERIFY_ID
    assert notice in (None, (202, None))
    gated_rows = normalized(scratch / "commands")
    first_check = next(row for row in gated_rows if "(check-sat)" in row["wire"])
    assert held in first_check["response"]
    result = response["result"]
    payload = result.get("structuredContent")
    if payload is None:
        payload = json.loads(result["content"][0]["text"])
    if operation == "verify_workspace":
        report = rows_of(payload)
        publication = None
    elif label == "wrong":
        assert result["isError"] and payload["code"] == "VerificationFailed"
        report = rows_of(payload["verification"])
        publication = {"code": payload["code"]}
    else:
        assert not result.get("isError", False) and "snapshot_id" in payload
        runs = published_verification_runs(Path(payload["package_path"]))
        summary = sorted([obligation["kind"], run["status"], run["obligationHash"]]
                         for run, obligation in runs)
        report = {"status": "VERIFIED", "rows": [row[:2] for row in summary]}
        publication = {"code": "published", "runs": summary}
    followup = rows_of(session.call("verify_workspace", request)) if not (
        operation == "commit_workspace" and label != "wrong") else None
    diag_code, diag = send(route, body | {"id": 702})
    assert diag_code == 200 and diag["error"]["code"] == -32601
    return {
        "held_response": held, "notice": {"message": body, "http_status": notice[0]} if notice else None,
        "completed_before_release": complete_before_release, "ack_before_release": ack_before_release,
        "id_bearing_diagnostic": diag["error"]["code"], "publication": publication,
        "final_status": report, "followup": followup, "ordinary_smt": gated_rows,
    }


def check(args):
    pinned = {}
    for path in (PRIOR / "check.py", PRIOR / "bodies.json", TESTS / "mcp_e2e.py",
                 Path("draft/build/server/mcp_client.py"), Path("draft/src/server/main.rs"),
                 Path("draft/src/server/http.rs"), Path("draft/src/server/z3_solver.rs")):
        raw = (args.checkout / path).read_bytes()
        claim = subprocess.check_output(["git", "-C", args.checkout, "show", f"{PROTOCOL['baseline']}:{path}"])
        assert raw == claim
        pinned[str(path)] = digest(raw)
    helper = runpy.run_path(str(args.checkout / PRIOR / "check.py"))
    fixture = helper["FIXTURE"]
    assert "Pair { value: sample, tag: 1u8 }" in fixture["canonicalBody"]
    sys.path.insert(0, str(args.checkout / TESTS))
    sys.path.insert(0, str(args.checkout / "draft/build/server"))
    observed = {}
    with TemporaryDirectory(prefix="typed-cancel-") as directory:
        for label in ("A", "wrong"):
            for operation in ("verify_workspace", "commit_workspace"):
                for arm in ("plain", "target", "other"):
                    key = f"{label}/{operation}/{arm}"
                    observed[key] = once(args, helper, Path(directory) / key.replace("/", "-"), label, operation, arm)
    return {"baseline": PROTOCOL["baseline"], "pinned_sources": pinned,
            "server_sha256": digest(args.server.read_bytes()), "z3_sha256": digest(args.z3.read_bytes()),
            "routes": observed}


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "z3"):
        parser.add_argument(name, type=lambda x: Path(x).resolve(strict=True))
    print(json.dumps(check(parser.parse_args()), sort_keys=True, indent=2))
