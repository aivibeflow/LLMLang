"""Replay one exact ordinary stored call across current checker availability."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN_PATH = HERE / "protocol.json"
PLAN = json.loads(PLAN_PATH.read_bytes())
RESEARCH = "research/formal-verification/RT-32/STORED-CALLEE-ISSUER-01"
PRIOR = RESEARCH + "/evidence.json"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
PINS = {"server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
        "boogie": "d5c8bb87daac2646d29af778b689841838f657c6880b56dd0b79cc28265bdd82",
        "original": "3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
        "replacement": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c"}
TABLES = ("functions", "function_signatures", "contract_rules", "interfaces")
WORKSPACE = "issuer_fixture"
VERSION = "1.0.1"


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def canonical(value):
    material = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
    return sha256(material).hexdigest()


def inspect_exact(client, address, prior):
    """Recompute the complete expected call scope on the actual stored graph."""
    state = client.call("inspect_spg", address)
    tables = state["tables"]
    edge, = state["call_graph"]["edges"]
    assert edge == prior["edge"]
    caller = tables["functions"][edge["caller"]]
    callee = tables["functions"][edge["callee"]]
    assert caller["canonicalBody"] == prior["caller_body"] and callee["canonicalBody"] == prior["callee_body"]
    condition = edge["required_contract_hash"]
    assert caller["providedContractHash"] == callee["providedContractHash"] == condition
    rule, = [row for row in tables["contract_rules"].values() if row["contractHash"] == condition]
    assert rule == prior["rule"]
    assert re.fullmatch(r'\{ return call\("([0-9a-f]{64})", "([0-9a-f]{64})"\); \}', caller["canonicalBody"]).groups() == (
        edge["callee"], condition)
    assert re.fullmatch(r"\{ return (\d+); \}", callee["canonicalBody"])[1] == "42"
    assert rule["predicate"]["expression"] == "result == 42"
    context = prior["scope_context"]
    binding = [state["manifest"][field] for field in ("dependencies", "language_version", "language_component_registry_digest")]
    assert binding == [context[field] for field in ("dependencies", "language_version", "language_component_registry_digest")]
    obligation = prior["obligation"]
    raw = {"kind": "call_compatibility", "caller_impl_hash": edge["caller"], "callee_impl_hash": edge["callee"],
           "caller_required_contract_hash": condition, "verification_context_hash":
               canonical(["llmlang-verification-context/v1", context])}
    identity = canonical(["llmlang-verification-obligation/v1", raw])
    assert identity == obligation["obligationHash"] and tables["verification_obligations"][identity] == obligation
    selected_bindings = sorted({(row["interfaceHash"], row["implHash"], row["arch"], row["os"])
                                for row in tables["bindings"].values()})
    assert {row[1] for row in selected_bindings} == {edge["caller"]}
    return state, {name: canonical(tables[name]) for name in TABLES} | {
        "binding_payload_without_version": canonical(selected_bindings),
    }


def historical(state, obligation):
    """Validate genuine call run identity and retain the original timestamps in the exact sidecar."""
    rows = sorted((row for row in state["tables"]["verification_runs"].values()
                   if row["obligationHash"] == obligation), key=lambda row: row["runId"])
    for row in rows:
        assert "certificate" not in row
        expected = canonical(["llmlang-verification-run/v2", row["obligationHash"], row["status"],
                              row["toolchainDigest"], row["checkedAt"]])
        assert expected == row["runId"]
    return rows


def public_schemas(client):
    return {tool["name"]: tool["inputSchema"] for tool in client.request("tools/list")["tools"]}


def origin(client, prior):
    mcp = sys.modules["mcp_e2e"]
    tools = public_schemas(client)
    assert set(tools) == set(prior["tools"])
    for name, fields in prior["selected_schemas"].items():
        assert sorted(tools[name]["properties"]) == fields
    workspace = mcp.create(client, WORKSPACE)
    draft = client.call("apply_change_set", mcp.apply_request(workspace["workspace_id"], workspace["revision"],
                                                              "single-exact-call", mcp.first_operations()))
    preview = client.call("verify_workspace", mcp.scope(draft))
    assert preview["report"]["report"]["status"] == "VERIFIED"
    published = client.call("commit_workspace", mcp.scope(draft))
    snapshot = published["snapshot_id"]
    program, fingerprint = inspect_exact(client, {"snapshot_id": snapshot}, prior)
    archives = historical(program, prior["obligation"]["obligationHash"])
    assert len(archives) == 2 and all(row["status"] == "VERIFIED" for row in archives)
    assert len({row["toolchainDigest"] for row in archives}) == 1
    return published, fingerprint, archives, preview["report"]["report"], tools


def reply_details(reply, source, run_rows, new_rows):
    report = reply["report"]["report"]
    return {
        "ok": reply["report"]["ok"], "status": report["status"], "message": reply["report"].get("message"),
        "diagnostic": report.get("diagnostic"),
        "called_gate": source, "query": report.get("boogie_source_sha256"),
        "reuse": report.get("reused_obligations", 0),
        "cache_stats": reply["cache_stats"],
        "checks": [{"function": row["function"], "body": row.get("body"), "refinement": row.get("refinement")}
                   for row in report.get("checks", [])],
        "current_run_summaries": sorted((row["status"], row["toolchainDigest"]) for row in new_rows),
        "call_run_statuses": dict(sorted((status, sum(row["status"] == status for row in run_rows))
                                         for status in {row["status"] for row in run_rows})),
    }


def retry(client, scratch, selector, replacement, start, prior, original_fingerprint, archive, capture_dir):
    """Retain history in ordinary previews, and separately test a new publication version."""
    mcp = sys.modules["mcp_e2e"]
    imported = client.call("import_package", {"path": start["package_path"]})
    assert imported["snapshot_id"] == start["snapshot_id"]
    imported_state, imported_fingerprint = inspect_exact(client, {"snapshot_id": imported["snapshot_id"]}, prior)
    obligation = prior["obligation"]["obligationHash"]
    assert historical(imported_state, obligation) == archive and imported_fingerprint == original_fingerprint
    work = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    scope = mcp.scope(work)
    address = {"workspace_id": work["workspace_id"]}
    previous = archive
    phases, events = {}, {}
    package_path = scratch / "candidate" / "packages" / WORKSPACE / VERSION

    def record(label, report, action, final_address=address):
        nonlocal previous
        state, fingerprint = inspect_exact(client, final_address, prior)
        assert fingerprint == original_fingerprint
        current = historical(state, obligation)
        assert all(row in current for row in previous)
        added = [row for row in current if row not in previous]
        events[label] = {"retained": current, "new": added}
        phases[label] = reply_details(report, action, current, added)
        previous = current

    def unavailable_preview(label):
        assert not selector.exists()
        refused = client.call("verify_workspace", scope)
        record(label, refused, "ordinary preview")
        assert phases[label]["status"] == "ERROR" and not phases[label]["ok"]
        assert "was not found through the Z3 environment variable" in json.dumps(refused), refused
        assert not any(row["status"] == "VERIFIED" for row in events[label]["new"])

    unavailable_preview("cold_missing")
    assert not list(capture_dir.glob("*.bpl"))
    selector.symlink_to(replacement)
    for label in ("first_B", "repeat_B"):
        success = client.call("verify_workspace", scope)
        record(label, success, "ordinary preview")
        assert phases[label]["status"] == "VERIFIED" and phases[label]["ok"]
        wire = capture_dir / (phases[label]["query"] + ".bpl")
        assert digest(wire) == phases[label]["query"]
    assert phases["first_B"]["reuse"] == 0, phases["first_B"]
    current, = events["first_B"]["new"]
    assert current["status"] == "VERIFIED" and current["toolchainDigest"] != archive[0]["toolchainDigest"]
    selector.unlink()
    unavailable_preview("warm_missing")
    selector.symlink_to(replacement)
    restored = client.call("verify_workspace", scope)
    record("restored_B", restored, "ordinary preview")
    assert phases["restored_B"]["status"] == "VERIFIED" and phases["restored_B"]["ok"]
    assert all(row in previous for row in archive)
    assert {row["toolchainDigest"] for row in previous if row["status"] == "VERIFIED"} == {
        archive[0]["toolchainDigest"], current["toolchainDigest"],
    }
    assert all(phase["query"] == phases["first_B"]["query"] for phase in phases.values())

    other = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    versioned = client.call("apply_change_set", mcp.apply_request(other["workspace_id"], other["revision"], "version-only", [
        {"op": "set_version", "version": VERSION, "expected_version": "1.0.0"},
    ]))
    version_address = {"workspace_id": other["workspace_id"]}
    before, fingerprint = inspect_exact(client, version_address, prior)
    assert fingerprint == original_fingerprint and not historical(before, obligation)
    original_again, _ = inspect_exact(client, {"snapshot_id": imported["snapshot_id"]}, prior)
    assert historical(original_again, obligation) == archive
    version_scope = mcp.scope(versioned)
    selector.unlink()
    refused = client.call("commit_workspace", version_scope, succeeds=False)
    assert refused["code"] == "VerificationFailed" and "snapshot_id" not in refused
    assert "was not found through the Z3 environment variable" in json.dumps(refused), refused
    assert not package_path.exists()
    refused_state, refused_fp = inspect_exact(client, version_address, prior)
    refused_rows = historical(refused_state, obligation)
    assert refused_fp == original_fingerprint and refused["verification"]["report"]["report"]["status"] == "ERROR"
    assert not any(row["status"] == "VERIFIED" for row in refused_rows)
    phases["version_missing_commit"] = reply_details(refused["verification"], "required commit refused", refused_rows, refused_rows)

    selector.symlink_to(replacement)
    final = client.call("commit_workspace", version_scope)
    assert final["snapshot_id"] != imported["snapshot_id"] and Path(final["package_path"]) == package_path
    final_state, final_fp = inspect_exact(client, {"snapshot_id": final["snapshot_id"]}, prior)
    assert final_fp == original_fingerprint
    final_rows = historical(final_state, obligation)
    assert all(row in final_rows for row in refused_rows)
    assert {row["toolchainDigest"] for row in final_rows if row["status"] == "VERIFIED"} == {current["toolchainDigest"]}
    events["version_missing_commit"] = {"retained": refused_rows, "new": refused_rows}
    events["restored_commit"] = {"retained": final_rows, "new": [row for row in final_rows if row not in refused_rows]}
    phases["restored_commit"] = {"called_gate": "published", "status": "VERIFIED", "cache_stats": final["cache_stats"]}
    return phases, {"origin_snapshot": imported["snapshot_id"], "unchanged_revision": work["revision"],
                    "candidate_revision": versioned["revision"], "rows_after_version_edit": 0,
                    "published_snapshot": final["snapshot_id"], "checks": events,
                    "binding_rows": {label: state["tables"]["bindings"] for label, state in
                                     (("origin", imported_state), ("candidate", before), ("published", final_state))}}


def observe_wire(root, preview, phase, prior):
    """Check the exact submitted Boogie instructions and scalar literal independently."""
    key = preview["boogie_source_sha256"]
    assert phase["query"] == key
    path = root / f"{key}.bpl"
    assert digest(path) == key
    wire = path.read_text()
    roles = {preview["identities"][row["function"]]["implementation_hash"]: row for row in preview["checks"]}
    caller = roles[prior["edge"]["caller"]]["body_procedure"]
    callee = roles[prior["edge"]["callee"]]["body_procedure"]
    _header, caller_body = wire.split(f"procedure {caller}(", 1)[1].split("\n{\n", 1)
    caller_body = caller_body.split("\n}\n", 1)[0]
    calls = re.findall(r"\bcall \w+, \w+ := (required_body_function_[a-f0-9]+)\(\);", caller_body)
    target, = calls
    assert target == "required_" + callee
    _header, callee_body = wire.split(f"procedure {callee}(", 1)[1].split("\n{\n", 1)
    callee_body = callee_body.split("\n}\n", 1)[0]
    assert "result_value := 42;" in callee_body and "(result_value == 42)" in wire
    return wire


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "boogie", "original", "replacement", "sidecar"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    root = args.checkout
    paths = (PRIOR, CAPTURE, "draft/build/server/tests/mcp_e2e.py", "draft/src/server/lib.rs",
             "draft/src/server/verification_runs.rs", "draft/src/server/boogie_verify.rs", "draft/src/server/boogie_process.rs")
    sources = {}
    for name in paths:
        exact = subprocess.check_output(["git", "-C", root, "show", f'{PLAN["baseline"]}:{name}'])
        assert exact == (root / name).read_bytes()
        sources[name] = sha256(exact).hexdigest()
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", PLAN["server_source"],
                                       PLAN["baseline"], "--", "draft/src", "draft/build/server/Cargo.lock"])
    tools = {name: digest(getattr(args, name)) for name in PINS}
    assert tools == PINS
    versions = {name: subprocess.check_output([getattr(args, name), "--version"], text=True).strip()
                for name in ("original", "replacement")}
    assert len(set(versions.values())) == 1
    prior = json.loads((root / PRIOR).read_bytes())["ordinary_spg"]
    sys.path.insert(0, str(root / "draft/build/server/tests"))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="rt32-callee-checker-") as parent:
        scratch = Path(parent)
        origin_capture, candidate_capture = scratch / "wire-A", scratch / "wire-B"
        origin_capture.mkdir()
        candidate_capture.mkdir()
        selector = scratch / "checker"
        env = {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie), "LC_ALL": "C"}
        try:
            original_env = env | {"Z3": str(args.original), "LLMLANG_BPL_CAPTURE": str(origin_capture)}
            with patch.dict(os.environ, original_env), server(args.server, scratch / "origin") as client:
                package, fingerprint, archive, original, schemas = origin(client, prior)
            candidate_env = env | {"Z3": str(selector), "LLMLANG_BPL_CAPTURE": str(candidate_capture)}
            with patch.dict(os.environ, candidate_env), server(args.server, scratch / "candidate") as client:
                phases, exact = retry(client, scratch, selector, args.replacement, package, prior, fingerprint, archive,
                                      candidate_capture)
            wire = observe_wire(origin_capture, original, phases["first_B"], prior)
            assert (candidate_capture / f'{phases["first_B"]["query"]}.bpl').read_bytes() == wire.encode()
            args.sidecar.write_text(json.dumps({"origin_archive": archive, **exact}, indent=2, sort_keys=True) + "\n")
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PLAN["baseline"], "tools": tools, "versions": versions, "sources": sources,
                      "runner_sha256": digest(Path(__file__)), "protocol_sha256": digest(PLAN_PATH),
                      "version_follow_up_sha256": digest(HERE / "version-follow-up.json"),
                      "schema_names": sorted(schemas), "schema_sha256": canonical(schemas),
                      "exact": prior["obligation"], "fixed_tables": fingerprint, "caller": prior["caller_body"],
                      "callee": prior["callee_body"], "origin_status": original["status"],
                      "origin_toolchain": archive[0]["toolchainDigest"], "ordinary_phases": phases,
                      "exact_source_wire": wire}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
