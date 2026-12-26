"""Capture ordinary generic vector-tail verification roles and exact query assertions."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODY_PATH = HERE / "bodies.json"
BODIES = {name: row["canonicalBody"] for name, row in json.loads(BODY_PATH.read_bytes()).items()}
TESTS = "draft/build/server/tests"
RULE = "moves_to_vector_tail(output, value)"
BASE_SERVER = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
Z3_SHA = "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c"


def fingerprint(path):
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def current_wires(streams, offsets):
    captured = set()
    for path in streams.iterdir():
        content = path.read_bytes()[offsets.get(path, 0):]
        for fragment in content.split(b"(reset)\n")[1:]:
            match = re.search(rb"\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n",
                              fragment, re.DOTALL)
            if match and b"(declare-sort Element 0)" in match[1]:
                captured.add(match[1].decode())
    return sorted(captured)


def pin(package, value):
    return {"op": "pin_dependency", "name": package, "version": value, "expected_version": None}


def author_provider(client, builtin, label):
    from mcp_e2e import apply_request
    from stdlib_io_packages import push_value_declarations

    workspace = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": label.replace("_", "-"), "expected_version": None},
                  pin("builtin", builtin["version"]), *push_value_declarations(BODIES[label])]
    return client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, label, operations))


def role_projection(client, reply, workspace):
    from mcp_e2e import read_object

    resource = f"llmlang://workspace/{workspace}/object"
    result = []
    for run_id in reply.get("run_ids", []):
        run = read_object(client, f"{resource}/verification_runs/{run_id}")["row"]
        subject = read_object(client, f"{resource}/verification_obligations/{run['obligation_hash']}")["row"]
        result.append({"status": run["status"], "obligation": subject, "certificate": run.get("certificate")})
    return sorted(result, key=lambda item: item["obligation"]["obligation_hash"])


def report_rows(report):
    return [{key: value for key, value in row.items() if key != "solver"}
            for row in report.get("sequence_checks", []) if row["predicate"] == RULE]


def provider(client, builtin, label, streams):
    from mcp_e2e import scope

    ws = author_provider(client, builtin, label)
    ids = ws["identities"]
    address = {"workspace_id": ws["workspace_id"]}
    subject = client.call("inspect_spg", address)["tables"]["functions"][ids["push_value"]]
    assert subject["canonicalBody"] == BODIES[label] and subject["providedContractHash"] == ids["push_value_contract"]
    offsets = {path: path.stat().st_size for path in streams.iterdir()}
    reply = client.call("verify_workspace", scope(ws))
    report = reply["report"]["report"]
    wires = current_wires(streams, offsets)
    relevant = report_rows(report)
    roles = role_projection(client, reply, ws["workspace_id"])
    assert reply["report"]["ok"] == (label == "append")
    if label == "different_reserve_spelling":
        assert not wires and not relevant and report["status"] == "UNSUPPORTED", report
    else:
        assert len(wires) == 1 and {row["kind"] for row in relevant} == {"body_conformance", "public_refinement"}
        assert all(row["implementation_hash"] == ids["push_value"] for row in relevant)
        assert all("checked_certificate" not in row for row in relevant)
        if label == "overwrite":
            assert all(row["status"] == "UNKNOWN" and
                       row["reason"] == "a verification condition has a countermodel" for row in relevant)
        else:
            assert all(row["status"] == "VERIFIED" for row in relevant)
    committed = client.call("commit_workspace", scope(ws), succeeds=label == "append")
    if label != "append":
        assert committed["code"] == "VerificationFailed"
    return {"implementation": ids["push_value"], "interface": ids["push_value_api"],
            "contract": ids["push_value_contract"], "source": subject["canonicalBody"],
            "status": report["status"], "assertions": wires[0] if wires else None,
            "publication": "published" if label == "append" else committed["code"],
            "proof_roles": relevant, "flattened_obligations": roles,
            "unsupported": report.get("unsupported", [])}, committed


def consumer(client, builtin, library, selected, streams, *, generic=False):
    from mcp_e2e import apply_request, local, scope
    from stdlib_io_packages import PUSH_VALUE_SIGNATURE

    suffix = "generic" if generic else "u8"
    name = "vector_tail_caller_" + suffix
    signature = PUSH_VALUE_SIGNATURE if generic else "(output: MutVector<U8>, value: U8) -> Unit"
    ws = client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        pin("builtin", builtin["version"]), pin("stdlib", library["version"]),
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "forward", "signature": signature,
         "canonical_body": BODIES["caller"], "provided_contract": local("plain")},
        {"op": "put_interface", "id": "entry", "name": f"{name}.forward", "public_contract": local("plain")},
        {"op": "bind", "interface": local("entry"), "implementation": local("forward"),
         "expected_implementation": None},
    ]
    preview = apply_request(ws["workspace_id"], 0, "forward", operations)
    edited = client.call("apply_change_set", preview, succeeds=not generic)
    if generic:
        assert edited["code"] == "ValidationFailed" and "generic functions" in edited["message"], edited
        return {"signature": signature, "authoring": edited["code"], "reason": edited["message"]}
    implementation = edited["identities"]["forward"]
    raw = client.call("inspect_spg", {"workspace_id": ws["workspace_id"]})
    matched = [edge for edge in raw["call_graph"]["edges"]
               if edge["caller"] == implementation and edge["callee"] == selected["implementation"]]
    matching_edge, = matched
    assert matching_edge["required_contract_hash"] == selected["contract"]
    offsets = {path: path.stat().st_size for path in streams.iterdir()}
    reply = client.call("verify_workspace", scope(edited))
    report = reply["report"]["report"]
    roles = role_projection(client, reply, ws["workspace_id"])
    verifies = reply["report"]["ok"]
    ran = report_rows(report)
    captured = current_wires(streams, offsets)
    public = client.call("commit_workspace", scope(edited), succeeds=verifies)
    if not verifies:
        assert public["code"] == "VerificationFailed"
    else:
        assert any(row["obligation"]["kind"] == "call_compatibility"
                   and row["obligation"]["caller_impl_hash"] == implementation for row in roles)
        assert {role["kind"] for role in ran} == {"body_conformance", "call_refinement"}
        assert not captured
        for role in ran:
            assert role["implementation_hash"] == selected["implementation"] and not role["solver_check"]
            assert role["contract_hash"] == selected["contract"] and role["status"] == "VERIFIED"
        call = next(role for role in ran if role["kind"] == "call_refinement")
        assert call["caller_impl_hash"] == implementation
        assert call["rule_hash"] == selected["proof_roles"][0]["rule_hash"]
    return {"source": raw["tables"]["functions"][implementation]["canonicalBody"],
            "implementation": implementation, "exact_call_edge": matching_edge,
            "selected_roles": ran, "flattened_obligations": roles, "status": report["status"],
            "sent_mixed_wires": captured,
            "publication": "published" if verifies else public["code"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    checkout = args.checkout
    pins = (f"{TESTS}/to_vec_target.py", f"{TESTS}/package_certificates_target.py", f"{TESTS}/mcp_e2e.py",
            "draft/build/server/stdlib_io_packages.py", "draft/src/server/sequence_proof.rs")
    pinned = {}
    for path in pins:
        frozen = subprocess.check_output(["git", "-C", checkout, "show", f'{PLAN["baseline"]}:{path}'])
        assert frozen == (checkout / path).read_bytes()
        pinned[path] = sha256(frozen).hexdigest()
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", BASE_SERVER, PLAN["baseline"],
                                        "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    builtin_path = checkout / "draft/packages/builtin"
    builtin_tree = subprocess.check_output(["git", "-C", checkout, "rev-parse",
                                            f'{PLAN["baseline"]}:draft/packages/builtin'], text=True).strip()
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", PLAN["baseline"],
                                        "--", builtin_path])
    assert fingerprint(args.server) == SERVER_SHA and fingerprint(Path(os.environ["Z3"])) == Z3_SHA
    sys.path.insert(0, str(checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    from package_certificates_target import traced_z3
    from stdlib_io_packages import PUSH_VALUE_BODY

    assert PUSH_VALUE_BODY == BODIES["append"]
    with TemporaryDirectory(prefix="llmlang-vector-tail-") as directory:
        root = Path(directory)
        proxy, streams = traced_z3(root)
        try:
            with patch.dict(os.environ, Z3=str(proxy)), server(args.server, root / "catalog") as client:
                builtin = client.call("import_package", {"path": str(builtin_path)})
                rows = {}
                rows["append"], library = provider(client, builtin, "append", streams)
                for label in ("overwrite", "different_reserve_spelling"):
                    rows[label], _ = provider(client, builtin, label, streams)
                generic = consumer(client, builtin, library, rows["append"], streams, generic=True)
                called = consumer(client, builtin, library, rows["append"], streams)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PLAN["baseline"], "source_sha256": pinned, "server_sha256": SERVER_SHA,
                      "z3_sha256": Z3_SHA, "python": platform.python_version(), "builtin_tree": builtin_tree,
                      "runner_sha256": fingerprint(Path(__file__)), "bodies_sha256": fingerprint(BODY_PATH),
                      "protocol_sha256": fingerprint(HERE / "protocol.json"), "ordinary": rows, "caller": called, "generic_caller": generic},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
