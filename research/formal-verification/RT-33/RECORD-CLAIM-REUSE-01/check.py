"""Ordinary record-result evidence across an exact consumed-claim change."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shlex
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
FIXTURE = json.loads((HERE / "bodies.json").read_text())
PACKAGE = FIXTURE["package"]
EXPORT = PACKAGE + ".make"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fixed_operations(version):
    from mcp_e2e import local

    return [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_structure", "id": "record", "name": FIXTURE["record"], "copy_policy": "copyable",
         "parents": [], "fields": [{"name": name, "type": "U8"} for name in ("value", "tag")]},
        {"op": "bind_structure", "name": FIXTURE["record"], "structure": local("record"),
         "expected_structure": None},
    ]


def selected_operations(label):
    from mcp_e2e import local

    return [
        {"op": "put_contract", "id": "contract",
         "rules": [{"kind": "ensures", "predicate": FIXTURE["predicates"][label]}]},
        {"op": "put_function", "id": "impl", "signature": FIXTURE["signature"],
         "canonical_body": FIXTURE["canonicalBody"], "provided_contract": local("contract")},
        {"op": "put_interface", "id": "api", "name": EXPORT, "public_contract": local("contract")},
        {"op": "bind", "interface": local("api"), "implementation": local("impl"),
         "expected_implementation": None},
    ]


def author(client, label, version):
    from mcp_e2e import apply_request

    workspace = client.call("create_package", {"name": PACKAGE, "language_version": FIXTURE["languageVersion"]})
    return client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], "initial",
        [*fixed_operations(version), *selected_operations(label)]))


def revise(client, work, ids, version, old_version, label):
    from mcp_e2e import apply_request, read_object

    workspace = work["workspace_id"]
    remove = []
    for table, role in (("functions", "impl"), ("interfaces", "api"), ("contracts", "contract")):
        key = ids[role]
        object_ = read_object(client, f"llmlang://workspace/{workspace}/object/{table}/{key}")
        remove.append({"op": "remove_object", "table": table, "identity": key,
                       "expected_hash": object_["content_hash"]})
    return client.call("apply_change_set", apply_request(
        workspace, work["revision"], label,
        [{"op": "set_version", "version": version, "expected_version": old_version},
         {"op": "unbind", "name": EXPORT, "expected_implementation": ids["impl"]},
         *remove, *selected_operations(label)]))


def selected_rows(result, selection):
    report = result["report"]["report"]
    checks = report["record_result_checks"]
    assert {row["kind"] for row in checks} == {"body_conformance", "public_refinement"}, checks
    assert len(checks) == 2
    for row in checks:
        assert row["implementation_hash"] == selection["impl"], checks
        assert row["contract_hash"] == selection["contract"], checks
        assert row["struct_impl_hash"] == selection["record"], checks
    return checks


def observe(client, work, ids, journal, trace=None):
    from mcp_e2e import scope

    offset = trace.stat().st_size if trace is not None and trace.exists() else 0
    start = journal.stat().st_size
    verified = client.call("verify_workspace", scope(work))
    events = [json.loads(row) for row in journal.read_bytes()[start:].splitlines()]
    starts = [event for event in events if (event["category"], event["step"]) == ("solver", "Z3")]
    report = verified["report"]["report"]
    rows = selected_rows(verified, ids)
    receipt = {"status": report["status"], "reused": report["reused_state_checks"], "z3_calls": len(starts),
               "rows": rows, "failures": [x["kind"] for x in verified["failures"]]}
    if trace is not None:
        receipt["requests"] = selected_requests(trace.read_bytes()[offset:].decode())
    return receipt


def publish(client, work, selection, supported=True):
    from mcp_e2e import published_verification_runs, scope

    reply = client.call("commit_workspace", scope(work), succeeds=supported)
    if not supported:
        assert reply["code"] == "VerificationFailed"
        return {"refused": reply["code"], "rows": selected_rows(reply["verification"], selection)}
    runs = published_verification_runs(Path(reply["package_path"]))
    obligations = {}
    verifier = {}
    for run, obligation in runs:
        if obligation.get("callerImplHash") == selection["impl"] and obligation["kind"] in ("body_conformance", "public_refinement"):
            assert run["status"] == "VERIFIED"
            obligations[obligation["obligationHash"]] = obligation
            verifier[obligation["kind"]] = {"status": run["status"], "toolchainDigest": run["toolchainDigest"],
                                             "hasCertificate": "certificate" in run}
    assert len(obligations) == 2
    return {"published": True, "snapshot_id": reply["snapshot_id"], "obligations": obligations, "verifier": verifier}


def set_up(state, args, journal, trace=None):
    from mcp_e2e import server

    solver = args.z3
    if trace is not None:
        solver = trace.with_suffix(".sh")
        solver.write_text("#!/bin/sh\n"
                          f"tee {shlex.quote(str(trace))} | "
                          f"{shlex.quote(str(args.z3))} \"$@\"\n")
        solver.chmod(0o755)
    env = {"Z3": str(solver), "LLMLANG_TIMING_JOURNAL": str(journal)}
    journal.touch()
    return patch.dict(os.environ, env), server(args.server, state)


def edit_track(base, args, wire=False):
    from mcp_e2e import apply_request, stop_suite_daemon

    name = "edited-wire" if wire else "edited"
    state = base / name
    journal = base / (name + ".jsonl")
    trace = base / (name + ".smt2") if wire else None
    environment, session = set_up(state, args, journal, trace)
    results = {}
    try:
        with environment, session as client:
            work = author(client, "A", "1")
            record = work["identities"]["record"]
            for label, version, next_label, next_version in (
                ("A", "1", "B", "2"), ("B", "2", "wrong", "3"), ("wrong", "3", None, None),
            ):
                ids = {**work["identities"], "record": record}
                results[label] = {"ids": ids, "first": observe(client, work, ids, journal, trace),
                                  "repeat": observe(client, work, ids, journal, trace),
                                  "commit": publish(client, work, ids, label != "wrong")}
                if next_label is not None:
                    opened = client.call("open_workspace", {"snapshot_id": results[label]["commit"]["snapshot_id"]})
                    if label == "A":
                        advanced = client.call("apply_change_set", apply_request(
                            opened["workspace_id"], opened["revision"], "version-only",
                            [{"op": "set_version", "version": next_version, "expected_version": version}]))
                        results["version_only"] = observe(client, advanced, ids, journal, trace)
                        opened = client.call("open_workspace", {"snapshot_id": results[label]["commit"]["snapshot_id"]})
                    work = revise(client, opened, ids, next_version, version, next_label)
    finally:
        stop_suite_daemon(state)
    return results


def fresh_track(base, label, version, args, wire=False, name=None):
    from mcp_e2e import stop_suite_daemon

    name = name or label + ("-wire" if wire else "-fresh")
    state = base / name
    journal = base / (name + ".jsonl")
    trace = base / (name + ".smt2") if wire else None
    environment, session = set_up(state, args, journal, trace)
    try:
        with environment, session as client:
            work = author(client, label, version)
            ids = work["identities"]
            observed = observe(client, work, ids, journal)
            if not wire:
                return {"ids": ids, "first": observed, "commit": publish(client, work, ids, label != "wrong")}
    finally:
        stop_suite_daemon(state)
    selected = selected_requests(trace.read_text())
    assert selected, trace.read_text()
    return {"ids": ids, "rows": observed["rows"], "requests": selected}


def selected_requests(stream):
    blocks = re.findall(
        r'\(reset\)\n(?:(?!\(reset\)).)*?\(check-sat\)\n\(echo "llmlang-response-end"\)\n',
        stream, re.S)
    selected = [block for block in blocks if "(declare-const record_input_0 Int)" in block]
    for item in selected:
        assert "(define-fun record_actual_0 () Int record_input_0)" in item
        assert "(define-fun record_actual_1 () Int 1)" in item
    return selected


def formula(query):
    lines = query.splitlines()
    assert lines[0] == "(reset)" and lines[-2:] == ["(check-sat)", '(echo "llmlang-response-end")']
    filtered = [line for line in lines[:-2] if not line.startswith("(set-option :timeout ")]
    return "\n".join(filtered) + "\n"


def grounded(request, args, label):
    base = formula(request)
    queries = [f"(push 1)\n(assert (= record_input_0 {value}))\n(check-sat)\n(pop 1)\n"
               for value in range(256)]
    response = subprocess.run([args.z3, "-in", "-smt2"], input=base + "".join(queries), text=True,
                              capture_output=True, timeout=30, check=True)
    observed = response.stdout.splitlines()
    assert not response.stderr and len(observed) == 256
    claimed_tag = int(FIXTURE["predicates"][label].split("tag = ")[1][0])
    expected = ["unsat" if (value, 1) == (value, claimed_tag) else "sat" for value in range(256)]
    assert observed == expected
    return {"sat": observed.count("sat"), "unsat": observed.count("unsat"),
            "input_range": [0, 255], "tag_actual": 1, "tag_claimed": claimed_tag}


def run(args):
    with tempfile.TemporaryDirectory(prefix="llmlang-record-scope-") as temporary:
        base = Path(temporary)
        edit = edit_track(base, args)
        edited_wire = edit_track(base, args, wire=True)
        fresh, captured, groundings = {}, {}, {}
        for label, version in (("A", "1"), ("B", "2"), ("wrong", "3")):
            fresh[label] = fresh_track(base, label, version, args)
            captured[label] = fresh_track(base, label, version, args, wire=True)
            unique = {formula(query): query for query in captured[label]["requests"]}
            groundings[label] = [grounded(query, args, label) for query in unique.values()]
        fresh["version_only"] = fresh_track(base, "A", "2", args, name="version-only-fresh")
    return {"server_sha256": digest(args.server), "z3_sha256": digest(args.z3),
            "base": json.loads((HERE / "protocol.json").read_text())["baseline"],
            "fixture_sha256": digest(HERE / "bodies.json"), "python": platform.python_version(),
            "edit_track": edit, "edited_wire": edited_wire, "fresh": fresh, "wire": captured, "grounding": groundings}


def main():
    parser = argparse.ArgumentParser()
    for name in ("root", "server", "z3", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    for key in ("root", "server", "z3"):
        setattr(args, key, getattr(args, key).resolve())
    for directory in ("draft/build/server", "draft/build/server/tests"):
        sys.path.insert(0, str(args.root / directory))
    args.output.write_text(json.dumps(run(args), sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
