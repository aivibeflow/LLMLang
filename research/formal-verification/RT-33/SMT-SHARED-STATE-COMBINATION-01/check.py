"""Exercise ordinary mixed state composition and retain solver responses and exact pins."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = {name: data["canonicalBody"] for name, data in json.loads((HERE / "bodies.json").read_text()).items()}
PACKAGE = "shared_state_fixture"
EDITION = "2.5.8.1.1"
TRACE = Path("research/formal-verification/RT-33/SMT-TYPED-RESOURCE-01/backend.py")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def binary(operator, left, right):
    return {"op": "binary", "operator": operator, "left": left, "right": right}


def field(prefix, name):
    return {"op": "field", "role": "self", "path": prefix + [name], "state": "current"}


def literal(value):
    return {"op": "bool" if isinstance(value, bool) else "int", "value": value}


def contract(name, fields, predicates):
    return {"op": "put_state_contract", "id": name, "kind": "structure",
            "state_signature": {"compatibility": "static", "roles": [
                {"name": "self", "shape": {"fields": [{"path": path, "type": kind} for path, kind in fields]}}]},
            "rules": [{"kind": "invariant", "check_boundary": "operation_exit", "predicate": p} for p in predicates]}


def operations(variant):
    from associated_operations_target import function, publish_as
    from mcp_e2e import local

    leaf_fields = [(["amount"], "I64"), (["active"], "Bool")]
    root_fields = [(["part", "amount"], "I64"), (["part", "active"], "Bool")]
    arithmetic = binary("ge", field([], "amount"), literal(1))
    leaf = [
        binary("and", binary("ge", field([], "amount"), literal(0)),
               binary("le", field([], "amount"), literal(2))),
        binary("eq", field([], "active"), arithmetic),
    ]
    relax = variant in ("relax_numeric", "constructor", "wrong_constructor")
    root = [binary("ge", field(["part"], "amount"), literal(0 if relax else 1))]
    if variant != "omit_boolean":
        root.append(binary("eq", field(["part"], "active"), literal(0 if variant == "wrong_sort" else False)))
    operation = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        contract("leaf_rule", leaf_fields, leaf),
        contract("root_rule", root_fields, root),
        {"op": "put_structure", "id": "leaf", "name": PACKAGE + ".Leaf", "parents": [], "copy_policy": "copyable",
         "contract_hash": local("leaf_rule"), "fields": [{"name": path[0], "type": kind} for path, kind in leaf_fields]},
        {"op": "put_structure", "id": "outer", "name": PACKAGE + ".Outer", "parents": [], "copy_policy": "copyable",
         "contract_hash": local("root_rule"), "fields": [{"name": "part", "type": {"struct_impl_hash": local("leaf")}}]},
        {"op": "bind_structure", "name": PACKAGE + ".Leaf", "structure": local("leaf"), "expected_structure": None},
        {"op": "bind_structure", "name": PACKAGE + ".Outer", "structure": local("outer"), "expected_structure": None},
        function("marker", "() -> I64", BODIES["marker"]), *publish_as("marker"),
    ]
    if variant in ("constructor", "wrong_constructor"):
        operation.extend([function("make", f"() -> Structure<{PACKAGE}.Outer>", BODIES[variant]), *publish_as("make")])
    return operation


def make_launcher(root, launcher):
    """Constrain every request normally except the exact four-named-rule budget control."""
    base = (root / TRACE).read_text()
    prior = "active_limit = int(setting.read_text())"
    assert base.count(prior) == 1
    replacement = ('active_limit = (int(setting.read_text()) if '
                   'sum(":named rule_" in item for item in original) == 4 else 0)')
    launcher.write_text(f"#!{sys.executable}\n" + base.replace(prior, replacement))
    launcher.chmod(0o700)


def trace_slice(path, position, children):
    rows = []
    for line in path.read_bytes()[position:].splitlines():
        raw = json.loads(line)
        pid = raw.pop("pid")
        rows.append({**raw, "child": children.setdefault(pid, len(children))})
    return rows


def observe(client, work, case, event_log):
    from mcp_e2e import published_verification_runs, read_object, scope

    children = {}
    request = scope(work)
    stored = {}
    for subject in ("marker", "make"):
        if subject in work["identities"]:
            uri = f"llmlang://workspace/{work['workspace_id']}/object/functions/{work['identities'][subject]}"
            stored[subject] = read_object(client, uri)["row"]["canonical_body"]
    reply = client.call("verify_workspace", request)
    checks = reply["report"]["report"]
    events = trace_slice(event_log, 0, children)
    supported = case in ("relax_numeric", "omit_boolean")
    assert reply["report"]["ok"] == supported, (case, checks["status"])
    result = client.call("commit_workspace", request, succeeds=supported)
    if supported:
        runs = published_verification_runs(Path(result["package_path"]))
        selected = set(work["identities"].values())
        proofs = sorted({(obligation["kind"], obligation["obligationHash"], run["status"]) for run, obligation in runs
                         if any(obligation.get(key) in selected for key in ("callerImplHash", "structImplHash"))})
        outcome = {"published": True, "matched_runs": proofs}
    else:
        assert result["code"] == "VerificationFailed" and "package_path" not in result
        commit_report = result["verification"]["report"]["report"]
        assert commit_report["status"] == checks["status"]
        assert commit_report["state_composition_checks"] == checks["state_composition_checks"]
        outcome = {"published": False, "code": result["code"], "formal_status": commit_report["status"]}
    return {"status": checks["status"], "report_ok": reply["report"]["ok"], "stored": stored,
            "compatibility": checks.get("state_compatibility_checks", []),
            "joint": checks.get("state_composition_checks", []),
            "construction": checks.get("state_construction_checks", []),
            "unsupported": checks.get("unsupported", []),
            "failures": [failure["kind"] for failure in reply["failures"]],
            "backend": events, "ordinary_commit": outcome}


def run(args):
    from mcp_e2e import apply_request, server, stop_suite_daemon

    for name, expected in PROTOCOL["pinned_files"].items():
        assert digest(args.root / name) == expected, name
    assert digest(args.server) == PROTOCOL["server_sha256"]
    records = {}
    with tempfile.TemporaryDirectory(prefix="shared-state-c4-") as temp:
        base = Path(temp)
        launcher = base / "z3"
        make_launcher(args.root, launcher)
        for case in ("conflict", "relax_numeric", "omit_boolean", "wrong_sort", "joint_budget",
                     "constructor", "wrong_constructor"):
            state = base / case
            events = base / f"{case}.jsonl"
            limit = base / f"{case}.limit"
            limit.write_text("1" if case == "joint_budget" else "0")
            events.touch()
            environment = {"Z3": str(launcher), "LLMLANG_RESOURCE_TEST_Z3": str(args.z3),
                           "LLMLANG_RESOURCE_TEST_SETTING": str(limit), "LLMLANG_RESOURCE_TEST_EVENTS": str(events)}
            try:
                with patch.dict(os.environ, environment), server(args.server, state) as client:
                    authored = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
                    ops = operations(case)
                    applied = client.call("apply_change_set",
                                          apply_request(authored["workspace_id"], 0, "mixed-" + case, ops),
                                          succeeds=case != "wrong_sort")
                    if case == "wrong_sort":
                        assert applied["code"] == "ValidationFailed" and not events.read_bytes(), applied
                        records[case] = {"operations": ops, "authoring_refusal": applied, "backend": []}
                    else:
                        records[case] = {"operations": ops, "identities": applied["identities"],
                                         **observe(client, applied, case, events)}
            finally:
                stop_suite_daemon(state)
    return {"protocol_sha256": digest(HERE / "protocol.json"), "body_sha256": digest(HERE / "bodies.json"),
            "server_sha256": digest(args.server), "z3_sha256": digest(args.z3),
            "python": platform.python_version(),
            "z3_version": subprocess.check_output([args.z3, "--version"], text=True).strip(),
            "variants": records}


def main():
    parser = argparse.ArgumentParser()
    for field in ("root", "server", "z3", "output"):
        parser.add_argument(field, type=Path)
    args = parser.parse_args()
    for name, value in vars(args).items():
        setattr(args, name, value.resolve())
    for folder in ("draft/build/server", "draft/build/server/tests"):
        sys.path.insert(0, str(args.root / folder))
    args.output.write_text(json.dumps(run(args), indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
