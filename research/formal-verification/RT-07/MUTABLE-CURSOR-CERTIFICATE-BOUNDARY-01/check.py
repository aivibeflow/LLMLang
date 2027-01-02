"""Read ordinary proof scopes and certificate admission for a maintained mutable cursor."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {k: v["canonicalBody"] for k, v in json.loads((HERE / "bodies.json").read_bytes()).items()}
TESTS = "draft/build/server/tests"
CURSOR = "enumerates_mut_slice(value)"
NEXT = "first_iterator_event(value)"
TOOLS = {
    "server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
    "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
    "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
}


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def wires(streams, offsets):
    found = set()
    for path in streams.iterdir():
        content = path.read_bytes()[offsets.get(path, 0):]
        for segment in content.split(b"(reset)\n")[1:]:
            hit = re.match(rb"(?:\(set-option :[^\n]+\)\n)*\(set-option :timeout \d+\)\n(.*?)\n\(check-sat\)\n",
                           segment, re.DOTALL)
            if hit:
                found.add(hit[1].decode())
    return found


def relevant(verified):
    return [{k: v for k, v in row.items() if k not in ("solver", "verification_run_reuse")}
            for row in verified["report"]["report"].get("sequence_checks", []) if row["predicate"] in (CURSOR, NEXT)]


def case(client, label, logs):
    from mcp_e2e import apply_request, read_object, scope
    from stdlib_io_packages import iter_mut_declarations, next_declarations
    ws = client.call("create_package", {"name": "stdlib", "language_version": "2.5.8.1.1"})
    authored = client.call("apply_change_set", apply_request(ws["workspace_id"], 0, label, [
        {"op": "set_version", "version": "cursor-" + label.replace("_", "-"), "expected_version": None},
        *iter_mut_declarations(BODIES[label]), *next_declarations(BODIES["next"]),
    ]))
    ids = authored["identities"]
    graph = client.call("inspect_spg", {"workspace_id": ws["workspace_id"]})
    tables = graph["tables"]
    subjects = {}
    for key, body in (("mut_cursor", label), ("next", "next")):
        record = tables["functions"][ids[key]]
        assert record["canonicalBody"] == BODIES[body]
        assert record["providedContractHash"] == tables["interfaces"][ids[f"{key}_api"]]["publicContractHash"]
        subjects[key] = {"function": record, "contract": tables["contracts"][record["providedContractHash"]],
                         "signature": tables["function_signatures"][record["functionSignatureHash"]]}
    offsets = {path: path.stat().st_size for path in logs.iterdir()}
    preview = client.call("verify_workspace", scope(authored))
    selected = relevant(preview)
    query = sorted(wires(logs, offsets))
    rows = []
    for key in preview["run_ids"]:
        base = f"llmlang://workspace/{ws['workspace_id']}/object"
        run = read_object(client, f"{base}/verification_runs/{key}")["row"]
        obligation = read_object(client, f"{base}/verification_obligations/{run['obligation_hash']}")["row"]
        if obligation["caller_impl_hash"] in (ids["next"], ids["mut_cursor"]):
            rows.append({"obligation": obligation, "certificate": run.get("certificate"), "status": run["status"]})
    accepted = label == "reference"
    assert preview["report"]["ok"] == accepted
    published = client.call("commit_workspace", scope(authored), succeeds=accepted)
    return published, {"ids": ids, "subjects": subjects,
                       "manifest": {key: graph["manifest"][key] for key in (
                           "language_version", "language_component_registry_digest")},
                       "preview_status": preview["report"]["report"]["status"], "checks": selected,
                       "runs": sorted(rows, key=lambda row: row["obligation"]["obligation_hash"]), "queries": query,
                       "gate": "published" if accepted else published["code"]}


def cold(client, publication):
    from mcp_e2e import scope
    imported = client.call("import_package", {"path": publication["package_path"]})
    assert imported["snapshot_id"] == publication["snapshot_id"]
    ws = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
    checked = client.call("verify_workspace", scope(ws))
    assert checked["report"]["ok"]
    result = {}
    for predicate in (CURSOR, NEXT):
        row, = [row for row in checked["report"]["report"]["sequence_checks"]
                if row["predicate"] == predicate and row["kind"] == "body_conformance"]
        reuse = row.get("verification_run_reuse", {})
        result[predicate] = {"reuse_source": reuse.get("source"), "rechecked": reuse.get("certificate_rechecked", False),
                             "obligation": reuse.get("obligation_hash"), "solver_check": row["solver_check"],
                             "certificate": row.get("checked_certificate")}
    return result


def native(client, published):
    from libc_fixtures import publish_package, export
    closure = publish_package(client.call, "cursor_observer", {"stdlib": published}, export(
        "cursor_observer.main", "() -> ExitStatus", BODIES["observer"],
    ))
    output = []
    for opt in (False, True):
        built = client.call("build_package", {"snapshot_id": closure["snapshot_id"], "target": "linux-x86_64",
                                              "optimize": opt})
        executable = Path(built["artifact"])
        observed = subprocess.run([executable], text=True, capture_output=True, timeout=10)
        assert observed.returncode == 35 and not (observed.stdout or observed.stderr), observed
        output.append({"optimization": 3 if opt else 0, "result": observed.returncode,
                       "artifact_sha256": digest(executable.read_bytes()),
                       "verification_status": built["verification_status"]})
    return output


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", *TOOLS):
        p.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    args = p.parse_args()
    assert {key: digest(getattr(args, key).read_bytes()) for key in TOOLS} == TOOLS
    paths = (f"{TESTS}/native_build_e2e.py", f"{TESTS}/mcp_e2e.py", f"{TESTS}/libc_fixtures.py",
             f"{TESTS}/package_certificates_target.py", "draft/build/server/stdlib_io_packages.py",
             "draft/src/server/sequence_proof.rs", "draft/src/server/boolean_certificates.rs")
    source = {}
    for path in paths:
        raw = subprocess.check_output(["git", "-C", args.checkout, "show", f"{PLAN['baseline']}:{path}"])
        assert raw == (args.checkout / path).read_bytes()
        source[path] = digest(raw)
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", PLAN["server_source"],
                                        PLAN["baseline"], "--", "draft/src/server", "draft/src/library",
                                        "draft/build/server/Cargo.lock"])
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    from package_certificates_target import traced_z3
    from stdlib_io_packages import ITER_MUT_BODY, NEXT_BODY
    assert (ITER_MUT_BODY, NEXT_BODY) == (BODIES["reference"], BODIES["next"])

    cases = {}
    with TemporaryDirectory(prefix="llmlang-mutable-cursor-") as scratch, patch.dict(os.environ, Z3=str(args.z3), RUSTC=str(args.rustc)):
        root = Path(scratch)
        try:
            for label in ("reference", "lost_tail", "lost_item", "grouped_tail"):
                directory = root / label
                directory.mkdir()
                proxy, logs = traced_z3(directory)
                with patch.dict(os.environ, Z3=str(proxy)), server(args.server, directory / "catalog") as client:
                    pub, cases[label] = case(client, label, logs)
                    if label == "reference":
                        reference = pub
            with server(args.server, root / "cold") as client:
                history = cold(client, reference)
                observations = native(client, reference)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PLAN["baseline"], "tools": TOOLS, "sources": source, "cases": cases,
                      "cold": history, "native": observations,
                      "fixtures": {name: digest((HERE / name).read_bytes()) for name in ("check.py","protocol.json","bodies.json")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
