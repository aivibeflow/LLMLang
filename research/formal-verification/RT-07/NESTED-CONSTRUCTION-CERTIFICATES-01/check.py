"""Trace ordinary Alethe evidence through exact nested construction paths."""

import argparse
from base64 import b64decode
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import shlex
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODIES_PATH = HERE / "bodies.json"
BODIES = {name: row["canonicalBody"] for name, row in json.loads(BODIES_PATH.read_bytes()).items()}
TESTS = "draft/build/server/tests"
PROXY = "research/formal-verification/RT-33/SMT-EXTERNAL-CERTIFICATE-CACHE-01/checker-proxy.py"
PRIOR = "research/formal-verification/RT-33/SMT-EXTERNAL-CERTIFICATE-CACHE-01/evidence.json"
SERVER_REVISION = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
PART = "cert_part.Part"
PANEL = "cert_panel.Outer"
FORMAT = "alethe/carcara-qf-lia-v1"
PATHS = ("enclosing", "left", "right")


def digest(path):
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def key(semantics, query):
    return sha256(json.dumps(["llmlang-certificate-query/v1", FORMAT, semantics, query],
                             separators=(",", ":")).encode()).hexdigest()


def wire(path, value):
    operator = "<=" if path == "enclosing" else ">="
    literal = str(value) if value >= 0 else f"(- {-value})"
    return f"(set-logic QF_LIA)\n(assert (not ({operator} {literal} 0)))\n(check-sat)\n(exit)\n"


def open_part(client):
    from associated_operations_target import EDITION, PLAIN, function, publish_as, version
    from mcp_e2e import apply_request, local, scope
    from state_composition_target import invariant

    ws = client.call("create_package", {"name": "cert_part", "language_version": EDITION})
    applied = client.call("apply_change_set", apply_request(ws["workspace_id"], 0, "part", [
        version("1"), PLAIN, invariant("part_rules", ["amount"], "ge"),
        {"op": "put_structure", "id": "part", "name": PART, "copy_policy": "copyable", "parents": [],
         "fields": [{"name": "amount", "type": "I64"}], "contract_hash": local("part_rules")},
        {"op": "bind_structure", "name": PART, "structure": local("part"), "expected_structure": None},
        function("marker", "() -> I64", BODIES["part_marker"]), *publish_as("marker"),
    ]))
    return client.call("commit_workspace", scope(applied)), applied["identities"]


def open_panel(client, part, ids, label):
    from associated_operations_target import EDITION, PLAIN, function, publish_as, version
    from mcp_e2e import apply_request, local
    from state_composition_target import invariant

    ws = client.call("create_package", {"name": "cert_panel", "language_version": EDITION})
    fields = [{"name": direction, "type": {"struct_impl_hash": ids["part"]}} for direction in ("left", "right")]
    applied = client.call("apply_change_set", apply_request(ws["workspace_id"], 0, label, [
        version(label.replace("_", "-")), PLAIN,
        {"op": "pin_dependency", "name": "cert_part", "version": part["version"], "expected_version": None},
        invariant("outer_rules", ["right", "amount"], "le"),
        {"op": "put_structure", "id": "outer", "name": PANEL, "copy_policy": "copyable", "parents": [],
         "fields": fields, "contract_hash": local("outer_rules")},
        {"op": "bind_structure", "name": PANEL, "structure": local("outer"), "expected_structure": None},
        function("make", f"() -> Structure<{PANEL}>", BODIES[label]), *publish_as("make"),
    ]))
    return applied


def constructor_rows(reply, implementation):
    rows = reply["report"]["report"].get("state_construction_checks", [])
    found = {}
    for row in rows:
        if row["implementation_hash"] == implementation:
            site = "/".join(row["component_path"]) or "enclosing"
            assert site not in found
            found[site] = row
    return found


def assert_rows(rows, expected, semantics, ids, part_ids):
    """Tie exact row paths, invariant identities and canonical query keys to source constants."""
    assert set(rows) == set(PATHS), rows
    for path, row in rows.items():
        outer = path == "enclosing"
        value = expected["left"] if path == "left" else expected["right"]
        assert row["root_struct_impl_hash"] == ids["outer"]
        assert row["struct_impl_hash"] == (ids["outer"] if outer else part_ids["part"])
        assert row["contract_hash"] == (ids["outer_rules"] if outer else part_ids["part_rules"])
        assert row["certificate_query_digest"] == key(semantics, wire(path, value)), (path, row, wire(path, value))
        satisfies = (value <= 0) if outer else (value >= 0)
        assert row["status"] == ("VERIFIED" if satisfies else "REJECTED")
        if not satisfies:
            assert row["state"] == {"amount": value} and row["solver_check"] and "checked_certificate" not in row


def initial(client, part, part_ids, semantics):
    from mcp_e2e import scope

    output = {}
    for label in ("reference", "right_fault", "computed"):
        applied = open_panel(client, part, part_ids, label)
        ids = applied["identities"]
        selected = client.call("inspect_spg", {"workspace_id": applied["workspace_id"]})["tables"]["functions"][ids["make"]]
        source = selected["canonicalBody"]
        assert "Record_" + ids["outer"] in source and source.count("Record_" + part_ids["part"]) == 2
        preview = client.call("verify_workspace", scope(applied))
        report = preview["report"]["report"]
        rows = constructor_rows(preview, ids["make"])
        positive = label == "reference"
        if label != "computed":
            values = re.findall(r"amount\s*:\s*(-?\s*[0-9]+)i64", source)
            parsed = [int(value.replace(" ", "")) for value in values]
            assert parsed == ([0, -1] if label == "right_fault" else [0, 0]), source
            assert_rows(rows, {"left": parsed[0], "right": parsed[1]}, semantics, ids, part_ids)
        else:
            assert report["status"] == "UNSUPPORTED", report
            assert not any(row.get("checked_certificate") for row in rows.values())
        assert preview["report"]["ok"] == positive
        result = client.call("commit_workspace", scope(applied), succeeds=positive)
        if positive:
            published = result["package_path"]
        else:
            assert result["code"] == "VerificationFailed"
        output[label] = {"source": source, "selected": ids, "checks": rows,
                         "overall": report["status"], "publication": "published" if positive else result["code"]}
    return published, output


def package_graph(library, positive, part_ids, reference, semantics):
    """Read exact stored source and project both invariant scopes independently."""
    def row(package, table, column, value):
        result, = [item for item in json.loads((Path(package) / f"{table}.json").read_bytes())
                   if item[column] == value]
        return result

    ids = reference["selected"]
    function = row(positive, "functions", "implHash", ids["make"])
    body = function["canonicalBody"]
    stored = body["source"] if isinstance(body, dict) else body
    assert stored == reference["source"]
    outer_id = ids["outer"]
    part_id = part_ids["part"]
    declaration = r"Record_(" + part_id + r")\s*\{\s*amount\s*:\s*0i64\s*\}"
    model = r"\{\s*Record_(" + outer_id + r")\s*\{\s*left\s*:\s*" + declaration
    model += r"\s*,\s*right\s*:\s*" + declaration + r"\s*,?\s*\}\s*\}"
    assert re.fullmatch(model, stored), stored
    output = {"stored_body": stored}
    for path, package, struct_id, field_path, operator in (
        ("enclosing", positive, outer_id, ["right", "amount"], "le"),
        ("left", library, part_id, ["amount"], "ge"),
    ):
        manifest = json.loads((Path(package) / "manifest.json").read_bytes())
        assert [manifest["language_version"], manifest["language_component_registry_digest"]] == semantics
        structure = row(package, "structures", "structImplHash", struct_id)
        fields = structure["canonicalDeclaration"]["fields"]
        assert [f["name"] for f in fields] == (["left", "right"] if path == "enclosing" else ["amount"])
        for field in fields:
            kind = field["kind"]
            if path == "enclosing":
                assert kind == {"structImplHash": part_id}, field
            else:
                assert kind == {"scalar": "I64"}, field
        rule = row(package, "contract_rules", "contractHash", structure["contractHash"])
        assert rule["kind"] == "invariant" and rule["checkBoundary"] == "operation_exit", rule
        assert rule["ruleHash"] == reference["checks"][path]["rule_hash"], rule
        if path == "left":
            assert rule["ruleHash"] == reference["checks"]["right"]["rule_hash"], rule
        stored_predicate = rule["predicate"]
        expression = stored_predicate["state"]["binary"]
        assert expression == {
            "operator": operator,
            "left": {"field": {"role": "self", "state": "current", "path": field_path}},
            "right": {"integer": "0"},
        }, expression
        contract = row(package, "contracts", "contractHash", structure["contractHash"])
        role, = contract["stateSignature"]["roles"]
        assert role["name"] == "self" and role["shape"]["view"]["fields"] == [
            {"path": field_path, "kind": {"scalar": "I64"}},
        ], contract
        output[path] = {"fields": fields, "typed_view": role, "invariant": rule}
    return output


def cold(client, library, positive, reference):
    from mcp_e2e import published_verification_runs, scope

    client.call("import_package", {"path": library})
    imported = client.call("import_package", {"path": positive})
    workspace = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    preview = client.call("verify_workspace", scope(workspace))
    assert preview["report"]["ok"]
    rows = constructor_rows(preview, reference["selected"]["make"])
    assert set(rows) == set(PATHS)
    archived = {run["runId"]: (run, subject) for run, subject in published_verification_runs(positive)}
    output = {}
    for path, row in rows.items():
        prior = reference["checks"][path]
        certificate = prior.get("checked_certificate")
        history = row.get("verification_run_reuse")
        if certificate:
            assert history["source"] == "package" and history["certificate_rechecked"] and not row["solver_check"]
            run, subject = archived[history["run_id"]]
            assert run["certificate"] == certificate == row["checked_certificate"]
            assert subject["obligationHash"] == history["obligation_hash"]
        else:
            assert history is None
            subject = None
        output[path] = {"status": row["status"], "solver_check": row.get("solver_check"), "scope": subject,
                        "certificate_rechecked": history["certificate_rechecked"] if history else False,
                        "query_digest": row["certificate_query_digest"]}
    if all(output[path]["certificate_rechecked"] for path in ("left", "right")):
        assert output["left"]["scope"]["obligationHash"] != output["right"]["scope"]["obligationHash"]
        assert output["left"]["scope"]["verificationContextHash"] != output["right"]["scope"]["verificationContextHash"]
    return output


def place_supplied(state, semantics):
    """Place untrusted fixed bytes at exact ordinary candidate cache addresses."""
    cache = state / "proof-cache" / "certificates"
    cache.mkdir(parents=True)
    payloads = {"enclosing": (HERE / "enclosing.alethe").read_bytes(),
                "left": (HERE / "leaf.alethe").read_bytes(),
                "right": (HERE / "leaf.alethe").read_bytes()}
    for path, payload in payloads.items():
        (cache / key(semantics, wire(path, 0))).write_bytes(payload)
    (cache / key(semantics, wire("right", -1))).write_bytes(payloads["right"])
    return {path: sha256(payload).hexdigest() for path, payload in payloads.items()}


def assert_supplied(cases, hashes, calls, cold_calls):
    """Check accepted proof bytes and the actual check of the wrong-scope candidate."""
    for path, row in cases["reference"]["checks"].items():
        assert row["solver_check"] is False and row["certificate_evidence"]["source"] == "replayed", row
        assert sha256(b64decode(row["checked_certificate"]["payload"], validate=True)).hexdigest() == hashes[path]
    fault = cases["right_fault"]["checks"]
    assert fault["left"]["checked_certificate"] == cases["reference"]["checks"]["left"]["checked_certificate"]
    assert not fault["left"]["solver_check"]
    assert any(call == {"wire": wire("right", -1), "payload_sha256": hashes["right"], "stdout": "invalid", "exit": 1}
               for call in calls), calls
    assert len(cold_calls) == 3
    for path in PATHS:
        assert {"wire": wire(path, 0), "payload_sha256": hashes[path], "stdout": "valid", "exit": 0} in cold_calls


def observed_checker(log):
    return [json.loads(line) for line in log.read_text().splitlines()] if log.exists() else []


def detached(carcara, work, normal, semantics):
    """Run the exact checked payload against original and deliberately changed assertions."""
    work.mkdir()
    ref = normal["reference"]["checks"]
    left, right = (ref[path].get("checked_certificate") for path in ("left", "right"))
    if not (left and right):
        return {"complete_leaf_payload": False}
    assert left == right and left["format"] == FORMAT
    payload = b64decode(left["payload"], validate=True)
    original = wire("right", 0)
    assertion = "(assert (not (>= 0 0)))\n"
    assert original.count(assertion) == 1
    outcomes = {}
    for label, query, candidate in (
        ("original", original, payload),
        ("right_changed", wire("right", -1), payload),
        ("premise_omitted", original.replace(assertion, ""), payload),
        ("truncated", original, b"".join(payload.splitlines(keepends=True)[:-1])),
    ):
        (work / "proof.alethe").write_bytes(candidate)
        (work / "query.smt2").write_text(query)
        reply = subprocess.run([carcara, "check", "proof.alethe", "query.smt2"], cwd=work, capture_output=True,
                               text=True, timeout=8, env={**os.environ, "LC_ALL": "C"})
        passed = label == "original"
        assert reply.returncode == int(not passed), (label, reply)
        assert reply.stdout.strip() == ("valid" if passed else "invalid"), (label, reply)
        outcomes[label] = {"wire": query, "query_digest": key(semantics, query), "exit": reply.returncode,
                           "candidate_sha256": sha256(candidate).hexdigest(),
                           "checker_stdout": reply.stdout.strip(), "checker_stderr": reply.stderr}
    return {"complete_leaf_payload": True, "proof_sha256": sha256(payload).hexdigest(), "outcomes": outcomes}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "z3", "cvc5", "carcara"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    root = args.checkout
    paths = (PRIOR, PROXY, f"{TESTS}/state_composition_target.py", f"{TESTS}/mcp_e2e.py",
             "draft/src/server/proof_certificates.rs", "draft/src/server/verification_runs.rs",
             "draft/src/server/state_solver.rs", "draft/src/server/state_verification.rs")
    sources = {}
    for name in paths:
        data = subprocess.check_output(["git", "-C", root, "show", f'{PLAN["baseline"]}:{name}'])
        assert data == (root / name).read_bytes()
        sources[name] = sha256(data).hexdigest()
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", SERVER_REVISION, PLAN["baseline"],
                                        "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    prior = json.loads((root / PRIOR).read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "z3", "cvc5", "carcara")}
    assert tools == prior["tools_sha256"]
    semantics = prior["profiles"]
    sys.path.insert(0, str(root / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="llmlang-nested-certificates-") as directory:
        work = Path(directory)
        proxy = work / "carcara"
        proxy.write_text("#!/bin/sh\nexec " + shlex.join((sys.executable, str(root / PROXY))) + ' "$@"\n')
        proxy.chmod(0o700)
        environment = {"Z3": str(args.z3), "LLMLANG_CERTIFICATE_CARCARA": str(proxy),
                       "LLMLANG_SMT12_REAL_CHECKER": str(args.carcara), "LC_ALL": "C"}
        first = work / "origin.jsonl"
        second = work / "cold.jsonl"
        supplied_log = work / "supplied.jsonl"
        supplied_cold_log = work / "supplied-cold.jsonl"
        offline = environment | {"LLMLANG_CERTIFICATE_CVC5": str(work / "no-producer")}
        supplied = work / "supplied"
        hashes = place_supplied(supplied, semantics)
        try:
            with patch.dict(os.environ, environment | {"LLMLANG_CERTIFICATE_CVC5": str(args.cvc5),
                                                       "LLMLANG_SMT12_CHECK_LOG": str(first)}), \
                    server(args.server, work / "original") as client:
                library, part_ids = open_part(client)
                selected, normal = initial(client, library, part_ids, semantics)
            with patch.dict(os.environ, offline | {"LLMLANG_SMT12_CHECK_LOG": str(second)}), \
                    server(args.server, work / "cold") as client:
                rechecked = cold(client, library["package_path"], selected, normal["reference"])
            with patch.dict(os.environ, offline | {"LLMLANG_SMT12_CHECK_LOG": str(supplied_log)}), \
                    server(args.server, supplied) as client:
                supplied_library, supplied_ids = open_part(client)
                assert supplied_ids == part_ids
                supplied_package, supplied_cases = initial(client, supplied_library, supplied_ids, semantics)
            with patch.dict(os.environ, offline | {"LLMLANG_SMT12_CHECK_LOG": str(supplied_cold_log)}), \
                    server(args.server, work / "cold-supplied") as client:
                cold_supplied = cold(client, supplied_library["package_path"], supplied_package, supplied_cases["reference"])
            graph = package_graph(supplied_library["package_path"], supplied_package, supplied_ids,
                                  supplied_cases["reference"], semantics)
            separate = detached(args.carcara, work / "detached", supplied_cases, semantics)
            checker_calls = {"origin": observed_checker(first), "cold": observed_checker(second),
                             "supplied": observed_checker(supplied_log),
                             "cold_supplied": observed_checker(supplied_cold_log)}
            assert len(checker_calls["origin"]) == 10
            assert all(row["stdout"] == "holey" and row["exit"] == 0 for row in checker_calls["origin"])
            assert not any(row["certificate_rechecked"] for row in rechecked.values()) and not checker_calls["cold"]
            assert all(row["certificate_rechecked"] for row in cold_supplied.values())
            assert_supplied(supplied_cases, hashes, checker_calls["supplied"], checker_calls["cold_supplied"])
            assert separate["complete_leaf_payload"]
            assert all(normal[label]["selected"] == supplied_cases[label]["selected"]
                       and normal[label]["source"] == supplied_cases[label]["source"] for label in normal)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PLAN["baseline"], "sources": sources, "tools": tools, "semantics": semantics,
                      "runner_sha256": digest(Path(__file__)), "bodies_sha256": digest(BODIES_PATH),
                      "protocol_sha256": digest(HERE / "protocol.json"), "python": platform.python_version(),
                      "ordinary": normal, "cold": rechecked, "checker_calls": checker_calls,
                      "supplied_protocol_sha256": digest(HERE / "supplied-protocol.json"),
                      "supplied_payloads": hashes, "supplied": supplied_cases, "cold_supplied": cold_supplied,
                      "package_graph": graph, "independent": separate}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
