"""Frozen V15/V16 authoring for historical package-reader tests only."""
from pathlib import Path
import runpy
fixture = runpy.run_path(str(Path(__file__).resolve().parents[4] / "examples/0010-balance-transfer/managed.py"))
PACKAGE = fixture["PACKAGE"]
EDITION = fixture["EDITION"]
EXACT_EDITION = "2.5.9.1.1"
SYSTEM_V = fixture["SYSTEM_V"]
local = fixture["local"]
binary, integer, field = (fixture[k] for k in ("binary", "integer", "field"))
transfer_body = fixture["transfer_body"]
transfer_contract = fixture["transfer_contract"]
guarded_transfer_body = fixture["guarded_transfer_body"]


def declarations(*, exact=False):
    for op in fixture["declarations"]():
        if op["op"] == "bind_structure":
            if exact:
                yield dict(op="bind_structure_type", name=op["name"], target_abi_profile=SYSTEM_V,
                           chosen_type=local(op["structure"]["local"] + "_type"), expected_type=None)
            else:
                yield {k: v for k, v in op.items() if k not in ("arch", "os")}
        elif exact or op["op"] == "put_structure":
            yield op


def author(call, *, exact=False, inject_guarded_failure=False, inject_symbolic_failure=False,
           inject_guarded_contract_failure=False):
    edition = EXACT_EDITION if exact else EDITION
    workspace = call("create_package", {"name": PACKAGE, "language_version": edition})
    workspace_id = workspace["workspace_id"]

    def apply(revision, key, operations):
        return call("apply_change_set", {"workspace_id": workspace_id, "expected_revision": revision,
                                         "idempotency_key": key, "operations": operations})

    version = "2.0.0" if exact else "1.1.0"
    expected = 99 if inject_guarded_contract_failure else 100
    behavior = [{"op": "put_contract", "id": "guarded_behavior", "rules": [
        {"kind": "ensures", "predicate": f"result == (amount >= 1 and amount <= {expected})"},
    ]}] if exact else []
    types = apply(workspace["revision"], "managed-transfer-declarations", [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *behavior, *declarations(exact=exact), transfer_contract(), transfer_contract(guarded=True),
    ])
    ids = types["identities"]
    ledger = ids["ledger_type" if exact else "ledger"]
    guarded_ledger = ids["guarded_ledger_type" if exact else "guarded_ledger"]
    guarded_credit = "0i64" if inject_guarded_failure else "request"
    symbolic_credit = "0i64" if inject_symbolic_failure else "request"
    target = {"arch": "x86_64", "os": "linux"} if exact else {}
    guarded_behavior = ids["guarded_behavior" if exact else "plain"]
    body = apply(types["revision"], "managed-transfer", [
        {"op": "put_function", "id": "transfer", "provided_contract": ids["plain"], **target,
         "signature": f"(source: U64, destination: U64, amount: U64, inject_failure: Bool) -> Structure<{PACKAGE}.TransferResult>",
         "canonical_body": transfer_body(ids["domain"], ledger)},
        {"op": "put_interface", "id": "api", "name": "transfer", "public_contract": ids["plain"]},
        {"op": "bind", "interface": local("api"), "implementation": local("transfer"),
         "expected_implementation": None, **target},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer"}},
        {"op": "put_function", "id": "transfer_guarded", "provided_contract": guarded_behavior, **target,
         "signature": "(amount: I64) -> Bool",
         "canonical_body": guarded_transfer_body(ids["guarded_domain"], guarded_ledger, guarded_credit)},
        {"op": "put_interface", "id": "guarded_api", "name": "transfer_guarded", "public_contract": guarded_behavior},
        {"op": "bind", "interface": local("guarded_api"), "implementation": local("transfer_guarded"),
         "expected_implementation": None, **target},
        {"op": "put_export", "interface": local("guarded_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer_guarded"}},
        {"op": "put_function", "id": "transfer_symbolic", "provided_contract": ids["plain"], **target,
         "signature": "(source: I64, destination: I64, amount: I64) -> Bool",
         "canonical_body": guarded_transfer_body(ids["guarded_domain"], guarded_ledger, symbolic_credit,
                                                 symbolic_balances=True)},
        {"op": "put_interface", "id": "symbolic_api", "name": "transfer_symbolic", "public_contract": ids["plain"]},
        {"op": "bind", "interface": local("symbolic_api"), "implementation": local("transfer_symbolic"),
         "expected_implementation": None, **target},
        {"op": "put_export", "interface": local("symbolic_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer_symbolic"}},
    ])
    scope = {"workspace_id": workspace_id, "expected_revision": body["revision"]}
    return scope, {**ids, **body["identities"]}


def publish(call, *, exact=False):
    scope, ids = author(call, exact=exact)
    verification = call("verify_workspace", scope)
    report = verification["report"]
    if not report["ok"]:
        raise RuntimeError(f"Managed transfer verification failed: {report}")
    checks = report["report"]["state_compatibility_checks"]
    if not any(row["contract_hash"] == ids["domain"] and row["status"] == "DEFERRED" for row in checks):
        raise RuntimeError(f"Managed transfer domain was not deferred to runtime: {checks}")
    amount = {"parameter": "amount", "minimum": 1, "maximum": 100}
    ranges = [amount, {"parameter": "destination", "minimum": 0, "maximum": (1 << 63) - 101},
              {"parameter": "source", "minimum": 100, "maximum": (1 << 63) - 1}]
    for function, range_key, bounds in (("transfer_guarded", "input_range", amount),
                                         ("transfer_symbolic", "input_ranges", ranges)):
        checks = [row for row in report["report"]["managed_region_checks"]
                  if row["implementation_hash"] == ids[function]
                  and row["contract_hash"] == ids["guarded_domain"]
                  and row["struct_impl_hash"] == ids["guarded_ledger"]
                  and row[range_key] == bounds]
        if ({row["phase"] for row in checks} != {"admission", "arithmetic", "publication"}
                or any(row["status"] != "VERIFIED" for row in checks)):
            raise RuntimeError(f"{function} lacks the required static evidence: {checks}")
        if exact and any(row["type_hash"] != ids["guarded_ledger_type"]
                         or row["layout_hash"] != ids["guarded_ledger_layout"] for row in checks):
            raise RuntimeError(f"{function} lacks exact type and layout evidence: {checks}")
    if exact:
        evidence = report["report"]
        body = next((row for row in evidence["checks"]
                     if evidence["identities"][row["function"]]["implementation_hash"] == ids["transfer_guarded"]), {})
        if body.get("body") != "verified" or body.get("refinement") != "verified" or body.get("managed_publication") != {
            "contract_hash": ids["guarded_domain"], "type_hash": ids["guarded_ledger_type"],
            "layout_hash": ids["guarded_ledger_layout"], "verified": True,
        }:
            raise RuntimeError(f"Guarded transfer lacks the function and domain proofs: {body}")
    return call("commit_workspace", scope), ids["result_type" if exact else "result"]
