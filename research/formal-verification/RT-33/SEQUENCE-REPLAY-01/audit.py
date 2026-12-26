"""Independent transcript decision. Run from the repository root with the evidence directory."""
import base64
import gzip
import hashlib
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import time

PIN = "f81f7050a68262db0080f5e768888965b66d078e"
TREE = "ce00c198e5450db1cac54458fe73c1ca55f1073f"
FORMAT = "llmlang-bool-enumeration/v1"
PROFILE = "sequence-bool/v1"
BASE = Path("research/formal-verification/RT-33")
PKG = Path("draft/packages/stdlib")


def check(value, why):
    if not value:
        raise ValueError(why)


def unique(pairs):
    data = dict(pairs)
    check(len(data) == len(pairs), "duplicate JSON key")
    return data


def read(text):
    return json.loads(text, object_pairs_hook=unique)


def compact(value):
    return json.dumps(value, separators=(",", ":"), sort_keys=True)


def digest(value):
    return hashlib.sha256(compact(value).encode()).hexdigest()


def one(rows):
    row, = rows
    return row


def validate_certificate(cert, expected, key, count):
    check(cert["format"] == FORMAT, "format")
    data = base64.b64decode(cert["payload"], validate=True)
    check(data[:64] == key.encode(), "wrong certificate key")
    check(data[64:] == bytes(count), "invalid witness")
    check(data == expected, "published certificate mismatch")


def oracle(name, wire):
    start = time.monotonic_ns()
    result = subprocess.run([os.environ["Z3"], "-in", "-smt2"],
                            input=wire + "\n(check-sat)\n", text=True,
                            capture_output=True, timeout=10)
    print(json.dumps(dict(subject=name, solver=result.args, ns=time.monotonic_ns()-start,
                          stdout=result.stdout, stderr=result.stderr, exit=result.returncode)), flush=True)
    check(result.returncode == 0 and result.stdout.split() == ["unsat"]
          and not result.stderr, "fresh Z3 disagreement")


def inputs(name, subject, runs, obligations):
    manifest, wire = subject["manifest"], subject["wire"]
    count = {"first": 2, "zip": 4}[name]
    check(wire.count("(assert ") == 1 and 2**wire.count("(declare-const ") == count, "domain")
    key = digest([FORMAT, manifest["language_version"], manifest["language_component_registry_digest"], wire])
    pin = dict(format=FORMAT, query_digest=key, implementation_hash=subject["implementation"],
               obligation_hash=subject["obligation_hash"], run_id=subject["run_id"])
    obligation = one(o for o in obligations if o["obligationHash"] == pin["obligation_hash"])
    check(obligation["verificationContextHash"] == subject["verification_context_hash"]
          and obligation["callerImplHash"] == pin["implementation_hash"]
          and obligation["kind"] == "body_conformance", "wrong stdlib subject")
    run = one(r for r in runs if r["runId"] == pin["run_id"]
              and r["obligationHash"] == pin["obligation_hash"])
    check(run["status"] == "VERIFIED", "wrong historical status")
    expected = bytes(subject["payload"])
    validate_certificate(run["certificate"], expected, key, count)
    oracle(name, wire)
    return wire, count, pin, expected


def successful(reply):
    check(reply["isError"] is False, "unexpected MCP error")
    data = reply["structuredContent"]
    check(compact(data) == compact(read(one(reply["content"])["text"])), "MCP content mismatch")
    return data


def verified(reply, workspace, pin, expected, count):
    result = successful(reply)
    check(result["workspace_id"] == workspace and type(result["revision"]) is int
          and result["revision"] == 0 and result["report"]["ok"] is True, "workspace")
    rows = result["report"]["report"]["sequence_checks"]
    row = one(r for r in rows if r.get("verification_run_reuse", {}).get("run_id") == pin["run_id"])
    reuse = row["verification_run_reuse"]
    evidence = row["certificate_evidence"]
    check(row["kind"] == "body_conformance" and row["status"] == "VERIFIED"
          and row["implementation_hash"] == pin["implementation_hash"]
          and row["solver_check"] is False and reuse["solver_check_avoided"] is True
          and reuse["certificate_rechecked"] is True and reuse["obligation_hash"] == pin["obligation_hash"]
          and evidence["source"] == "replayed" and evidence["tools"]["format"] == FORMAT
          and evidence["tools"]["checker"] == "native-complete-valuation/v1"
          and evidence["query_digest"] == row["history_query_digest"] == pin["query_digest"], "replay")
    cert = row["checked_certificate"]
    validate_certificate(cert, expected, pin["query_digest"], count)
    mutation = dict(cert, payload=base64.b64encode(expected[:-1] + bytes([255])).decode())
    try:
        validate_certificate(mutation, expected, pin["query_digest"], count)
    except ValueError as error:
        check(str(error) == "invalid witness", "wrong mutation refusal")
    else:
        raise ValueError("admitted corrupt witness")
    return cert["payload"]


def main(directory):
    source = (BASE / "BOOL-WIRE-REFINEMENT-01/service.json").read_bytes()
    check(hashlib.sha256(source).hexdigest() == "d9e0b47162bee2e37cfec9d969ce460116429bc348b7ad83d0d392bcbbd71044", "source")
    subjects = read(source)["subjects"]
    runs = read((PKG / "verification_runs.json").read_bytes())
    obligations = read((PKG / "verification_obligations.json").read_bytes())
    binary = (directory / "binary.sha256").read_text().split()[0]
    with gzip.open(directory / "raw.jsonl.gz") as stream:
        events = [read(line) for line in stream]
    check(len(events) == 70 and events[0] == dict(commit=PIN, tree=TREE, binary=binary), "header or roster")
    events = iter(events[1:])
    costs = {}

    def rpc(method, params, group):
        event = next(events)
        check(set(event) == {"method", "params", "response", "ns"}
              and event["method"] == method and compact(event["params"]) == compact(params), "RPC order or pins")
        check(type(event["ns"]) is int and event["ns"] >= 0, "missing cost")
        costs[group] = costs.get(group, 0) + event["ns"]
        return event["response"]

    for package in ("builtin", "syscalls", "darwin_io", "stdlib"):
        params = dict(name="import_package", arguments=dict(path="/workspace/seq/draft/packages/" + package))
        snapshot = successful(rpc("tools/call", params, "setup"))["snapshot_id"]
    params = dict(name="open_workspace", arguments=dict(snapshot_id=snapshot))
    opened = successful(rpc("tools/call", params, "setup"))
    check(type(opened["revision"]) is int and opened["revision"] == 0, "initial revision")
    workspace = opened["workspace_id"]
    for name in ("first", "zip"):
        wire, count, pin, expected = inputs(name, subjects[name], runs, obligations)
        for route in ("typed", "wire"):
            for case in ("exact", "short", "cancel", "stale"):
                label = dict(name=name, route=route, case=case)
                check(next(events) == label, "job order")
                tools = rpc("tools/list", {}, "capabilities")["tools"]
                schema = one(t for t in tools if t["name"] == "verify_workspace")["inputSchema"]
                props = schema["properties"]["required_boolean_replay"]["properties"]
                query = props["query"]["properties"]
                check(PROFILE in query["profile"]["enum"] and FORMAT in props["format"]["enum"]
                      and query["rows"]["maximum"] == 256 and query["wire"]["maxLength"] == 8192, "schema")
                request = dict(pin, query=dict(profile=PROFILE, wire=wire, rows=count-int(case == "short")))
                args = dict(workspace_id=workspace, expected_revision=int(case == "stale"),
                            required_boolean_replay=request)
                reply = rpc("tools/call", dict(name="verify_workspace", arguments=args), case)
                local = next(events)
                check(set(local) == {"result", "ns", "polls"} and type(local["ns"]) is int
                      and local["ns"] >= 0 and type(local["polls"]) is int, "local event")
                if case in ("short", "stale"):
                    code = "StaleRevision" if case == "stale" else "BooleanReplayLimit"
                    check(reply["isError"] is True and "structuredContent" not in reply
                          and read(one(reply["content"])["text"])["code"] == code, "server refusal")
                    verdict, polls = dict(status="refused", code=code), 2
                else:
                    payload = verified(reply, workspace, pin, expected, count)
                    if case == "cancel":
                        verdict, polls = dict(status="cancelled"), 4
                    else:
                        canonical = re.sub(r" (?=\((?:declare-const|assert) )", "\n", " ".join(wire.split()))
                        verdict = dict(status="unsat", rows=count, key=pin["query_digest"], evidence=FORMAT,
                                       workspace_id=workspace, revision=0, pin=pin, payload=payload, canonical=canonical)
                        polls = count + 3
                check(compact(local["result"]) == compact(verdict) and local["polls"] == polls, "local outcome")
                print(json.dumps(dict(label, status=verdict["status"], polls=polls, ns=local["ns"])), flush=True)
    check(next(events, None) is None, "extra events")
    print(json.dumps(dict(rpc_ns=costs, jobs=16, rejected_mutations=8, disagreements=0, false_admissions=0)))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
