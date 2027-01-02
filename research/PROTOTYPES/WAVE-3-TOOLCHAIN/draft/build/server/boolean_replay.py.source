"""A stricter client for verify_workspace, with independent Boolean replay."""

import base64
import hashlib
import json

from boolean_evidence import PROFILE, PROOF, Query, Subject, inspect, parse, require


def _digest(value):
    return hashlib.sha256(json.dumps(value, separators=(",", ":"), sort_keys=True).encode()).hexdigest()


def _pin(subject, wire):
    require(type(subject) is Subject)
    obligation = {"kind": "body_conformance", "caller_impl_hash": subject.implementation,
                  "verification_context_hash": subject.verification_context_hash}
    require(_digest(["llmlang-verification-obligation/v1", obligation]) == subject.obligation_hash)
    key = _digest([PROOF, subject.language_version, subject.language_component_registry_digest, wire])
    return dict(format=PROOF, implementation_hash=subject.implementation,
                obligation_hash=subject.obligation_hash, run_id=subject.run_id, query_digest=key)


def _negotiate(client, history_rows):
    tools = client.request("tools/list")["tools"]
    schema, = [tool["inputSchema"] for tool in tools if tool["name"] == "verify_workspace"]
    fields = schema["properties"]["required_boolean_replay"]["properties"]
    query = fields["query"]["properties"]
    if history_rows is not None:
        require(query.get("history_rows") == {
            "type": "integer", "minimum": 0, "maximum": 4294967295})
    require(PROOF in fields["format"]["enum"] and PROFILE in query["profile"]["enum"]
            and query["rows"]["maximum"] == 256 and query["wire"]["maxLength"] == 8192)


def verify_replay(client, workspace_id, revision, subject, wire, *, query=None,
                  rows=256, history_rows=None, cancelled=lambda: False):
    """Verify a pinned preview and check its returned certificate locally.

    A typed Query must agree with the exact, whitespace-sensitive source wire.
    Cancellation is cooperative on the client. Once sent, the preview may be
    recorded on the daemon even if the client subsequently rejects its reply.
    """
    require(type(workspace_id) is str and type(revision) is int and revision >= 0)
    require(type(rows) is int and 0 <= rows <= 256)
    require(history_rows is None or
            (type(history_rows) is int and 0 <= history_rows <= 4294967295))
    decoded = parse(wire)
    if query is None:
        query = decoded
    require(type(query) is Query and query == decoded)
    pin = _pin(subject, wire)
    if cancelled():
        return {"status": "cancelled"}
    _negotiate(client, history_rows)
    if cancelled():
        return {"status": "cancelled"}
    args = dict(workspace_id=workspace_id, expected_revision=revision,
                required_boolean_replay=dict(pin, query=dict(profile=PROFILE, wire=wire, rows=rows)))
    if history_rows is not None:
        args["required_boolean_replay"]["query"]["history_rows"] = history_rows
    reply = client.call_tool("verify_workspace", args)
    if reply["isError"] is True:
        return {"status": "refused", "code": json.loads(reply["content"][0]["text"])["code"]}
    require(reply["isError"] is False)
    result = reply["structuredContent"]
    require(result["workspace_id"] == workspace_id and type(result["revision"]) is int
            and result["revision"] == revision and result["report"]["ok"] is True)
    if history_rows is not None:
        used = result["cache_stats"].get("boolean_history_rows")
        require(type(used) is int and 1 << len(query.names) <= used <= history_rows)
    checks = result["report"]["report"]["sequence_checks"]
    row, = [r for r in checks if r.get("verification_run_reuse", {}).get("run_id") == subject.run_id]
    reuse, evidence = row["verification_run_reuse"], row["certificate_evidence"]
    require(row["kind"] == "body_conformance" and row["status"] == "VERIFIED"
            and row["implementation_hash"] == subject.implementation
            and reuse["obligation_hash"] == subject.obligation_hash
            and reuse["certificate_rechecked"] is True and reuse["solver_check_avoided"] is True
            and row["solver_check"] is False and evidence["source"] == "replayed"
            and evidence["tools"]["checker"] == "native-complete-valuation/v1"
            and evidence["tools"]["format"] == row["checked_certificate"]["format"] == PROOF
            and evidence["query_digest"] == row["history_query_digest"] == pin["query_digest"])
    encoded = row["checked_certificate"]["payload"]
    require(type(encoded) is str and len(encoded) <= 428)
    payload = base64.b64decode(encoded, validate=True)
    verdict = inspect(query, subject, subject, PROOF, payload, wire=wire,
                      rows=rows, cancelled=cancelled)
    if verdict["status"] == "unsat":
        if history_rows is not None:
            verdict["history_rows"] = used
        verdict.update(workspace_id=workspace_id, revision=revision, pin=pin, payload=encoded)
    return verdict
