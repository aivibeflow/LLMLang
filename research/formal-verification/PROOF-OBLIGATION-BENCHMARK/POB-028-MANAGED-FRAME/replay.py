"""Exercise ordinary managed record admission, edit verification and publication."""
import argparse
import hashlib
from itertools import product
import json
from pathlib import Path
import sys
import tempfile

DRAFT = Path(__file__).resolve().parents[4] / "draft"
sys.path.insert(0, str(DRAFT / "build/server/tests"))
from associated_operations_target import EDITION, PLAIN, function, publish_as, version
from mcp_e2e import apply_request, local, published_verification_runs, scope, server, shutdown_suite_daemons


def binary(operator, left, right):
    return {"op": "binary", "operator": operator, "left": left, "right": right}


def field(role, phase):
    return {"op": "field", "role": role, "state": phase, "path": ["value"]}


def integer(value):
    return {"op": "int", "value": value}


def policy():
    rules = []
    for role in ("target_slot", "other_slot"):
        for operator, bound in (("ge", 0), ("le", 3)):
            rules.append({"kind": "invariant", "check_boundary": "transaction_commit",
                          "predicate": binary(operator, field(role, "current"), integer(bound))})
    for after, before in (
        (field("target_slot", "after"), binary("add", field("target_slot", "before"), integer(1))),
        (field("other_slot", "after"), field("other_slot", "before")),
    ):
        rules.append({"kind": "transition", "check_boundary": "transaction_commit",
                      "predicate": binary("eq", after, before)})
    return {
        "op": "put_state_contract", "id": "domain", "kind": "domain",
        "state_signature": {"compatibility": "static", "roles": [
            {"name": role, "shape": {"struct_impl_hash": local("cell")}}
            for role in ("target_slot", "other_slot")
        ]}, "rules": rules,
    }


def author_variant(client, variant):
    name = "pob028_frame"
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    workspace_id = workspace["workspace_id"]
    declarations = [version("1"), PLAIN,
        {"op": "put_structure", "id": "cell", "name": f"{name}.Cell", "parents": [],
         "fields": [{"name": "value", "type": "I64"}], "copy_policy": "copyable"},
        {"op": "put_structure", "id": "record", "name": f"{name}.Pair", "parents": [],
         "fields": [{"name": member, "type": {"struct_impl_hash": local("cell")}}
                    for member in ("target", "other")], "copy_policy": "copyable"},
        *({"op": "bind_structure", "name": f"{name}.{structure}", "structure": local(key),
           "expected_structure": None} for key, structure in (("cell", "Cell"), ("record", "Pair"))),
        policy()]
    declared = client.call("apply_change_set", apply_request(workspace_id, 0, "declare", declarations))
    pins = declared["identities"]
    other_member = "target" if variant == "overlap" else "other"
    edits = ["draft.target.value = draft.target.value + request;"]
    if variant == "mutation":
        edits.append("draft.other.value = draft.other.value + request;")
    writes = "\n                ".join(edits)
    body = f'''{{
        if target_value < 0i64 || target_value > 2i64 {{ return false; }}
        if other_value < 0i64 || other_value > 2i64 {{ return false; }}
        if step < 1i64 || step > 1i64 {{ return false; }}
        match region_admit("{pins['domain']}", "{pins['record']}", record::{name}::Pair {{
            target: record::{name}::Cell {{ value: target_value }},
            other: record::{name}::Cell {{ value: other_value }},
        }}, [("target_slot", "target"), ("other_slot", "{other_member}")]) {{
            Some(mut region) => region_update(&mut region, step, |draft, request| {{
                {writes}
                true
            }}),
            None => false,
        }}
    }}'''
    signature = "(target_value: I64, other_value: I64, step: I64) -> Bool"
    operations = [function("probe", signature, body, pins["plain"]),
                  *publish_as("probe", contract=pins["plain"])]
    program = client.call(
        "apply_change_set", apply_request(workspace_id, declared["revision"], "author", operations),
        succeeds=variant != "overlap",
    )
    return {"declarations": declarations, "operations": operations, "pins": pins}, program


def verify_variant(client, variant):
    recorded, program = author_variant(client, variant)
    if "code" in program:
        recorded["authoring_error"] = program
        return recorded
    recorded["pins"].update(program["identities"])
    params = scope(program)
    verification = client.call("verify_workspace", params)
    recorded["verification"] = verification
    committed = client.call("commit_workspace", params, succeeds=(variant == "reference"))
    if variant == "reference":
        package = Path(committed["package_path"])
        recorded["published"] = {
            "snapshot_id": committed["snapshot_id"],
            "run_obligations": published_verification_runs(package),
            "file_sha256": {name: hashlib.sha256((package / name).read_bytes()).hexdigest()
                            for name in ("verification_runs.json", "verification_obligations.json")},
        }
    else:
        recorded["commit_error"] = committed
    return recorded


def oracle():
    return [
        {"before": [target, other], "alias": alias, "expected": None if alias else [target + 1, other],
         "mutated": None if alias else [target + 1, other + 1]}
        for alias, target, other in product((False, True), range(3), range(3))
    ]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with args.server.open("rb") as executable:
        digest = hashlib.file_digest(executable, "sha256").hexdigest()
    ledger = {"python": sys.version.split()[0], "server_sha256": digest,
              "protocol_sha256": hashlib.sha256(Path(__file__).with_name("protocol.json").read_bytes()).hexdigest(),
              "independent_oracle": oracle(), "variants": {}}
    try:
        for variant in ("reference", "mutation", "overlap"):
            with tempfile.TemporaryDirectory(prefix="pob028-daemon-") as temporary:
                try:
                    with server(args.server.resolve(), Path(temporary)) as client:
                        ledger["variants"][variant] = verify_variant(client, variant)
                finally:
                    shutdown_suite_daemons()
    finally:
        args.output.write_text(json.dumps(ledger, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
