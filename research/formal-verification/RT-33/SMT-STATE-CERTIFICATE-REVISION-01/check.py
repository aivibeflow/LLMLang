"""Compare ordinary checked-state scopes during a queued edit and isolated peer proof."""

import argparse
import base64
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from hashlib import sha256
from http.client import HTTPConnection
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Event
import time
from unittest.mock import patch
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
FIXTURE = json.loads((HERE / "fixtures.json").read_bytes())
TESTS = "draft/build/server/tests"
PINS = {
    "server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
    "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
    "cvc5": "6aecddf466552b83bb5883756c7955e0c9d5ddcc6d7f45b48c2f6e06a741b102",
    "carcara": "37fa4204911ea77c9a450fd4585cf9c434fc479b4b7cb572fae496102e6c9773",
}


def digest(raw):
    return sha256(raw).hexdigest()


def checked_inputs(args):
    for key, expected in PINS.items():
        assert digest(getattr(args, key).read_bytes()) == expected, key
    for name, expected in PLAN["inputs"].items():
        archived = subprocess.check_output(
            ["git", "-C", args.checkout, "show", f"{PLAN['baseline']}:{name}"], timeout=15
        )
        assert archived == (args.checkout / name).read_bytes() and digest(archived) == expected, name
    changes = subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only",
                                       PLAN["server_source"], PLAN["baseline"], "--", "draft/src/server",
                                       "draft/src/library", "draft/build/server/Cargo.lock"], timeout=15)
    assert not changes


def implementation(label, contract):
    return {"op": "put_function", "id": "make", "signature": FIXTURE[label]["signature"],
            "canonical_body": FIXTURE[label]["canonicalBody"], "provided_contract": contract}


def author(client, label, retain_a=False):
    from mcp_e2e import apply_request, local
    from state_mutation_target import binary, field

    name = FIXTURE["package"]
    workspace = client.call("create_package", {"name": name, "language_version": FIXTURE["language_version"]})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "plain", "rules": []}]
    for subject in ("A", "B"):
        profile = FIXTURE[subject]
        record = f"{name}.{profile['record']}"
        kind = profile["kind"]
        rule = f"nonnegative_{subject}"
        model = f"account_{subject}"
        operations.extend([
            {"op": "put_state_contract", "id": rule, "kind": "structure",
             "state_signature": {"roles": [{"name": "self",
                 "shape": {"fields": [{"path": ["balance"], "type": kind}]}}]},
             "rules": [{"kind": "invariant", "check_boundary": "operation_exit",
                        "predicate": binary("ge", field("balance"), {"op": "int", "value": 0})}]},
            {"op": "put_structure", "id": model, "name": record, "parents": [],
             "fields": [{"name": "balance", "type": kind}], "copy_policy": "copyable",
             "contract_hash": local(rule)},
            {"op": "bind_structure", "name": record, "structure": local(model), "expected_structure": None},
        ])
    operations.extend([
        implementation(label, local("plain")),
        {"op": "put_interface", "id": "make_api", "name": "make", "public_contract": local("plain")},
        {"op": "bind", "interface": local("make_api"), "implementation": local("make"),
         "expected_implementation": None},
    ])
    if retain_a:
        operations.append(implementation("A", local("plain")) | {"id": "retained_A"})
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                                                        "initial", operations))


def rebind(work, old_ids, anchor, label):
    from mcp_e2e import apply_request, local

    operations = [implementation(label, anchor["plain"]),
                  {"op": "bind", "interface": anchor["make_api"], "implementation": local("make"),
                   "expected_implementation": old_ids["make"]}]
    return apply_request(work["workspace_id"], work["revision"], f"to-{label}", operations)


def dispatch(session, name, arguments, identifier, sent=None):
    """Use an independent ordinary loopback HTTP connection, without emitting authentication data."""
    transport = session.client._transport
    route = urlsplit(transport._url)
    assert route.scheme == "http" and route.hostname == "127.0.0.1"
    headers = transport._headers | {"Content-Type": "application/json"}
    message = json.dumps({"jsonrpc": "2.0", "id": identifier, "method": "tools/call",
                          "params": {"name": name, "arguments": arguments}})
    conn = HTTPConnection(route.hostname, route.port, timeout=10)
    try:
        conn.request("POST", route.path, body=message, headers=headers)
        if sent:
            sent.set()
        result = conn.getresponse()
        assert result.status == 200
        body = json.loads(result.read())
        assert body["id"] == identifier and "error" not in body
        wrapped = body["result"]
        assert not wrapped.get("isError"), wrapped
        return wrapped["structuredContent"]
    finally:
        conn.close()


def load_rows(directory):
    log = directory / "checker.jsonl"
    return [json.loads(row) for row in log.read_text().splitlines()] if log.exists() else []


def marks(directory):
    sink = directory / "solver"
    return {path: path.stat().st_size for path in sink.iterdir()}


def trace_rows(directory, offsets):
    prefix = b"(reset)\n"
    results = []
    for path in sorted((directory / "solver").iterdir()):
        data = path.read_bytes()[offsets.get(path, 0):]
        for script in data.split(prefix)[1:]:
            if b"(check-sat)\n" in script:
                results.append(script.decode())
    return sorted(results)


def start(args, stack, directory, checker):
    from mcp_e2e import server
    from package_certificates_target import traced_z3

    directory.mkdir()
    env = {"Z3": str(args.z3), "LLMLANG_CERTIFICATE_CVC5": str(args.cvc5),
           "LLMLANG_CERTIFICATE_CARCARA": str(checker), "STATE_REVISION_CARCARA": str(args.carcara),
           "STATE_REVISION_RECEIPTS": str(directory), "LC_ALL": "C"}
    with patch.dict(os.environ, env):
        proxy, logs = traced_z3(directory)
        logs.rename(directory / "solver")
        text = proxy.read_text().replace(str(logs), str(directory / "solver"))
        proxy.write_text(text)
        with patch.dict(os.environ, {"Z3": str(proxy)}):
            return stack.enter_context(server(args.server, directory / "state", state_store="sqlite"))


def record(client, work, result, ids, after_edit=False):
    from mcp_e2e import read_object
    from mcp_client import RpcError

    envelope = result.get("verification", result)
    report = envelope["report"]["report"]
    selected, = [row for row in report["state_construction_checks"] if row["implementation_hash"] == ids["make"]]
    runs = []
    unaddressable = 0
    for run_id in envelope.get("run_ids", []):
        root = f"llmlang://workspace/{work['workspace_id']}/object"
        try:
            run = read_object(client, f"{root}/verification_runs/{run_id}")["row"]
        except RpcError as error:
            assert after_edit and str(error) == "Resource unavailable", error
            unaddressable += 1
            continue
        obligation = read_object(client, f"{root}/verification_obligations/{run['obligation_hash']}")["row"]
        if obligation["kind"] == "structure_contract_check" and obligation["caller_impl_hash"] == ids["make"]:
            runs.append({"obligation": obligation, "status": run["status"]})
    return {"status": report["status"], "selected": selected, "runs": runs,
            "unaddressable_run_ids_after_edit": unaddressable,
            "other_construction_rows": [
                {"implementation_hash": row["implementation_hash"], "struct_impl_hash": row["struct_impl_hash"],
                 "status": row["status"], "certificate_query_digest": row["certificate_query_digest"],
                 "has_certificate": "checked_certificate" in row}
                for row in report["state_construction_checks"] if row["implementation_hash"] != ids["make"]
            ],
            "cache": envelope.get("cache_stats"), "error": result.get("code")}


def stage(client, work, ids, directory, operation="verify_workspace", succeeds=True):
    from mcp_e2e import scope

    offset = len(load_rows(directory))
    wire_marks = marks(directory)
    result = client.call(operation, scope(work), succeeds=succeeds)
    return record(client, work, result, ids) | {"checker": load_rows(directory)[offset:],
                                                "solver": trace_rows(directory, wire_marks)}


def hold(directory):
    deadline = time.monotonic() + 3
    while not (directory / "held").is_file():
        if time.monotonic() >= deadline:
            raise TimeoutError("the real Carcara recheck did not reach the observation barrier")
        time.sleep(0.002)


def race(client, peer, a, peer_a, directory, peer_directory):
    from mcp_e2e import scope

    offset = len(load_rows(directory))
    wire_marks = marks(directory)
    (directory / "arm").touch()
    submitted = Event()
    with ThreadPoolExecutor(max_workers=2) as active:
        current = active.submit(dispatch, client, "verify_workspace", scope(a), 901)
        try:
            hold(directory)
            assert not current.done()
            edit = active.submit(dispatch, client, "apply_change_set", rebind(a, a["identities"], a["identities"], "B"),
                                 902, submitted)
            assert submitted.wait(0.3)
            isolated = stage(peer, peer_a, peer_a["identities"], peer_directory)
            assert not current.done() and not edit.done(), "original request or queued edit finished before release"
        finally:
            (directory / "release").touch()
        result = current.result(timeout=10)
        changed = edit.result(timeout=10)
    warm = record(client, a, result, a["identities"], after_edit=True) | {"checker": load_rows(directory)[offset:],
                                                        "solver": trace_rows(directory, wire_marks)}
    assert changed["revision"] == a["revision"] + 1
    return warm, isolated, changed


def stale(client, old, changed, directory):
    from mcp_e2e import scope

    offset = len(load_rows(directory))
    wire_marks = marks(directory)
    replies = {action: client.call(action, scope(old), succeeds=False)["code"]
               for action in ("verify_workspace", "commit_workspace")}
    assert set(replies.values()) == {"StaleRevision"}
    assert len(load_rows(directory)) == offset and not trace_rows(directory, wire_marks)
    assert client.call("inspect_workspace", {"workspace_id": old["workspace_id"]})["revision"] == changed["revision"]
    return replies


def source_record(client, work, label):
    from mcp_e2e import read_object

    root = f"llmlang://workspace/{work['workspace_id']}/object"
    selected = work["identities"]["make"]
    fn = read_object(client, f"{root}/functions/{selected}")["row"]
    signature = read_object(client, f"{root}/function_signatures/{fn['function_signature_hash']}")["row"]
    structure = work["identities"][f"account_{label}"]
    arguments, separator, result = signature["function_signature_content"].partition(" -> ")
    assert separator and json.loads(result) == {"struct_impl_hash": structure}, signature
    assert arguments == f"(amount: {FIXTURE[label]['kind']})", signature
    assert fn["canonical_body"] == f"{{ Record_{structure} {{ balance : amount }} }}"
    return {"function": fn, "signature": signature}


def certificate_id(row):
    cert = row["selected"]["checked_certificate"]
    return digest(base64.b64decode(cert["payload"], validate=True))


def one(args, root):
    from mcp_e2e import apply_request, published_verification_runs, read_object, scope

    checker = root / "carcara"
    checker.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(HERE / "checker.py")]) + ' "$@"\n')
    checker.chmod(0o700)
    shared, positive, negative, roster = (root / name for name in ("shared", "peer-A", "peer-B", "peer-B-roster"))
    with ExitStack() as connections:
        client = start(args, connections, shared, checker)
        peer = start(args, connections, positive, checker)
        isolated_bad = start(args, connections, negative, checker)
        if args.literal_diagnostic:
            literal = author(client, "literal_diagnostic")
            return stage(client, literal, literal["identities"], shared)
        isolated_roster = start(args, connections, roster, checker)
        roster_b = author(isolated_roster, "B", retain_a=True)
        a = author(client, "A")
        peer_a = author(peer, "A")
        peer_b = author(isolated_bad, "B")
        anchor = a["identities"]
        assert peer_a["identities"] == anchor
        selected_a = source_record(client, a, "A")
        selected_b = source_record(isolated_bad, peer_b, "B")
        assert selected_a == source_record(peer, peer_a, "A")
        first = stage(client, a, anchor, shared)
        assert first["selected"].get("certificate_evidence", {}).get("source") == "generated", first
        warm, cold_a, b = race(client, peer, a, peer_a, shared, positive)
        assert b["identities"]["make"] == peer_b["identities"]["make"] != anchor["make"]
        assert warm["selected"]["solver_check"] is False
        assert warm["selected"]["verification_run_reuse"]["source"] == "local"
        assert certificate_id(first) == certificate_id(warm) == certificate_id(cold_a)
        expired = stale(client, a, b, shared)
        edited_b = stage(client, b, b["identities"], shared)
        fresh_b = stage(isolated_bad, peer_b, peer_b["identities"], negative)
        fresh_roster = stage(isolated_roster, roster_b, roster_b["identities"], roster)
        refused = stage(client, b, b["identities"], shared, operation="commit_workspace", succeeds=False)
        assert refused["error"] == "VerificationFailed" and not (shared/"state"/"packages"/FIXTURE["package"]/"1").exists()
        restored = client.call("apply_change_set", rebind(b, b["identities"], anchor, "A"))
        assert restored["identities"]["make"] == anchor["make"]
        renewed = stage(client, restored, anchor, shared)
        assert certificate_id(renewed) == certificate_id(first)
        still_refused = stage(client, restored, anchor, shared, operation="commit_workspace", succeeds=False)
        assert still_refused["error"] == "VerificationFailed" and still_refused["selected"]["status"] == "VERIFIED"
        old_impl = b["identities"]["make"]
        assert any(row["implementation_hash"] == old_impl and row["status"] == "REJECTED"
                   for row in still_refused["other_construction_rows"])
        workspace = restored["workspace_id"]
        current = read_object(client, f"llmlang://workspace/{workspace}/object/functions/{old_impl}")
        cleaned = client.call("apply_change_set", apply_request(workspace, restored["revision"], "remove-unselected-B", [
            {"op": "remove_object", "table": "functions", "identity": old_impl,
             "expected_hash": current["content_hash"]},
        ]))
        again = stage(client, cleaned, anchor, shared)
        assert again["selected"]["status"] == "VERIFIED" and not again["other_construction_rows"]
        assert certificate_id(again) == certificate_id(first)
        reply = client.call("commit_workspace", scope(cleaned))
        package = Path(reply["package_path"])
        ledger = [(run, obligation) for run, obligation in published_verification_runs(package)
                  if obligation["kind"] == "structure_contract_check" and obligation["callerImplHash"] == anchor["make"]]
        evidence = [{"status": run["status"], "obligation": obligation, "certificate": run.get("certificate")}
                    for run, obligation in ledger]
        assert any(item["status"] == "VERIFIED" and item["certificate"] == renewed["selected"]["checked_certificate"]
                   for item in evidence)
        manifest = json.loads((package / "manifest.json").read_bytes())
        return {"source_records": {"A": selected_a, "B": selected_b}, "A": first, "A_warm": warm,
                "A_fresh_peer": cold_a, "stale_A": expired,
                 "B": edited_b, "B_fresh": fresh_b, "B_fresh_roster": fresh_roster,
                "B_commit": refused, "A_restored": renewed,
                "A_commit_with_retained_B": still_refused, "A_after_exact_removal": again,
                "revisions": [a["revision"], b["revision"], restored["revision"], cleaned["revision"]],
                "publication": {"snapshot_id": reply["snapshot_id"], "history": evidence,
                                "cache_stats": reply["cache_stats"], "manifest": manifest},
                "isolated_peer_completed_during_hold": True, "edit_completed_after_release": True}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--literal-diagnostic", action="store_true")
    for name in ("checkout", *PINS):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    checked_inputs(args)
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import shutdown_suite_daemons

    with TemporaryDirectory(prefix="state-revision-evidence-") as tmp:
        try:
            result = one(args, Path(tmp))
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PLAN["baseline"], "tools": PINS, "observed": result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
