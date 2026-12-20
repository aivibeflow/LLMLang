"""Recompute exact native guarded-caller migration subjects and observe behavior."""

import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons, stop_suite_daemon

BASELINE = "b0ae39a1fa128ba60835521341728a0e5a5d2086"
BUILD = "fdf47ad8a698af20c11f6d75985d2b29e3d74c6a"
SERVER_SHA = "b2a8f359f7068d6e40f9dfc88b22ef29172a359f77ef2d81d8a2bcb435c32fb4"
PACKAGE = "guarded_split"
EDITION = "2.5.8.1.1"
FORMULAS = {
    "left_provided": "result == 3",
    "right_provided": "result == 7",
    "caller_provided": "0 <= result <= 10",
    "new_left_provided": "result == 4",
    "new_left_required": "3 <= result <= 4",
}
SIGNATURES = {
    "() -> I64": {"parameters": [], "result": "I64"},
    "(gate: Bool) -> I64": {"parameters": [{"name": "gate", "type": "Bool"}], "result": "I64"},
}
RUN_DOMAIN = "llmlang-verification-run/v2"
OBLIGATION_DOMAIN = "llmlang-verification-obligation/v1"
SYMBOLS = {key: f"llmlang_c_guarded_{key}" for key in ("migrate", "preserve")}


def compact(data):
    return json.dumps(data, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def sha(raw):
    return sha256(raw).hexdigest()


def records(domain, content):
    return sha(b"llmlang-spg-content/v1\0" + compact({"key": domain, "content": content}))


def contract(name):
    return {"op": "put_contract", "id": name,
            "rules": [{"kind": "ensures", "predicate": FORMULAS[name]}]}


def implementation(name, signature, body, provided):
    return {"op": "put_function", "id": name, "signature": signature,
            "canonical_body": body, "provided_contract": provided}


def bind(reference, previous=None):
    return {"op": "bind", "interface": reference[0], "implementation": reference[1],
            "expected_implementation": previous}


def guarded(yes, yes_required, no, no_required):
    return (f'{{ if gate {{ return call("{yes}", "{yes_required}"); }} '
            f'return call("{no}", "{no_required}"); }}')


def author(client, workspace, operation, actions, ledger, predecessor=None):
    if predecessor is not None:
        assert predecessor in ledger
    response = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], operation, actions,
    ))
    assert response["revision"] == workspace["revision"] + 1
    ledger[operation] = {"requires": predecessor, "entered": workspace["revision"],
                         "returned": response["revision"], "identities": response["identities"]}
    return response


def verified(client, workspace, label, ledger, predecessor):
    assert predecessor in ledger
    result = client.call("verify_workspace", scope(workspace))["report"]
    assert result["ok"] and result["report"]["status"] == "VERIFIED", result
    edges = sorted((row["caller_impl_hash"], row["callee_impl_hash"], row["required_contract_hash"])
                   for row in result["report"]["calls"])
    ledger[label + "-verify"] = {"requires": predecessor, "call_edges": edges, "status": "VERIFIED"}
    publication = client.call("commit_workspace", scope(workspace))
    assert publication["revision"] == workspace["revision"]
    ledger[label + "-commit"] = {"requires": label + "-verify", "revision": publication["revision"]}
    return publication


def body_and_pins(ids):
    return guarded(ids["left"], ids["left_provided"], ids["right"], ids["right_provided"])


def source_edits(client, ledger):
    requested = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    stage = author(client, requested, "base-providers", [
        {"op": "set_version", "version": "1", "expected_version": None},
        *(contract(name) for name in ("left_provided", "right_provided", "caller_provided")),
        implementation("left", "() -> I64", "{ return 3; }", local("left_provided")),
        implementation("right", "() -> I64", "{ return 7; }", local("right_provided")),
    ], ledger)
    before = stage["identities"]
    original = body_and_pins(before)
    actions = [implementation("caller", "(gate: Bool) -> I64", original, before["caller_provided"])]
    for role in ("migrate", "preserve"):
        interface = local(f"{role}_api")
        actions.extend((
            {"op": "put_interface", "id": f"{role}_api", "name": f"{PACKAGE}.{role}",
             "public_contract": before["caller_provided"]},
            bind((interface, local("caller"))),
            {"op": "put_export", "interface": interface,
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": SYMBOLS[role]}},
        ))
    callstage = author(client, stage, "base-caller", actions, ledger, "base-providers")
    before |= callstage["identities"]
    base = verified(client, callstage, "base", ledger, "base-caller")

    candidate = client.call("open_workspace", {"snapshot_id": base["snapshot_id"]})
    stage = author(client, candidate, "edited-provider-and-premise", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        contract("new_left_provided"), contract("new_left_required"),
        implementation("left_v2", "() -> I64", "{ return 4; }", local("new_left_provided")),
    ], ledger, "base-commit")
    after_ids = before | stage["identities"]
    after_body = guarded(after_ids["left_v2"], after_ids["new_left_required"],
                         after_ids["right"], after_ids["right_provided"])
    edit = implementation("caller_v2", "(gate: Bool) -> I64", after_body, before["caller_provided"])
    refusal_ops = [edit, bind((before["migrate_api"], local("caller_v2")), before["left"])]
    inspect = {"workspace_id": stage["workspace_id"]}
    exact_before = client.call("inspect_workspace", inspect)
    failed = client.call("apply_change_set", apply_request(
        stage["workspace_id"], stage["revision"], "stale-binding-pred", refusal_ops,
    ), succeeds=False)
    assert failed["code"] == "Conflict", failed
    assert client.call("inspect_workspace", inspect) == exact_before
    ledger["stale-binding-refused"] = {"status": failed["code"],
                                       "unchanged_revision": exact_before["revision"],
                                       "requires": "edited-provider-and-premise"}
    migrated = author(client, stage, "edited-caller-binding", [
        edit, bind((before["migrate_api"], local("caller_v2")), before["caller"]),
    ], ledger, "edited-provider-and-premise")
    after_ids |= migrated["identities"]
    updated = verified(client, migrated, "edited", ledger, "edited-caller-binding")
    return base, updated, before, after_ids, original, after_body


def load_tables(path, names):
    return {name: json.loads((path / f"{name}.json").read_text()) for name in names}


def source_oracle(package, expected, version, plan, bodies):
    path = Path(package["package_path"])
    manifest = load_tables(path, ["manifest"])["manifest"]
    assert manifest["language_version"] == EDITION and manifest["dependencies"] == {}
    registry = manifest["language_component_registry_digest"]
    t = load_tables(path, (
        "functions", "function_signatures", "contract_rules", "bindings", "versions",
        "verification_obligations", "verification_runs",
    ))
    functions = {row["implHash"]: row for row in t["functions"]}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in t["function_signatures"]}
    expected_contracts = {}
    for label, expect_hash in ((key, expected[key]) for key in FORMULAS if key in expected):
        rule_hash = records("llmlang-server-rule-v1", {"kind": "ensures", "predicate": FORMULAS[label]})
        computed = records("llmlang-server-contract-v3", {
            "kind": "function", "state_signature": None, "language_version": EDITION,
            "language_component_registry_digest": f"sha256:{registry}", "rules": [rule_hash],
        })
        assert expect_hash == computed, (label, expect_hash, computed)
        applicable = [rule for rule in t["contract_rules"] if rule["contractHash"] == computed]
        assert len(applicable) == 1 and applicable[0]["predicate"]["expression"] == FORMULAS[label]
        expected_contracts[label] = computed

    for label, (provided, body) in bodies.items():
        row = functions[expected[label]]
        name = signatures[row["functionSignatureHash"]]
        assert name in SIGNATURES and row["canonicalBody"] == body
        assert name == ("(gate: Bool) -> I64" if label.startswith("caller") else "() -> I64")
        sig_hash = sha(f"llmlang-function-signature/v2\0{EDITION}\0sha256:{registry}\0{name}".encode())
        assert row["functionSignatureHash"] == sig_hash
        identity = records("llmlang-server-implementation-v1", {
            "body": body, "signature": SIGNATURES[name], "provided_contract_hash": expected_contracts[provided],
        })
        assert identity == expected[label] and row["providedContractHash"] == expected_contracts[provided]
    assert set(functions) == {expected[label] for label in bodies}

    current, = [row for row in t["versions"] if row["version"] == version]
    live = [row for row in t["bindings"] if row["versionHash"] == current["versionHash"]]
    result = {role: expected[caller] for role, caller in plan.items()}
    assert {row["interfaceHash"]: row["implHash"] for row in live} == {
        expected[f"{role}_api"]: impl for role, impl in result.items()
    }

    obligation_inventory = {}
    expected_edges = set()
    for caller in set(plan.values()):
        caller_hash = expected[caller]
        # The fixture contract oracle parses exactly the closed two-alternative body form.
        body = functions[caller_hash]["canonicalBody"]
        observed = re.fullmatch(
            r'\{ if gate \{ return call\("([0-9a-f]{64})", "([0-9a-f]{64})"\); \} '
            r'return call\("([0-9a-f]{64})", "([0-9a-f]{64})"\); \}', body,
        )
        assert observed
        pairs = (observed.groups()[:2], observed.groups()[2:])
        for callee, required in pairs:
            expected_edges.add((caller_hash, callee, required))
            context = {
                "language_version": EDITION, "language_component_registry_digest": registry,
                "caller_provided_contract_hash": functions[caller_hash]["providedContractHash"],
                "callee_provided_contract_hash": functions[callee]["providedContractHash"],
                "dependencies": {},
            }
            context_hash = sha(compact(["llmlang-verification-context/v1", context]))
            material = {
                "kind": "call_compatibility", "caller_impl_hash": caller_hash,
                "callee_impl_hash": callee, "caller_required_contract_hash": required,
                "verification_context_hash": context_hash,
            }
            obligation_inventory[sha(compact([OBLIGATION_DOMAIN, material]))] = (
                caller_hash, callee, required, context_hash,
            )
    actual = {row["obligationHash"]: (row["callerImplHash"], row["calleeImplHash"],
              row["callerRequiredContractHash"], row["verificationContextHash"])
              for row in t["verification_obligations"] if row["kind"] == "call_compatibility"}
    assert actual == obligation_inventory, (actual, obligation_inventory)
    for obligation in obligation_inventory:
        checked = [item for item in t["verification_runs"] if item["obligationHash"] == obligation]
        assert checked and all(item["status"] == "VERIFIED" for item in checked), checked
        for item in checked:
            assert item["runId"] == sha(compact([
                RUN_DOMAIN, obligation, item["status"], item["toolchainDigest"], item["checkedAt"],
            ]))
    return {"contract_ids": expected_contracts, "function_pins": sorted(functions),
            "selected_bindings": result, "direct_edges": sorted(expected_edges),
            "compatibility_obligations": obligation_inventory}


def rebuilt(client, package, label, expected, graph, ledger):
    assert label + "-commit" in ledger
    imported = client.call("import_package", {"path": package["package_path"]})
    assert imported["snapshot_id"] == package["snapshot_id"]
    imported_graph = client.call("inspect_spg", {"snapshot_id": imported["snapshot_id"]})
    edges = sorted((row["caller"], row["callee"], row["required_contract_hash"])
                   for row in imported_graph["call_graph"]["edges"])
    assert edges == graph["direct_edges"]
    assert sorted(imported_graph["tables"]["functions"]) == graph["function_pins"]
    ledger[label + "-import"] = {"requires": label + "-commit", "exact_snapshot": True,
                                 "checked_exact_edges": len(edges)}
    out = client.call("build_package", {
        "snapshot_id": imported["snapshot_id"], "target": "linux-x86_64",
        "artifact_kind": "c_shared", "optimize": False,
    })
    oracle = """import ctypes, json, sys
lib = ctypes.CDLL(sys.argv[1])
value = {}
for name in ("migrate", "preserve"):
    real = getattr(lib, "llmlang_c_guarded_" + name)
    real.argtypes = (ctypes.c_bool,)
    real.restype = ctypes.c_int64
    value[name] = [real(True), real(False)]
print(json.dumps(value))
"""
    run = subprocess.run([sys.executable, "-B", "-c", oracle, out["artifact"]],
                         capture_output=True, text=True, check=True, timeout=15)
    values = json.loads(run.stdout)
    assert not run.stderr and values == expected
    ledger[label + "-build"] = {"requires": label + "-import", "outputs": ["shared-library", "header"],
                                "result_for_true_and_false": values}
    return values


def execute(args, directory):
    author_state = directory / "author"
    phases = {}
    with server(args.server, author_state) as client:
        baseline, update, before, after, original, migrated = source_edits(client, phases)
        old_bodies = {"left": ("left_provided", "{ return 3; }"), "right": ("right_provided", "{ return 7; }"),
                      "caller": ("caller_provided", original)}
        first = source_oracle(baseline, before, "1", {"migrate": "caller", "preserve": "caller"}, old_bodies)
        later = source_oracle(update, after, "2", {"migrate": "caller_v2", "preserve": "caller"},
                              old_bodies | {"left_v2": ("new_left_provided", "{ return 4; }"),
                                            "caller_v2": ("caller_provided", migrated)})
        assert set(later["function_pins"]) - set(first["function_pins"]) == {after["left_v2"], after["caller_v2"]}
        assert set(first["function_pins"]) <= set(later["function_pins"])
        for label, row in (("base", first), ("edited", later)):
            assert phases[label + "-verify"]["call_edges"] == row["direct_edges"]
        assert set(first["compatibility_obligations"]) <= set(later["compatibility_obligations"])
        assert len(first["compatibility_obligations"]) == 2 and len(later["compatibility_obligations"]) == 4
    stop_suite_daemon(author_state)
    clean_state = directory / "clean"
    with server(args.server, clean_state) as client:
        rebuilt(client, baseline, "base", {"migrate": [3, 7], "preserve": [3, 7]}, first, phases)
        rebuilt(client, update, "edited", {"migrate": [4, 7], "preserve": [3, 7]}, later, phases)
    stop_suite_daemon(clean_state)
    return {"original": first, "edited": later, "native_workflow_actions": phases}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    with args.server.open("rb") as binary:
        assert file_digest(binary, "sha256").hexdigest() == SERVER_SHA
    paths = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    pins = {path: subprocess.check_output(["git", "rev-parse", f"{BASELINE}:{path}"], cwd=ROOT,
                                        text=True).strip() for path in paths}
    assert pins == {path: subprocess.check_output(["git", "rev-parse", f"{BUILD}:{path}"], cwd=ROOT,
                                                  text=True).strip() for path in paths}
    with TemporaryDirectory(prefix="llmlang-guarded-split-") as temp:
        try:
            result = execute(args, Path(temp))
        finally:
            shutdown_suite_daemons()
    print(json.dumps(result | {"baseline": BASELINE, "source_git_ids": pins,
                              "server_sha256": SERVER_SHA, "python": platform.python_version()},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    assert __debug__
    main()
