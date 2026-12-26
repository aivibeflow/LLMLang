"""Run ordinary direct record and maintained indexed copy subjects via MCP."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = {name: record["canonicalBody"] for name, record in json.loads((HERE / "bodies.json").read_text()).items()}
LANGUAGE = "2.5.8.1.1"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def archive_transport(logs):
    emitted = []
    for log in sorted(logs.iterdir()):
        for segment in log.read_text().split("(reset)\n")[1:]:
            match = re.search(r"^\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n", segment, re.M | re.S)
            if match:
                emitted.append(match[1])
        log.unlink()
    return sorted(set(emitted))


def select(client, case, root):
    from mcp_e2e import apply_request, local, scope, read_object
    from stdlib_io_packages import TO_VEC_BODY, to_vec_declarations

    body = BODIES[case]
    version = case.replace("_", "-")
    if case.startswith("copy_"):
        assert BODIES["copy_reference"] == TO_VEC_BODY.replace("value::clone(element)", "*element")
        builtin = client.call("import_package", {"path": str(root / "draft/packages/builtin")})
        package = "stdlib"
        function_id = "to_vec"
        operations = [
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            *to_vec_declarations(body, copy_only=True),
        ]
    else:
        package = "pob_025_record"
        function_id = "lookup"
        name = package + ".Result"
        dispatch_control = case == "record_dispatch_control"
        predicates = [
            {"kind": "requires", "predicate": "slice::len(bytes) <= 3usize"},
            {"kind": "requires", "predicate": "0 <= i and i < (slice::len(bytes) as I64)"},
            {"kind": "ensures", "predicate": "record_result(slot = i, byte = bytes[i])"},
        ]
        if dispatch_control:
            predicates = [{"kind": "ensures", "predicate": "record_result(slot = sample, byte = 7)"}]
        args = "(sample: U8)" if dispatch_control else "(bytes: ByteSlice, i: I64)"
        operations = [
            {"op": "put_structure", "id": "result", "name": name, "copy_policy": "copyable", "parents": [],
             "fields": [{"name": member, "type": "U8"} for member in ("slot", "byte")]},
            {"op": "bind_structure", "name": name, "structure": local("result"), "expected_structure": None},
            {"op": "put_contract", "id": "claim", "rules": predicates},
            {"op": "put_function", "id": function_id, "signature": f"{args} -> Structure<{name}>",
             "canonical_body": body, "provided_contract": local("claim")},
            {"op": "put_interface", "id": "api", "name": "lookup", "public_contract": local("claim")},
            {"op": "bind", "interface": local("api"), "implementation": local(function_id),
             "expected_implementation": None},
        ]
    workspace = client.call("create_package", {"name": package, "language_version": LANGUAGE})
    edited = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], version, [
            {"op": "set_version", "version": version, "expected_version": None}, *operations]))
    ids = edited["identities"]
    uri = f"llmlang://workspace/{edited['workspace_id']}/object/functions/{ids[function_id]}"
    subject = read_object(client, uri)["row"]
    expected = body if case.startswith("copy_") else body.replace(f"record::{package}::Result", "Record_" + ids["result"])
    assert "".join(subject["canonical_body"].split()) == "".join(expected.split()), subject
    return scope(edited), ids, function_id, subject


def one_case(root, solver, executable, state, case):
    from mcp_e2e import published_verification_runs, server, stop_suite_daemon
    from package_certificates_target import traced_z3

    state.mkdir()
    with patch.dict(os.environ, Z3=str(solver)):
        wrapper, logs = traced_z3(state)
    catalog = state / "catalog"
    try:
        with patch.dict(os.environ, Z3=str(wrapper)), server(executable, catalog) as client:
            request, ids, function_id, subject = select(client, case, root)
            verified = client.call("verify_workspace", request)
            report = verified["report"]["report"]
            emitted = archive_transport(logs)
            implementation = ids[function_id]
            checks = {section: [row for row in report.get(section, []) if row["implementation_hash"] == implementation]
                      for section in ("sequence_checks", "record_result_checks", "unsupported")}
            assumption_ids = {digest for row in checks["sequence_checks"]
                              for digest in row.get("primitive_assumptions", [])}
            assumptions = [row for row in report.get("primitive_boundaries", [])
                           if row.get("primitive_contract_hash") in assumption_ids]
            assert {row["primitive_contract_hash"] for row in assumptions} == assumption_ids
            accepted = case in ("copy_reference", "record_dispatch_control")
            assert verified["report"]["ok"] == accepted, (case, report["status"], checks)
            commit = client.call("commit_workspace", request, succeeds=accepted)
            if accepted:
                runs = published_verification_runs(Path(commit["package_path"]))
                published = sorted({(obligation["kind"], obligation["obligationHash"], run["status"])
                                    for run, obligation in runs if obligation.get("callerImplHash") == implementation})
                outcome = {"published": True, "obligations": published}
            else:
                assert commit["code"] == "VerificationFailed"
                outcome = {"published": False, "error": commit["code"]}
            return {"identities": ids, "stored_body": subject["canonical_body"],
                    "public_status": report["status"], "matching_checks": checks, "assumptions": assumptions,
                    "transport": emitted, "commit": outcome}
    finally:
        stop_suite_daemon(catalog)


def main():
    parser = argparse.ArgumentParser()
    for field in ("root", "server", "z3", "evidence"):
        parser.add_argument(field, type=Path)
    args = parser.parse_args()
    for field, value in vars(args).items():
        setattr(args, field, value.resolve())
    for directory in ("draft/build/server", "draft/build/server/tests"):
        sys.path.insert(0, str(args.root / directory))
    assert digest(args.server) == PROTOCOL["server_sha256"]
    for relative, expected in PROTOCOL["pinned_files"].items():
        assert digest(args.root / relative) == expected, relative
    variants = {}
    with tempfile.TemporaryDirectory(prefix="pob025-copy-address-") as temporary:
        scratch = Path(temporary)
        for case in BODIES:
            variants[case] = one_case(args.root, args.z3, args.server, scratch / case, case)
    args.evidence.write_text(json.dumps({
        "baseline": PROTOCOL["baseline"], "server_sha256": digest(args.server), "z3_sha256": digest(args.z3),
        "bodies_sha256": digest(HERE / "bodies.json"), "python": platform.python_version(),
        "variants": variants}, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
