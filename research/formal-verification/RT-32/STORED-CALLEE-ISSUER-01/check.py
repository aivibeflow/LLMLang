"""Join one ordinary SPG call obligation to independent two-kernel evidence."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
import mcp_e2e as mcp


PROTOCOL = json.loads((HERE / "protocol.json").read_text())
OBLIGATION_DOMAIN = "llmlang-verification-obligation/v1"
RUN_DOMAIN = "llmlang-verification-run/v2"


def sha(value):
    """Hash exact data bytes or canonical fixture JSON bytes."""
    if not isinstance(value, bytes):
        value = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()
    return hashlib.sha256(value).hexdigest()


def tool_sha(path):
    """Hash a selected tool executable without retaining it in scratch."""
    with path.open("rb") as inp:
        return hashlib.file_digest(inp, "sha256").hexdigest()


def observe_native(server, scratch, exact_output):
    """Publish through ordinary gates, then join public inspection and export records."""
    with mcp.server(server, scratch / "author") as client:
        tools = {row["name"]: row["inputSchema"] for row in client.request("tools/list")["tools"]}
        auth_words = ("issuer", "rotation", "revocation", "lean")
        assert all(not any(word in name for word in auth_words) for name in tools)
        schemas = {tool: sorted(tools[tool]["properties"])
                   for tool in ("verify_workspace", "commit_workspace", "import_package")}
        assert all(not any(word in field for word in auth_words) for fields in schemas.values() for field in fields)
        workspace = mcp.create(client, "issuer_fixture")
        edited = client.call("apply_change_set", mcp.apply_request(
            workspace["workspace_id"], workspace["revision"], "single-exact-call", mcp.first_operations(),
        ))
        identities = edited["identities"]
        checked = client.call("verify_workspace", mcp.scope(edited))
        assert checked["report"]["ok"] and checked["report"]["report"]["status"] == "VERIFIED", checked
        committed = client.call("commit_workspace", mcp.scope(edited))
        snapshot = committed["snapshot_id"]
        path = Path(committed["package_path"])
        package = json.loads((path / "manifest.json").read_text())
        first = client.call("inspect_spg", {"snapshot_id": snapshot})
        caller_id, callee_id, contract_id = (identities[label] for label in ("main", "add", "contract"))
        caller, callee = (first["tables"]["functions"][key] for key in (caller_id, callee_id))
        assert caller["providedContractHash"] == callee["providedContractHash"] == contract_id
        signatures = [first["tables"]["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
                      for row in (caller, callee)]
        assert signatures == ["() -> I64", "() -> I64"], signatures
        rules = json.loads((path / "contract_rules.json").read_text())
        rule, = [row for row in rules if row["contractHash"] == contract_id]
        assert rule["kind"] == "ensures"
        call_text = re.fullmatch(r'\{ return call\("([0-9a-f]{64})", "([0-9a-f]{64})"\); \}', caller["canonicalBody"])
        assert call_text and call_text.groups() == (callee_id, contract_id)
        edge, = first["call_graph"]["edges"]
        assert edge == {"caller": caller_id, "callee": callee_id, "required_contract_hash": contract_id}

        obligations = json.loads((path / "verification_obligations.json").read_text())
        obligation, = [row for row in obligations if row["kind"] == "call_compatibility"]
        assert (obligation["callerImplHash"], obligation["calleeImplHash"],
                obligation["callerRequiredContractHash"]) == (caller_id, callee_id, contract_id)
        native_obligation = {
            "kind": "call_compatibility", "caller_impl_hash": caller_id, "callee_impl_hash": callee_id,
            "caller_required_contract_hash": contract_id, "verification_context_hash": obligation["verificationContextHash"],
        }
        context = {
            "language_version": package["language_version"],
            "language_component_registry_digest": package["language_component_registry_digest"],
            "caller_provided_contract_hash": caller["providedContractHash"],
            "callee_provided_contract_hash": callee["providedContractHash"],
            "dependencies": package["dependencies"],
        }
        assert sha(["llmlang-verification-context/v1", context]) == native_obligation["verification_context_hash"], context
        obligation_id = sha([OBLIGATION_DOMAIN, native_obligation])
        assert obligation_id == obligation["obligationHash"] and first["tables"]["verification_obligations"][obligation_id] == obligation
        runs = json.loads((path / "verification_runs.json").read_text())
        matching = sorted((row for row in runs if row["obligationHash"] == obligation_id), key=lambda row: row["runId"])
        assert matching and all(row["status"] == "VERIFIED" for row in matching), matching
        for run in matching:
            expected_run_id = sha([RUN_DOMAIN, obligation_id, run["status"], run["toolchainDigest"], run["checkedAt"]])
            assert run["runId"] == expected_run_id and first["tables"]["verification_runs"][expected_run_id] == run
        literal = re.fullmatch(r"\{ return (-?\d+); \}", callee["canonicalBody"])
        goal = re.fullmatch(r"result == (-?\d+)", rule["predicate"]["expression"])
        assert literal and goal
        literal_value, required_value = int(literal.group(1)), int(goal.group(1))
        assert literal_value == required_value == 42

    with mcp.server(server, scratch / "fresh") as client:
        reopened = client.call("import_package", {"path": str(path)})
        assert reopened["snapshot_id"] == snapshot
        again = client.call("inspect_spg", {"snapshot_id": reopened["snapshot_id"]})
        assert again["tables"] == first["tables"] and again["call_graph"] == first["call_graph"]

    exact = {
        "snapshot": snapshot, "reimported_snapshot": reopened["snapshot_id"], "matching_native_runs": matching,
        "export_file_sha256": {p.name: sha(p.read_bytes()) for p in sorted(path.glob("*.json"))},
    }
    exact_output.write_text(json.dumps(exact, indent=2, sort_keys=True) + "\n")
    return {
        "tools": sorted(tools), "selected_schemas": schemas, "edge": edge,
        "caller_body": caller["canonicalBody"], "callee_body": callee["canonicalBody"],
        "caller_signature": signatures[0], "callee_signature": signatures[1],
        "obligation": obligation, "scope_context": context, "rule": rule,
        "literal_result": literal_value, "required_result": required_value,
        "native_gate": "VERIFIED", "exact_reimport": True,
        "call_run_count": len(matching),
        "call_runs_with_portable_certificate": sum("certificate" in row for row in matching),
        "toolchain_digests": sorted({row["toolchainDigest"] for row in matching}),
    }, native_obligation


def kernel_checks(lean, name, native, scratch):
    """Compile the exact projected statements and test a distinct required result."""
    manifest = PROTOCOL["lean_builds"][name]
    executable_sha = tool_sha(lean)
    version = subprocess.check_output([str(lean), "--version"], text=True).strip()
    assert executable_sha == manifest["sha256"] and manifest["commit"] in version
    root = scratch / name
    root.mkdir()
    literal = native["literal_result"]
    required = native["required_result"]
    expected = f"provider () = {required}"
    weaker = f"provider () ≠ {required + 1}"
    code = (
        f"def provider (_ : Unit) : Int := {literal}\n"
        "def caller (callee : Unit → Int) : Int := callee ()\n"
        f"theorem modular (callee : Unit → Int) (premise : callee () = {required})"
        f" : caller callee = {required} := premise\n"
        f"theorem exactCallee : {expected} := rfl\n"
        f"theorem distinctTrueClaim : {weaker} := by decide\n"
        f"theorem composed : caller provider = {required} := modular provider exactCallee\n"
        "#print axioms modular\n#print axioms exactCallee\n"
        "#print axioms distinctTrueClaim\n#print axioms composed\n"
    )
    negative = f"import Generated\ntheorem wrong : provider () = {required + 1} := exactCallee\n"
    (root / "Generated.lean").write_text(code)
    (root / "Wrong.lean").write_text(negative)
    env = {**os.environ, "LEAN_PATH": str(root)}
    checked = subprocess.run([str(lean), "-DwarningAsError=true", "-o", "Generated.olean", "Generated.lean"],
                             cwd=root, env=env, text=True, capture_output=True, check=True)
    axioms = checked.stdout.splitlines()
    assert len(axioms) == 4 and all("does not depend on any axioms" in line for line in axioms), axioms
    wrong = subprocess.run([str(lean), "-DwarningAsError=true", "Wrong.lean"], cwd=root, env=env,
                           text=True, capture_output=True, check=False)
    assert wrong.returncode == 1 and "Type mismatch" in wrong.stdout, wrong
    common = {
        "tool_sha256": executable_sha, "version": version, "source_sha256": sha(code.encode()),
        "compiled_sha256": sha((root / "Generated.olean").read_bytes()),
        "obligation": native["obligation"]["obligationHash"], "axioms": axioms,
        "negative_source_sha256": sha(negative.encode()), "negative_exit": wrong.returncode,
        "negative_diagnostic": wrong.stdout,
    }
    scoped = {"checker": executable_sha, "obligation": common["obligation"],
              "compiled": common["compiled_sha256"], "source": common["source_sha256"]}
    return common, {**scoped, "claim": expected, "theorem": "exactCallee"}, {
        **scoped, "claim": weaker, "theorem": "distinctTrueClaim",
    }


def replay_policy(native, first, second, other):
    """Compare declared exact receipt dispositions in an offline oracle with no write authority."""
    obsolete = {**native, "verification_context_hash": sha(["synthetic-other-context", native])}
    stale_obligation = {**first, "obligation": sha([OBLIGATION_DOMAIN, obsolete])}
    a, b = first["checker"], second["checker"]
    assert a != b and first["compiled"] != second["compiled"] and first["source"] == second["source"]
    exact_by_checker = {a: first, b: second}
    cases = {
        "first_exact": ({a}, set(), [first]),
        "wrong_obligation_only": ({a}, set(), [stale_obligation]),
        "wrong_proposition_only": ({b}, set(), [other]),
        "stale_first_after_rotation": ({b}, set(), [first]),
        "second_exact_after_rotation": ({b}, set(), [second]),
        "dual_active_either": ({a, b}, set(), [first, second]),
        "revoked_first_only": ({a, b}, {a}, [first]),
        "revoked_second_only": ({a, b}, {b}, [second]),
        "revoked_first_plus_current_second": ({a, b}, {a}, [first, second]),
        "no_candidate": ({b}, set(), []),
        "cross_checker_bundle_only": ({b}, set(), [{**second, "compiled": first["compiled"]}]),
    }
    expected = PROTOCOL["expected_cases"]
    assert cases.keys() == expected.keys()
    result = {}
    for label, (approved, revoked, candidates) in cases.items():
        usable = sorted(receipt["checker"] for receipt in candidates
                        if receipt["checker"] in approved - revoked
                        and receipt == exact_by_checker[receipt["checker"]])
        disposition = "closed" if usable else "conditional"
        assert disposition == expected[label], (label, disposition)
        result[label] = {"approved": sorted(approved), "revoked": sorted(revoked), "candidates": candidates,
                         "compatible_checkers": usable, "disposition": disposition}
    return result


def main():
    """Replay ordinary stored evidence and the separate exact Lean identity controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("server", "first-lean", "second-lean", "exact-publication"):
        parser.add_argument("--" + flag, type=Path, required=True)
    options = parser.parse_args()
    server = options.server.resolve()
    assert tool_sha(server) == PROTOCOL["prepared_server_sha256"]
    pin = PROTOCOL["source_commit"]
    prepared = PROTOCOL["prepared_server_source_commit"]
    assert not subprocess.check_output(["git", "-C", str(ROOT), "diff", "--name-only", prepared, pin, "--",
                                        "draft/src", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock"])
    with tempfile.TemporaryDirectory(prefix="stored-callee-issuer-") as directory:
        scratch = Path(directory)
        try:
            native, native_obligation = observe_native(server, scratch, options.exact_publication)
        finally:
            mcp.shutdown_suite_daemons()
        first_build, first, _ = kernel_checks(options.first_lean.resolve(), "first", native, scratch)
        second_build, second, other = kernel_checks(options.second_lean.resolve(), "second", native, scratch)
        cases = replay_policy(native_obligation, first, second, other)
    print(json.dumps({
        "registry_study_id": PROTOCOL["registry_study_id"], "criterion": PROTOCOL["criterion"], "source_commit": pin,
        "server_sha256": PROTOCOL["prepared_server_sha256"], "ordinary_spg": native,
        "first_lean": first_build, "second_lean": second_build, "offline_case_results": cases,
        "maintained_issuer_retirements_observed": 0, "maintained_lean_admissions_observed": 0,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
